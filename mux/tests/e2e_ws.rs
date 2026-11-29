use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use diode_mux::auth::{AuthGuard, COOKIE_NAME};
use diode_mux::diode_bridge::DiodeBridge;
use diode_mux::pty_hub::PtyHub;
use diode_mux::ws::{build_router, AppState};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as WsMsg;

async fn start_test_server() -> (u16, String, Arc<AppState>, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let room = tmp.path().join("room");
    let work = tmp.path().join("work");
    let mux_d = tmp.path().join("mux");
    let t1_d = tmp.path().join("t1");
    std::fs::create_dir_all(&room).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&mux_d).unwrap();
    std::fs::create_dir_all(&t1_d).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let auth = AuthGuard::new(port);
    let tok = auth.token().to_string();

    let bridge = DiodeBridge::with_t1_dir(
        room.clone(),
        t1_d.clone(),
        None,
        None,
        Some(tmp.path().join("missing_diode.py")),
    );

    let state = Arc::new(AppState {
        auth,
        pty_hub: PtyHub::new(),
        bridge,
        room_dir: room,
        work_dir: work,
        mux_data_dir: mux_d,
        t1_data_dir: t1_d,
        override_diode_py: Some(tmp.path().join("missing_diode.py")),
        shutdown: Arc::new(Notify::new()),
    });

    let app = build_router(Arc::clone(&state));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    (port, tok, state, tmp)
}

async fn raw_http_get(port: u16, path: &str, extra_headers: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{extra_headers}Connection: close\r\n\r\n"
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).await.unwrap();
    String::from_utf8_lossy(&out).to_string()
}

#[tokio::test]
async fn test_http_and_ws_reject_unauthenticated_and_cswsh() {
    let (port, tok, state, _tmp) = start_test_server().await;

    // 1. Missing token -> 403
    let r_unauth = raw_http_get(port, "/", "").await;
    assert!(r_unauth.starts_with("HTTP/1.1 403"), "got: {r_unauth}");

    // 2. Valid ?token= -> 200 + Set-Cookie + CSP + HTML
    let r_ok = raw_http_get(port, &format!("/?token={tok}"), "").await;
    assert!(r_ok.starts_with("HTTP/1.1 200"));
    let lower = r_ok.to_ascii_lowercase();
    assert!(lower.contains("set-cookie: diode_mux_sid="));
    assert!(lower.contains("content-security-policy:"));
    assert!(r_ok.contains("diode-mux"));

    // 3. Cross-Site WebSocket Hijacking (Origin: https://attacker.example) -> rejected (403)
    let mut bad_req = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    bad_req
        .headers_mut()
        .insert("Origin", "https://attacker.example".parse().unwrap());
    bad_req.headers_mut().insert(
        "Cookie",
        format!("{COOKIE_NAME}={tok}").parse().unwrap(),
    );
    let err = tokio_tungstenite::connect_async(bad_req).await;
    assert!(err.is_err(), "CSWSH upgrade must fail");

    state.pty_hub.shutdown_all();
}

