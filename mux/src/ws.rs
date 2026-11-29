use crate::assets::{get_app_css, get_app_js, get_healthz, get_index, post_shutdown};
use crate::auth::{generate_worker_password, AuthGuard};
use crate::diode_bridge::{
    detect_unauthenticated_worker, discover_t1_worker, evaluate_claude_gate, read_diode_status,
    ClaudeGateDecision, DiodeBridge, WORKER_PORT_RANGE,
};
use crate::pty_hub::{PaneMeta, PaneRole, PtyEvent, PtyHub, SpawnSpec};
use crate::runtime::resolve_claude_cmd;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::net::TcpListener as StdTcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, Notify};
use tokio::task::JoinHandle;

pub struct AppState {
    pub auth: AuthGuard,
    pub pty_hub: Arc<PtyHub>,
    pub bridge: Arc<DiodeBridge>,
    pub room_dir: PathBuf,
    pub work_dir: PathBuf,
    pub mux_data_dir: PathBuf,
    pub t1_data_dir: PathBuf,
    pub override_diode_py: Option<PathBuf>,
    pub shutdown: Arc<Notify>,
}

pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(get_index))
        .route("/index.html", get(get_index))
        .route("/app.js", get(get_app_js))
        .route("/app.css", get(get_app_css))
        .route("/healthz", get(get_healthz))
        .route("/api/shutdown", post(post_shutdown))
        .route("/ws", get(ws_upgrade))
        .with_state(state)
}

pub fn resolve_executable_in_path(bin_or_path: &str) -> Option<PathBuf> {
    let trimmed = bin_or_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let direct = Path::new(trimmed);
    if (trimmed.contains('/') || trimmed.contains('\\') || direct.is_absolute()) && direct.is_file()
    {
        return Some(direct.to_path_buf());
    }
    #[cfg(windows)]
    if trimmed.contains('/') || trimmed.contains('\\') || direct.is_absolute() {
        for ext in ["exe", "cmd", "bat", "ps1"] {
            let with_ext = PathBuf::from(format!("{trimmed}.{ext}"));
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
    }

    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        let cand = dir.join(trimmed);
        if cand.is_file() {
            return Some(cand);
        }
        #[cfg(windows)]
        for ext in ["exe", "cmd", "bat", "ps1"] {
            let ext_cand = dir.join(format!("{trimmed}.{ext}"));
            if ext_cand.is_file() {
                return Some(ext_cand);
            }
        }
    }
    None
}

pub fn wrap_platform_command(resolved: &Path, extra_args: Vec<String>) -> (String, Vec<String>) {
    let path_str = resolved.to_string_lossy().to_string();
    let ext = resolved
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "cmd" | "bat" => {
            let mut args = vec!["/c".to_string(), path_str];
            args.extend(extra_args);
            ("cmd.exe".to_string(), args)
        }
        "ps1" => {
            let mut args = vec![
                "-NoLogo".to_string(),
                "-NoProfile".to_string(),
                "-ExecutionPolicy".to_string(),
                "Bypass".to_string(),
                "-File".to_string(),
                path_str,
            ];
            args.extend(extra_args);
            ("powershell.exe".to_string(), args)
        }
        _ => (path_str, extra_args),
    }
}

#[cfg(windows)]
fn command_in_path(bin_name: &str) -> bool {
    resolve_executable_in_path(bin_name).is_some()
}

fn default_shell_cmd() -> (String, Vec<String>) {
    #[cfg(windows)]
    {
        if command_in_path("pwsh") {
            ("pwsh.exe".into(), vec!["-NoLogo".into()])
        } else if command_in_path("powershell") {
            ("powershell.exe".into(), vec!["-NoLogo".into()])
        } else {
            ("cmd.exe".into(), vec![])
        }
    }
    #[cfg(not(windows))]
    {
        let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        if Path::new(&sh).exists() {
            (sh, vec![])
        } else if Path::new("/bin/zsh").exists() {
            ("/bin/zsh".into(), vec![])
        } else if Path::new("/bin/bash").exists() {
            ("/bin/bash".into(), vec![])
        } else {
            ("/bin/sh".into(), vec![])
        }
    }
}

fn pick_worker_port() -> u16 {
    static NEXT_OFFSET: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let start = *WORKER_PORT_RANGE.start();
    let count = (*WORKER_PORT_RANGE.end() - start) + 1;
    let base = NEXT_OFFSET.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % count;
    for step in 0..count {
        let p = start + ((base + step) % count);
        if StdTcpListener::bind(("127.0.0.1", p)).is_ok() {
            return p;
        }
    }
    0
}

fn gated_banner_shell_spec(
    title: String,
    cwd: PathBuf,
    banner_line: String,
    cols: u16,
    rows: u16,
) -> SpawnSpec {
    let mut env = vec![("DIODE_MUX_BANNER".to_string(), banner_line)];
    #[cfg(windows)]
    {
        SpawnSpec {
            title,
            role: PaneRole::Claude,
            program: "cmd.exe".into(),
            args: vec!["/k".into(), "echo %DIODE_MUX_BANNER%".into()],
            cwd,
            env,
            cols,
            rows,
        }
    }
    #[cfg(not(windows))]
    {
        let (sh, _) = default_shell_cmd();
        env.push(("DIODE_MUX_FALLBACK_SHELL".to_string(), sh));
        SpawnSpec {
            title,
            role: PaneRole::Claude,
            program: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "printf '\\033[1;33m%s\\033[0m\\r\\n\\r\\n' \"$DIODE_MUX_BANNER\"; exec \"$DIODE_MUX_FALLBACK_SHELL\"".into(),
            ],
            cwd,
            env,
            cols,
            rows,
        }
    }
}

fn gt3_confirm_shell_spec(
    title: String,
    cwd: PathBuf,
    claude_cmd: String,
    mut env: Vec<(String, String)>,
    cols: u16,
    rows: u16,
) -> SpawnSpec {
    let resolved_cmd = resolve_executable_in_path(&claude_cmd)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or(claude_cmd);
    let target_room_str = cwd.to_string_lossy().to_string();
    env.push(("DIODE_MUX_CLAUDE_CMD".to_string(), resolved_cmd));
    env.push(("DIODE_MUX_TARGET_ROOM".to_string(), target_room_str));

    #[cfg(windows)]
    {
        let ps_script = "Write-Host ('[GT-3 WARNING] Not a clean room: ' + $env:DIODE_MUX_TARGET_ROOM) -ForegroundColor Yellow; \
             $ans = Read-Host ('원자료가 있는 폴더면 여기서 멈추세요. Launch ' + $env:DIODE_MUX_CLAUDE_CMD + '? [y/N]'); \
             if ($ans -match '^(y|yes)$') { & $env:DIODE_MUX_CLAUDE_CMD } else { Write-Host '[GT-3 ABORTED] Safe shell standby.' }"
            .to_string();
        SpawnSpec {
            title,
            role: PaneRole::Claude,
            program: "powershell.exe".into(),
            args: vec![
                "-NoLogo".into(),
                "-NoExit".into(),
                "-Command".into(),
                ps_script,
            ],
            cwd,
            env,
            cols,
            rows,
        }
    }
    #[cfg(not(windows))]
    {
        let (sh, _) = default_shell_cmd();
        env.push(("DIODE_MUX_FALLBACK_SHELL".to_string(), sh));
        let script = "printf '\\033[1;33m[GT-3 WARNING] Not a clean room: %s\\033[0m\\r\\n' \"$DIODE_MUX_TARGET_ROOM\"; \
             printf '원자료가 있는 폴더면 여기서 멈추세요. Launch %s? [y/N]: ' \"$DIODE_MUX_CLAUDE_CMD\"; \
             read ans; \
             if [ \"$ans\" = \"y\" ] || [ \"$ans\" = \"Y\" ]; then exec \"$DIODE_MUX_CLAUDE_CMD\"; \
             else printf '[GT-3 ABORTED] Safe shell standby.\\r\\n'; exec \"$DIODE_MUX_FALLBACK_SHELL\"; fi"
            .to_string();
        SpawnSpec {
            title,
            role: PaneRole::Claude,
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script],
            cwd,
            env,
            cols,
            rows,
        }
    }
}