#[tokio::test]
async fn test_ws_multiplexes_real_pty_and_blocks_ungated_claude_spawn() {
    let (port, tok, state, _tmp) = start_test_server().await;

    let mut req = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("Origin", format!("http://127.0.0.1:{port}").parse().unwrap());
    req.headers_mut().insert(
        "Cookie",
        format!("{COOKIE_NAME}={tok}").parse().unwrap(),
    );

    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    ws.send(WsMsg::Text(json!({"type": "hello"}).to_string().into()))
        .await
        .unwrap();

    // Expect initial snapshot
    let first_txt = match ws.next().await.unwrap().unwrap() {
        WsMsg::Text(t) => t.to_string(),
        other => panic!("unexpected msg: {other:?}"),
    };
    let snap: Value = serde_json::from_str(&first_txt).unwrap();
    assert_eq!(snap["type"], "snapshot");

    // Spawn a real shell pane and echo MUX_OK
    ws.send(WsMsg::Text(
        json!({"type": "spawn", "role": "shell", "cwd": null, "cols": 80, "rows": 24})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let mut shell_id = String::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(Some(Ok(WsMsg::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(400), ws.next()).await
        {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "pane_added" {
                shell_id = v["pane"]["id"].as_str().unwrap().to_string();
                break;
            }
        }
    }
    assert!(!shell_id.is_empty());

    ws.send(WsMsg::Text(
        json!({"type": "attach", "pane_id": shell_id})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();
    ws.send(WsMsg::Text(
        json!({
            "type": "input",
            "pane_id": shell_id,
            "data_b64": B64.encode(b"echo MUX_OK\r\n")
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let mut acc = Vec::new();
    let deadline2 = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline2 {
        if let Ok(Some(Ok(WsMsg::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(300), ws.next()).await
        {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "output" && v["pane_id"] == shell_id {
                let chunk = B64.decode(v["data_b64"].as_str().unwrap()).unwrap();
                acc.extend_from_slice(&chunk);
                if String::from_utf8_lossy(&acc).contains("MUX_OK") {
                    break;
                }
            }
        }
    }
    assert!(
        String::from_utf8_lossy(&acc).contains("MUX_OK"),
        "shell output: {}",
        String::from_utf8_lossy(&acc)
    );

    // IH-6: Requesting role="claude" when Diode is missing (E-01) MUST NOT launch claude;
    // instead it spawns a safe gated banner pane printing DIODE GATE BLOCKED (E-01).
    ws.send(WsMsg::Text(
        json!({"type": "spawn", "role": "claude", "cwd": null, "cols": 80, "rows": 24})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let mut claude_pane_id = String::new();
    let deadline3 = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline3 {
        if let Ok(Some(Ok(WsMsg::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(400), ws.next()).await
        {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "pane_added" {
                claude_pane_id = v["pane"]["id"].as_str().unwrap().to_string();
                break;
            }
        }
    }
    assert!(!claude_pane_id.is_empty());

    ws.send(WsMsg::Text(
        json!({"type": "attach", "pane_id": claude_pane_id})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let mut gate_out = Vec::new();
    let deadline4 = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline4 {
        if let Ok(Some(Ok(WsMsg::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(300), ws.next()).await
        {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "output" && v["pane_id"] == claude_pane_id {
                let chunk = B64.decode(v["data_b64"].as_str().unwrap()).unwrap();
                gate_out.extend_from_slice(&chunk);
                if String::from_utf8_lossy(&gate_out).contains("DIODE GATE BLOCKED") {
                    break;
                }
            }
        }
    }
    let gate_txt = String::from_utf8_lossy(&gate_out);
    assert!(
        gate_txt.contains("DIODE GATE BLOCKED") && gate_txt.contains("E-01"),
        "expected gate block banner, got: {gate_txt}"
    );

    // Critical #4a: /mobile-preview route must be removed (404, zero token reflection)
    let r_mob = raw_http_get(
        port,
        &format!("/mobile-preview?token={tok}&p=%27%3E%3Cimg/src=x%3E"),
        "",
    )
    .await;
    assert!(
        r_mob.starts_with("HTTP/1.1 404") && !r_mob.contains(&tok),
        "expected 404 on removed /mobile-preview, got: {r_mob}"
    );

    state.pty_hub.shutdown_all();
}

static PATH_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn test_bootstrap_injects_worker_url_into_claude_pane_and_no_dup_scrollback() {
    let _path_guard = PATH_TEST_LOCK.lock().await;
    let tmp = tempfile::tempdir().unwrap();
    let room = tmp.path().join("room");
    let work = tmp.path().join("work");
    let mux_d = tmp.path().join("mux");
    let t1_d = tmp.path().join("t1");
    let bin_d = tmp.path().join("bin");
    std::fs::create_dir_all(&room).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&mux_d).unwrap();
    std::fs::create_dir_all(&t1_d).unwrap();
    std::fs::create_dir_all(&bin_d).unwrap();

    // Valid GT-2 fake diode.py
    let fake_diode = tmp.path().join("ok_diode.py");
    std::fs::write(
        &fake_diode,
        r#"import json; print(json.dumps({"format": 1, "room": {"is_room": True, "profile": "ok"}, "seatbelt": "on"}))"#,
    )
    .unwrap();

    // Fake claude wrapper in mux settings that prints DIODE_WORKER_URL once
    #[cfg(unix)]
    let fake_claude = {
        use std::os::unix::fs::PermissionsExt;
        let p = bin_d.join("fake-claude-print");
        std::fs::write(
            &p,
            "#!/bin/sh\nprintf 'CLAUDE_SEES_WORKER=%s\\n' \"$DIODE_WORKER_URL\"\nsleep 2\n",
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let fake_oc = bin_d.join("opencode");
        std::fs::write(&fake_oc, "#!/bin/sh\nprintf 'FAKE_OC_UP\\n'\nsleep 2\n").unwrap();
        std::fs::set_permissions(&fake_oc, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    #[cfg(windows)]
    let fake_claude = {
        let p = bin_d.join("fake-claude-print.cmd");
        std::fs::write(&p, "@echo off\r\necho CLAUDE_SEES_WORKER=%DIODE_WORKER_URL%\r\n").unwrap();
        let fake_oc = bin_d.join("opencode.cmd");
        std::fs::write(&fake_oc, "@echo off\r\necho FAKE_OC_UP\r\n").unwrap();
        p
    };

    diode_mux::runtime::save_claude_cmd(&mux_d, Some(&fake_claude.to_string_lossy())).unwrap();

    let orig_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<_> = std::env::split_paths(&orig_path).collect();
    paths.insert(0, bin_d.clone());
    std::env::set_var("PATH", std::env::join_paths(paths).unwrap());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let auth = AuthGuard::new(port);
    let tok = auth.token().to_string();
    let bridge = DiodeBridge::with_t1_dir(
        room.clone(),
        t1_d.clone(),
        None,
        None,
        Some(fake_diode.clone()),
    );
    let state = Arc::new(AppState {
        auth,
        pty_hub: PtyHub::new(),
        bridge,
        room_dir: room.clone(),
        work_dir: work.clone(),
        mux_data_dir: mux_d,
        t1_data_dir: t1_d,
        override_diode_py: Some(fake_diode),
        shutdown: Arc::new(Notify::new()),
    });

    diode_mux::ws::bootstrap_default_panes(&state, &room, &work).await;
    let app = build_router(Arc::clone(&state));
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    // Give fake-claude 300ms to write into scrollback before WS attach
    tokio::time::sleep(Duration::from_millis(300)).await;
    std::env::set_var("PATH", orig_path);

    let panes = state.pty_hub.list_panes();
    let claude_meta = panes
        .iter()
        .find(|p| p.role == diode_mux::pty_hub::PaneRole::Claude)
        .expect("claude pane spawned");

    let mut req = format!("ws://127.0.0.1:{port}/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("Origin", format!("http://127.0.0.1:{port}").parse().unwrap());
    req.headers_mut().insert(
        "Cookie",
        format!("{COOKIE_NAME}={tok}").parse().unwrap(),
    );
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();
    ws.send(WsMsg::Text(
        json!({"type": "attach", "pane_id": claude_meta.id})
            .to_string()
            .into(),
    ))
    .await
    .unwrap();

    let mut out = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if let Ok(Some(Ok(WsMsg::Text(t)))) =
            tokio::time::timeout(Duration::from_millis(250), ws.next()).await
        {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "output" && v["pane_id"] == claude_meta.id {
                out.extend_from_slice(&B64.decode(v["data_b64"].as_str().unwrap()).unwrap());
                if String::from_utf8_lossy(&out).contains("http://127.0.0.1:") {
                    break;
                }
            }
        }
    }
    let text = String::from_utf8_lossy(&out);
    assert!(
        text.contains("CLAUDE_SEES_WORKER=http://127.0.0.1:"),
        "Claude pane missing DIODE_WORKER_URL! Got: {text}"
    );
    // Important #4a: banner line in scrollback must appear once, not duplicated
    assert_eq!(text.matches("CLAUDE_SEES_WORKER=").count(), 1);

    state.pty_hub.shutdown_all();
}

#[tokio::test]
async fn test_uninitialized_room_is_not_created_or_polluted_by_blocked_spawn() {
    let tmp = tempfile::tempdir().unwrap();
    let uncreated_room = tmp.path().join("uninitialized_room");
    let work = tmp.path().join("work");
    let mux_d = tmp.path().join("mux");
    let t1_d = tmp.path().join("t1");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&mux_d).unwrap();
    std::fs::create_dir_all(&t1_d).unwrap();

    let auth = AuthGuard::new(18999);
    let bridge = DiodeBridge::with_t1_dir(
        uncreated_room.clone(),
        t1_d.clone(),
        None,
        None,
        Some(tmp.path().join("missing_diode.py")),
    );
    let state = Arc::new(AppState {
        auth,
        pty_hub: PtyHub::new(),
        bridge,
        room_dir: uncreated_room.clone(),
        work_dir: work.clone(),
        mux_data_dir: mux_d,
        t1_data_dir: t1_d,
        override_diode_py: Some(tmp.path().join("missing_diode.py")),
        shutdown: Arc::new(Notify::new()),
    });

    diode_mux::ws::bootstrap_default_panes(&state, &uncreated_room, &work).await;
    assert!(
        !uncreated_room.exists(),
        "bootstrap_default_panes must not create an empty room_dir before diode.py room runs"
    );
    state.pty_hub.shutdown_all();
}

#[tokio::test]
async fn test_ma_opencode_requires_generated_256bit_password_claude_lacks_it_and_unauthenticated_worker_blocks_claude() {
    let _path_guard = PATH_TEST_LOCK.lock().await;
    let tmp = tempfile::tempdir().unwrap();
    let room = tmp.path().join("room");
    let work = tmp.path().join("work");
    let mux_d = tmp.path().join("mux");
    let t1_d = tmp.path().join("t1");
    let bin_d = tmp.path().join("bin");
    for d in [&room, &work, &mux_d, &t1_d, &bin_d] {
        std::fs::create_dir_all(d).unwrap();
    }

    let ok_diode = tmp.path().join("ok_diode.py");
    std::fs::write(
        &ok_diode,
        r#"import json; print(json.dumps({"format": 1, "room": {"is_room": True, "profile": "ok"}, "seatbelt": "on"}))"#,
    )
    .unwrap();

    // Fake opencode HTTP server enforcing OPENCODE_SERVER_PASSWORD (returns 401 if missing/empty/wrong, 200 if valid)
    let oc_srv_py = tmp.path().join("fake_oc_srv.py");
    std::fs::write(
        &oc_srv_py,
        r#"import base64, http.server, os, sys
port = int(sys.argv[sys.argv.index("--port") + 1])
pw = os.environ.get("OPENCODE_SERVER_PASSWORD", "")
expect = ("Basic " + base64.b64encode(("opencode:" + pw).encode()).decode()) if len(pw) >= 43 else None

class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        auth = self.headers.get("Authorization", "")
        if not expect or auth != expect:
            self.send_response(401)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        body = b"[]"
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

http.server.HTTPServer(("127.0.0.1", port), H).serve_forever()
"#,
    )
    .unwrap();

    #[cfg(unix)]
    let fake_claude = {
        use std::os::unix::fs::PermissionsExt;
        let p = bin_d.join("fake-claude-ma");
        std::fs::write(
            &p,
            "#!/bin/sh\nif [ -n \"$OPENCODE_SERVER_PASSWORD\" ]; then printf 'CLAUDE_PW_PRESENT=1\\n'; else printf 'CLAUDE_PW_PRESENT=0\\n'; fi\nsleep 2\n",
        )
        .unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();

        let oc = bin_d.join("opencode");
        std::fs::write(
            &oc,
            format!(
                "#!/bin/sh\nexec python3 '{}' \"$@\"\n",
                oc_srv_py.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&oc, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    };
    #[cfg(windows)]
    let fake_claude = {
        let p = bin_d.join("fake-claude-ma.cmd");
        std::fs::write(
            &p,
            "@echo off\r\nif defined OPENCODE_SERVER_PASSWORD (echo CLAUDE_PW_PRESENT=1) else (echo CLAUDE_PW_PRESENT=0)\r\n",
        )
        .unwrap();
        let oc = bin_d.join("opencode.cmd");
        std::fs::write(
            &oc,
            format!("@echo off\r\npython \"{}\" %*\r\n", oc_srv_py.display()),
        )
        .unwrap();
        p
    };

    diode_mux::runtime::save_claude_cmd(&mux_d, Some(&fake_claude.to_string_lossy())).unwrap();

    let orig_path = std::env::var_os("PATH").unwrap_or_default();
    let mut paths: Vec<_> = std::env::split_paths(&orig_path).collect();
    paths.insert(0, bin_d.clone());
    std::env::set_var("PATH", std::env::join_paths(paths).unwrap());

    // Part A: mux spawns opencode with 256-bit password -> unauth GET /session is 401, Bridge is online, Claude lacks OPENCODE_SERVER_PASSWORD
    let state_a = Arc::new(AppState {
        auth: AuthGuard::new(18991),
        pty_hub: PtyHub::new(),
        bridge: DiodeBridge::with_t1_dir(
            room.clone(),
            t1_d.clone(),
            None,
            None,
            Some(ok_diode.clone()),
        ),
        room_dir: room.clone(),
        work_dir: work.clone(),
        mux_data_dir: mux_d.clone(),
        t1_data_dir: t1_d.clone(),
        override_diode_py: Some(ok_diode.clone()),
        shutdown: Arc::new(Notify::new()),
    });

    diode_mux::ws::bootstrap_default_panes(&state_a, &room, &work).await;
    std::env::set_var("PATH", &orig_path);

    let w_url = state_a
        .bridge
        .latest()
        .worker
        .url
        .expect("worker url set");
    let w_port: u16 = w_url
        .strip_prefix("http://127.0.0.1:")
        .unwrap()
        .parse()
        .unwrap();

    // Wait up to 3s for spawned opencode python server to listen
    let mut unauth_resp = String::new();
    let wait_dl = Instant::now() + Duration::from_secs(3);
    while Instant::now() < wait_dl {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", w_port)).await {
            let req = format!(
                "GET /session HTTP/1.1\r\nHost: 127.0.0.1:{w_port}\r\nConnection: close\r\n\r\n"
            );
            let _ = s.write_all(req.as_bytes()).await;
            let mut b = Vec::new();
            let _ = s.read_to_end(&mut b).await;
            unauth_resp = String::from_utf8_lossy(&b).to_string();
            if !unauth_resp.is_empty() {
                break;
            }
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        unauth_resp.starts_with("HTTP/1.1 401") || unauth_resp.starts_with("HTTP/1.0 401"),
        "M-A (1): unauthenticated GET /session must return 401, got: {unauth_resp}"
    );

    let polled = state_a.bridge.poll_once().await;
    assert!(
        polled.worker.online,
        "DiodeBridge must authenticate to spawned opencode with generated password"
    );

    let claude_pane = state_a
        .pty_hub
        .list_panes()
        .into_iter()
        .find(|p| p.role == diode_mux::pty_hub::PaneRole::Claude)
        .unwrap();
    let mut claude_txt = String::new();
    let dl_c = Instant::now() + Duration::from_secs(3);
    while Instant::now() < dl_c {
        let (_, sb, _) = state_a.pty_hub.attach(&claude_pane.id).unwrap();
        claude_txt = String::from_utf8_lossy(&sb).to_string();
        if claude_txt.contains("CLAUDE_PW_PRESENT=") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        claude_txt.contains("CLAUDE_PW_PRESENT=0"),
        "M-A (2): Claude pane must not have OPENCODE_SERVER_PASSWORD, got: {claude_txt}"
    );
    state_a.pty_hub.shutdown_all();

    // Part B: An unauthenticated opencode server (returning 200 without auth) MUST block Claude auto-launch (GT-6)
    let unauth_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let unauth_port = unauth_listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = unauth_listener.accept().await {
            tokio::spawn(async move {
                let mut b = [0u8; 1024];
                let _ = sock.read(&mut b).await;
                let _ = sock
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]",
                    )
                    .await;
            });
        }
    });

    let t1_unauth = tmp.path().join("t1_unauth");
    std::fs::create_dir_all(&t1_unauth).unwrap();
    std::fs::write(
        t1_unauth.join("instances.json"),
        format!(
            r#"[{{"name":"open-worker","url":"http://127.0.0.1:{unauth_port}","dir":"{}"}}]"#,
            work.display().to_string().replace('\\', "\\\\")
        ),
    )
    .unwrap();

    let state_b = Arc::new(AppState {
        auth: AuthGuard::new(18992),
        pty_hub: PtyHub::new(),
        bridge: DiodeBridge::with_t1_dir(
            room.clone(),
            t1_unauth.clone(),
            None,
            None,
            Some(ok_diode.clone()),
        ),
        room_dir: room.clone(),
        work_dir: work.clone(),
        mux_data_dir: mux_d,
        t1_data_dir: t1_unauth,
        override_diode_py: Some(ok_diode),
        shutdown: Arc::new(Notify::new()),
    });

    diode_mux::ws::bootstrap_default_panes(&state_b, &room, &work).await;
    let claude_blocked = state_b
        .pty_hub
        .list_panes()
        .into_iter()
        .find(|p| p.role == diode_mux::pty_hub::PaneRole::Claude)
        .unwrap();
    assert!(
        claude_blocked.title.contains("GT-6"),
        "M-A (3): expected GT-6 blocked Claude pane title, got: {}",
        claude_blocked.title
    );
    let mut blk_txt = String::new();
    let dl_b = Instant::now() + Duration::from_secs(3);
    while Instant::now() < dl_b {
        let (_, sb, _) = state_b.pty_hub.attach(&claude_blocked.id).unwrap();
        blk_txt = String::from_utf8_lossy(&sb).to_string();
        if blk_txt.contains("DIODE GATE BLOCKED (GT-6)") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    assert!(
        blk_txt.contains("DIODE GATE BLOCKED (GT-6)") && !blk_txt.contains("CLAUDE_PW_PRESENT="),
        "M-A (3): unauthenticated opencode server must prevent Claude auto-launch, got: {blk_txt}"
    );
    state_b.pty_hub.shutdown_all();
}