fn worker_fallback_shell_spec(target_work: PathBuf, work_label: &str, cols: u16, rows: u16) -> SpawnSpec {
    let (sh, args) = default_shell_cmd();
    #[cfg(not(windows))]
    {
        let _ = args;
        let cwd_disp = target_work.to_string_lossy().to_string();
        SpawnSpec {
            title: format!("worker-shell ({work_label})"),
            role: PaneRole::Opencode,
            program: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "printf '\\033[1;36m[INSIDE WORKER PTY]\\033[0m cwd: %s\\r\\n\\033[90mopencode not in PATH — interactive worker shell ready.\\033[0m\\r\\n\\r\\n' \"$DIODE_MUX_WORK_CWD\"; exec \"$DIODE_MUX_FALLBACK_SHELL\"".into(),
            ],
            cwd: target_work,
            env: vec![
                ("DIODE_MUX_WORK_CWD".into(), cwd_disp),
                ("DIODE_MUX_FALLBACK_SHELL".into(), sh),
            ],
            cols,
            rows,
        }
    }
    #[cfg(windows)]
    {
        SpawnSpec {
            title: format!("worker-shell ({work_label})"),
            role: PaneRole::Opencode,
            program: sh,
            args,
            cwd: target_work,
            env: vec![],
            cols,
            rows,
        }
    }
}

pub async fn spawn_role_pane(
    state: &Arc<AppState>,
    role_str: &str,
    cwd_opt: Option<&Path>,
    cols: u16,
    rows: u16,
) -> Result<PaneMeta, String> {
    match role_str {
        "claude" => {
            let target_room = cwd_opt
                .map(Path::to_path_buf)
                .unwrap_or_else(|| state.room_dir.clone());
            // Do NOT create target_room before Diode initializes it (creating or polluting D:\claude\room
            // before `diode.py room` runs would make `diode.py room` refuse with `nonempty`).
            let status = read_diode_status(
                &target_room,
                state.override_diode_py.as_deref(),
                Duration::from_secs(5),
            )
            .await;
            let cur_w_port = state
                .bridge
                .latest()
                .worker
                .url
                .as_deref()
                .and_then(|u| u.strip_prefix("http://127.0.0.1:"))
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(0);
            let extra = if cur_w_port > 0 && !state.bridge.has_in_memory_worker_password() {
                vec![cur_w_port]
            } else {
                vec![]
            };
            let unauth_detected = if state.bridge.is_worker_unauthenticated() {
                true
            } else if let Some(_p) =
                detect_unauthenticated_worker(&state.t1_data_dir, &extra, false).await
            {
                state.bridge.set_worker_unauthenticated(true);
                true
            } else {
                false
            };

            let gate = if unauth_detected {
                ClaudeGateDecision::Block {
                    code: "GT-6".into(),
                    reason: "unauthenticated opencode server detected (M-A)".into(),
                }
            } else {
                evaluate_claude_gate(&target_room, &status)
            };
            let claude_bin = resolve_claude_cmd(&state.mux_data_dir, &state.t1_data_dir);
            let mut env = Vec::new();
            if !unauth_detected {
                if let Some(w_url) = state.bridge.latest().worker.url {
                    env.push(("DIODE_WORKER_URL".into(), w_url));
                }
            }
            let safe_standby_cwd = if target_room.is_dir() {
                target_room.clone()
            } else {
                let _ = std::fs::create_dir_all(&state.work_dir);
                state.work_dir.clone()
            };

            match gate {
                ClaudeGateDecision::AllowAuto => {
                    if target_room.is_dir() {
                        if let Some(resolved) = resolve_executable_in_path(&claude_bin) {
                            let (program, args) = wrap_platform_command(&resolved, vec![]);
                            let primary_spec = SpawnSpec {
                                title: "claude-room".into(),
                                role: PaneRole::Claude,
                                program,
                                args,
                                cwd: target_room.clone(),
                                env,
                                cols,
                                rows,
                            };
                            if let Ok(meta) = state.pty_hub.spawn(primary_spec) {
                                return Ok(meta);
                            }
                        }
                    }
                    let fb = gated_banner_shell_spec(
                        "claude-room (standby)".into(),
                        safe_standby_cwd,
                        format!(
                            "[DIODE GATE OK] '{claude_bin}' CLI not found or failed to launch — clean-room shell ready."
                        ),
                        cols,
                        rows,
                    );
                    state.pty_hub.spawn(fb)
                }
                ClaudeGateDecision::RequireConfirm { .. } => state.pty_hub.spawn(
                    gt3_confirm_shell_spec(
                        "claude-gate (GT-3 confirm)".into(),
                        safe_standby_cwd,
                        claude_bin,
                        env,
                        cols,
                        rows,
                    ),
                ),
                ClaudeGateDecision::Block { code, reason } => state.pty_hub.spawn(
                    gated_banner_shell_spec(
                        format!("claude-room [GATE:{code}]"),
                        safe_standby_cwd,
                        format!(
                            "[DIODE GATE BLOCKED ({code})] {reason} — Claude auto-launch prevented (IH-6). Clean-room shell ready."
                        ),
                        cols,
                        rows,
                    ),
                ),
            }
        }
        "opencode" => {
            let target_work = cwd_opt
                .map(Path::to_path_buf)
                .unwrap_or_else(|| state.work_dir.clone());
            let _ = std::fs::create_dir_all(&target_work);
            let work_label = target_work
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "worker".into());

            if let Some(resolved) = resolve_executable_in_path("opencode") {
                let port = pick_worker_port();
                if port > 0 {
                    let worker_pw = generate_worker_password();
                    let (program, args) = wrap_platform_command(
                        &resolved,
                        vec![
                            "--port".into(),
                            port.to_string(),
                            "--hostname".into(),
                            "127.0.0.1".into(),
                        ],
                    );
                    let spec = SpawnSpec {
                        title: format!("opencode:{port}"),
                        role: PaneRole::Opencode,
                        program,
                        args,
                        cwd: target_work.clone(),
                        env: vec![("OPENCODE_SERVER_PASSWORD".into(), worker_pw.clone())],
                        cols,
                        rows,
                    };
                    if let Ok(meta) = state.pty_hub.spawn(spec) {
                        state.bridge.set_worker_with_password(
                            format!("http://127.0.0.1:{port}"),
                            work_label,
                            Some(worker_pw),
                        );
                        return Ok(meta);
                    }
                }
            }
            state
                .pty_hub
                .spawn(worker_fallback_shell_spec(target_work, &work_label, cols, rows))
        }
        _ => {
            let target_cwd = cwd_opt
                .map(Path::to_path_buf)
                .unwrap_or_else(|| state.work_dir.clone());
            let _ = std::fs::create_dir_all(&target_cwd);
            let (sh, args) = default_shell_cmd();
            state.pty_hub.spawn(SpawnSpec {
                title: "local-shell".into(),
                role: PaneRole::Shell,
                program: sh,
                args,
                cwd: target_cwd,
                env: vec![],
                cols,
                rows,
            })
        }
    }
}

pub async fn bootstrap_default_panes(state: &Arc<AppState>, room_dir: &Path, work_dir: &Path) {
    let _ = std::fs::create_dir_all(work_dir);

    // 1. M-A: Check for any unauthenticated opencode server (Terminal-1 instances.json + occupied 4096..=4195 ports)
    let unauth_port = detect_unauthenticated_worker(&state.t1_data_dir, &[], true).await;
    if unauth_port.is_some() {
        state.bridge.set_worker_unauthenticated(true);
    } else if let Some((w_url, w_name)) = discover_t1_worker(&state.t1_data_dir, Some(work_dir)) {
        state.bridge.set_worker(w_url, w_name);
    }

    // 2. Spawn/prepare the opencode worker pane FIRST so DIODE_WORKER_URL is known before Claude spawns!
    let worker_meta = if unauth_port.is_some() || state.bridge.latest().worker.url.is_some() {
        let (sh, args) = default_shell_cmd();
        state
            .pty_hub
            .spawn(SpawnSpec {
                title: "worker-shell".into(),
                role: PaneRole::Opencode,
                program: sh,
                args,
                cwd: work_dir.to_path_buf(),
                env: vec![],
                cols: 72,
                rows: 16,
            })
            .ok()
    } else {
        spawn_role_pane(state, "opencode", Some(work_dir), 72, 16)
            .await
            .ok()
    };
    let _ = worker_meta;

    // 3. Now spawn the clean-room Claude pane with DIODE_WORKER_URL injected when GT-2 / GT-3 applies (blocked as GT-6 if M-A detected)
    let _ = spawn_role_pane(state, "claude", Some(room_dir), 88, 28).await;

    let _ = state.bridge.poll_once().await;
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMsg {
    Hello,
    Attach {
        pane_id: String,
    },
    Input {
        pane_id: String,
        data_b64: String,
    },
    Resize {
        pane_id: String,
        cols: u16,
        rows: u16,
    },
    Spawn {
        role: String,
        cwd: Option<String>,
        cols: Option<u16>,
        rows: Option<u16>,
    },
    Respawn {
        pane_id: String,
    },
    Kill {
        pane_id: String,
    },
    Shutdown,
}

async fn ws_upgrade(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let q_tok = params.get("token").map(String::as_str);
    if let Err(msg) = state.auth.verify_ws(&headers, q_tok) {
        let hdrs = state.auth.security_headers(false);
        return (
            StatusCode::FORBIDDEN,
            hdrs,
            format!(r#"{{"ok":false,"error":"{msg}"}}"#),
        )
            .into_response();
    }
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(socket: WebSocket, state: Arc<AppState>) {
    use futures_util::{SinkExt, StreamExt};

    let (mut ws_sink, mut ws_stream) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let mut attached_tasks: HashMap<String, JoinHandle<()>> = HashMap::new();

    let writer_task = tokio::spawn(async move {
        while let Some(txt) = out_rx.recv().await {
            if ws_sink.send(Message::Text(txt.into())).await.is_err() {
                break;
            }
        }
    });

    // Forward global Exit events regardless of per-pane output attach
    let mut exit_rx = state.pty_hub.subscribe();
    let out_exit = out_tx.clone();
    let exit_task = tokio::spawn(async move {
        loop {
            match exit_rx.recv().await {
                Ok(PtyEvent::Exited { pane_id, code }) => {
                    let msg = json!({
                        "type": "exit",
                        "pane_id": pane_id,
                        "code": code,
                    })
                    .to_string();
                    if out_exit.send(msg).is_err() {
                        break;
                    }
                }
                Ok(PtyEvent::Output { .. }) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });

    let mut tel_rx = state.bridge.subscribe();
    let out_tel = out_tx.clone();
    let tel_task = tokio::spawn(async move {
        while let Ok(snap) = tel_rx.recv().await {
            let msg = json!({ "type": "telemetry", "data": snap }).to_string();
            if out_tel.send(msg).is_err() {
                break;
            }
        }
    });

    while let Some(Ok(frame)) = ws_stream.next().await {
        let Message::Text(utf8) = frame else {
            if matches!(frame, Message::Close(_)) {
                break;
            }
            continue;
        };
        let Ok(cmd) = serde_json::from_str::<ClientMsg>(utf8.as_str()) else {
            continue;
        };

        match cmd {
            ClientMsg::Hello => {
                let msg = json!({
                    "type": "snapshot",
                    "panes": state.pty_hub.list_panes(),
                    "telemetry": state.bridge.latest(),
                })
                .to_string();
                let _ = out_tx.send(msg);
            }
            ClientMsg::Attach { pane_id } => {
                if attached_tasks.contains_key(&pane_id) {
                    continue;
                }
                // Linearizable attach: PtyHub::attach snapshots scrollback + subscribes under sessions lock
                if let Ok((_, scrollback, mut pane_rx)) = state.pty_hub.attach(&pane_id) {
                    if !scrollback.is_empty() {
                        let msg = json!({
                            "type": "output",
                            "pane_id": pane_id,
                            "data_b64": B64.encode(&scrollback),
                        })
                        .to_string();
                        let _ = out_tx.send(msg);
                    }
                    let target_id = pane_id.clone();
                    let out_pane = out_tx.clone();
                    let handle = tokio::spawn(async move {
                        loop {
                            match pane_rx.recv().await {
                                Ok(PtyEvent::Output {
                                    pane_id: ev_id,
                                    data,
                                }) if ev_id == target_id => {
                                    let msg = json!({
                                        "type": "output",
                                        "pane_id": ev_id,
                                        "data_b64": B64.encode(&data),
                                    })
                                    .to_string();
                                    if out_pane.send(msg).is_err() {
                                        break;
                                    }
                                }
                                Ok(_) => {}
                                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                                    continue;
                                }
                                Err(_) => break,
                            }
                        }
                    });
                    attached_tasks.insert(pane_id, handle);
                }
            }
            ClientMsg::Input { pane_id, data_b64 } => {
                if let Ok(bytes) = B64.decode(data_b64.as_bytes()) {
                    let _ = state.pty_hub.write_input(&pane_id, &bytes);
                }
            }
            ClientMsg::Resize {
                pane_id,
                cols,
                rows,
            } => {
                let _ = state.pty_hub.resize(&pane_id, cols, rows);
            }
            ClientMsg::Spawn {
                role,
                cwd,
                cols,
                rows,
            } => {
                let cwd_p = cwd.as_deref().filter(|s| !s.is_empty()).map(PathBuf::from);
                match spawn_role_pane(
                    &state,
                    &role,
                    cwd_p.as_deref(),
                    cols.unwrap_or(80),
                    rows.unwrap_or(24),
                )
                .await
                {
                    Ok(meta) => {
                        let _ =
                            out_tx.send(json!({ "type": "pane_added", "pane": meta }).to_string());
                    }
                    Err(err) => {
                        let _ = out_tx.send(json!({ "type": "error", "message": err }).to_string());
                    }
                }
            }
            ClientMsg::Respawn { pane_id } => {
                if state.pty_hub.respawn(&pane_id).is_ok() {
                    let _ = out_tx.send(
                        json!({
                            "type": "snapshot",
                            "panes": state.pty_hub.list_panes(),
                            "telemetry": state.bridge.latest(),
                        })
                        .to_string(),
                    );
                }
            }
            ClientMsg::Kill { pane_id } => {
                if let Some(h) = attached_tasks.remove(&pane_id) {
                    h.abort();
                }
                if state.pty_hub.kill(&pane_id).is_ok() {
                    let _ = out_tx
                        .send(json!({ "type": "pane_removed", "pane_id": pane_id }).to_string());
                }
            }
            ClientMsg::Shutdown => {
                state.shutdown.notify_waiters();
                break;
            }
        }
    }

    for (_, h) in attached_tasks {
        h.abort();
    }
    exit_task.abort();
    tel_task.abort();
    writer_task.abort();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap_platform_command_handles_windows_cmd_bat_ps1_shims() {
        let (p1, a1) = super::wrap_platform_command(
            Path::new(r"C:\Users\user\AppData\Roaming\npm\claude.cmd"),
            vec!["--help".into()],
        );
        assert_eq!(p1, "cmd.exe");
        assert_eq!(
            a1,
            vec![
                "/c".to_string(),
                r"C:\Users\user\AppData\Roaming\npm\claude.cmd".to_string(),
                "--help".to_string()
            ]
        );

        let (p2, a2) = super::wrap_platform_command(
            Path::new(r"D:\tools\runner.ps1"),
            vec!["--port".into(), "4096".into()],
        );
        assert_eq!(p2, "powershell.exe");
        assert!(a2.contains(&"-File".to_string()));

        let (p3, a3) =
            super::wrap_platform_command(Path::new("/usr/local/bin/claude"), vec!["-v".into()]);
        assert_eq!(p3, "/usr/local/bin/claude");
        assert_eq!(a3, vec!["-v".to_string()]);
    }

    #[test]
    fn test_gt3_confirm_passes_claude_cmd_via_env_not_shell_interpolation() {
        let cmd_with_spaces = r"C:\Program Files\Internal Claude\my-claude.exe".to_string();
        let spec = gt3_confirm_shell_spec(
            "gt3".into(),
            PathBuf::from(r"D:\raw\repo"),
            cmd_with_spaces.clone(),
            vec![],
            80,
            24,
        );
        assert!(
            spec.env
                .iter()
                .any(|(k, v)| k == "DIODE_MUX_CLAUDE_CMD" && v == &cmd_with_spaces),
            "claude_cmd must be passed via DIODE_MUX_CLAUDE_CMD env var"
        );
        for arg in &spec.args {
            assert!(
                !arg.contains(&cmd_with_spaces),
                "claude_cmd must not be interpolated directly into shell command args: {arg}"
            );
        }
    }
}
