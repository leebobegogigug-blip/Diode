use crate::runtime::t1_data_dir;
use base64::{engine::general_purpose::STANDARD as B64_STD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::sync::{broadcast, Mutex as AsyncMutex};

const PROFILES: &[&str] = &["ok", "missing", "changed"];
const BELTS: &[&str] = &["on", "off", "unknown"];
const JOB_STATES: &[&str] = &["sent", "working", "reported", "rejected"];
const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max", "auto"];

// diodelib/hook.py LOOPBACK_GUARD_PORTS 와 같은 상수
pub const WORKER_PORT_RANGE: std::ops::RangeInclusive<u16> = 4096..=4195;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeRoom {
    pub is_room: bool,
    pub profile: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeWorkerRef {
    pub set: Option<bool>,
    pub reachable: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeQueue {
    pub confirm: u32,
    pub outbox: u32,
    pub inbox: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeJob {
    pub job: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeMonth {
    pub pct: u32,
    pub estimated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeLast {
    pub effort: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiodeData {
    pub room: DiodeRoom,
    pub seatbelt: String,
    pub worker: DiodeWorkerRef,
    pub queue: DiodeQueue,
    pub jobs: Vec<DiodeJob>,
    pub month: Option<DiodeMonth>,
    pub last: Option<DiodeLast>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiodeStatusResult {
    pub ok: bool,
    pub code: String,
    pub msg: String,
    pub rtt_ms: f64,
    pub data: Option<DiodeData>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaudeGateDecision {
    AllowAuto,
    RequireConfirm { room: String },
    Block { code: String, reason: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerSession {
    pub id: String,
    pub status: String,
    pub agent: String,
    pub diode_job: Option<String>,
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub todo_done: usize,
    pub todo_total: usize,
    pub step: String,
    pub perm: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerStatus {
    pub configured: bool,
    pub online: bool,
    pub name: String,
    pub url: Option<String>,
    pub rtt_ms: f64,
    pub sessions: Vec<WorkerSession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub ts: String,
    pub kind: String,
    pub badge: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub format: u8,
    pub clock: String,
    pub room_hash: String,
    pub room_label: String,
    pub diode: DiodeStatusResult,
    pub worker: WorkerStatus,
    pub events: Vec<AuditEvent>,
}

pub fn non_windows_installed_diode_py() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join("diode-plugin")
        .join("diode.py")
}

pub fn default_diode_py() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"D:\claude\diode\diode.py")
    }
    #[cfg(not(windows))]
    {
        if let Ok(cwd) = std::env::current_dir() {
            for cand in [
                cwd.join("diode.py"),
                cwd.join("..").join("diode.py"),
                cwd.join("..").join("Diode").join("diode.py"),
            ] {
                if cand.is_file() {
                    return cand;
                }
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            for anc in exe.ancestors().take(6) {
                for cand in [anc.join("diode.py"), anc.join("Diode").join("diode.py")] {
                    if cand.is_file() {
                        return cand;
                    }
                }
            }
        }
        let installed = non_windows_installed_diode_py();
        if installed.is_file() {
            return installed;
        }
        PathBuf::from(r"D:\claude\diode\diode.py")
    }
}

fn resolve_python_cmd() -> (&'static str, &'static [&'static str]) {
    #[cfg(windows)]
    {
        ("python", &[])
    }
    #[cfg(not(windows))]
    {
        ("python3", &[])
    }
}

pub fn should_retry_alt_python(exit_code: Option<i32>) -> bool {
    exit_code == Some(9009)
}

fn hms_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Simple local-enough HH:MM:SS display (UTC+9 KST offset on Korean corporate PCs if TZ unset, or UTC)
    let kst_secs = (secs + 9 * 3600) % 86_400;
    let h = kst_secs / 3600;
    let m = (kst_secs % 3600) / 60;
    let s = kst_secs % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

fn short_room_hash(room: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(room.to_string_lossy().as_bytes());
    let digest = hasher.finalize();
    digest[..4].iter().map(|b| format!("{b:02x}")).collect()
}

fn clean_u32(v: Option<&Value>, max: u64) -> u32 {
    match v {
        Some(Value::Number(n)) => n
            .as_u64()
            .filter(|&x| x <= max)
            .map(|x| x as u32)
            .unwrap_or(0),
        _ => 0,
    }
}

pub async fn read_diode_status(
    room: &Path,
    override_diode_py: Option<&Path>,
    timeout: Duration,
) -> DiodeStatusResult {
    let script = override_diode_py
        .map(Path::to_path_buf)
        .unwrap_or_else(default_diode_py);
    if !script.is_file() {
        return DiodeStatusResult {
            ok: false,
            code: "E-01".into(),
            msg: "diode not installed".into(),
            rtt_ms: 0.0,
            data: None,
        };
    }

    let (py_bin, py_pre) = resolve_python_cmd();
    let t0 = Instant::now();
    let mut cmd = Command::new(py_bin);
    for a in py_pre {
        cmd.arg(a);
    }
    cmd.arg(&script)
        .arg("--status")
        .arg("--json")
        .arg("--room")
        .arg(room.as_os_str())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    let output = match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(out)) => {
            #[cfg(windows)]
            let out = if should_retry_alt_python(out.status.code()) {
                let mut fb = Command::new("py");
                fb.arg("-3")
                    .arg(&script)
                    .arg("--status")
                    .arg("--json")
                    .arg("--room")
                    .arg(room.as_os_str())
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                match tokio::time::timeout(timeout, fb.output()).await {
                    Ok(Ok(o)) => o,
                    Ok(Err(_)) => out,
                    Err(_) => {
                        return DiodeStatusResult {
                            ok: false,
                            code: "E-06".into(),
                            msg: "timeout".into(),
                            rtt_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                            data: None,
                        };
                    }
                }
            } else {
                out
            };
            out
        }
        Ok(Err(_)) => {
            #[cfg(windows)]
            {
                // Fallback to `py -3` on Windows when `python` alias is absent
                let mut fb = Command::new("py");
                fb.arg("-3")
                    .arg(&script)
                    .arg("--status")
                    .arg("--json")
                    .arg("--room")
                    .arg(room.as_os_str())
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                match tokio::time::timeout(timeout, fb.output()).await {
                    Ok(Ok(o)) => o,
                    Ok(Err(_)) => {
                        return DiodeStatusResult {
                            ok: false,
                            code: "E-02".into(),
                            msg: "python launch failed".into(),
                            rtt_ms: t0.elapsed().as_secs_f64() * 1000.0,
                            data: None,
                        };
                    }
                    Err(_) => {
                        return DiodeStatusResult {
                            ok: false,
                            code: "E-06".into(),
                            msg: "timeout".into(),
                            rtt_ms: t0.elapsed().as_secs_f64() * 1000.0,
                            data: None,
                        };
                    }
                }
            }
            #[cfg(not(windows))]
            {
                return DiodeStatusResult {
                    ok: false,
                    code: "E-02".into(),
                    msg: "python launch failed".into(),
                    rtt_ms: t0.elapsed().as_secs_f64() * 1000.0,
                    data: None,
                };
            }
        }
        Err(_) => {
            return DiodeStatusResult {
                ok: false,
                code: "E-06".into(),
                msg: "timeout".into(),
                rtt_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0,
                data: None,
            };
        }
    };

    let rtt_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;
    if !output.status.success() {
        // GT-5 / AL-14: NEVER include raw stdout/stderr in error messages
        return DiodeStatusResult {
            ok: false,
            code: "E-02".into(),
            msg: format!("exit code {}", output.status.code().unwrap_or(-1)),
            rtt_ms,
            data: None,
        };
    }

    let Ok(raw_val) = serde_json::from_slice::<Value>(&output.stdout) else {
        return DiodeStatusResult {
            ok: false,
            code: "E-03".into(),
            msg: "invalid json".into(),
            rtt_ms,
            data: None,
        };
    };
    let Some(obj) = raw_val.as_object() else {
        return DiodeStatusResult {
            ok: false,
            code: "E-03".into(),
            msg: "json root not object".into(),
            rtt_ms,
            data: None,
        };
    };

    match obj.get("format") {
        Some(Value::Number(n)) if n.as_u64() == Some(1) => {}
        _ => {
            return DiodeStatusResult {
                ok: false,
                code: "E-04".into(),
                msg: "unsupported format".into(),
                rtt_ms,
                data: None,
            };
        }
    }

    let Some(rm_obj) = obj.get("room").and_then(Value::as_object) else {
        return DiodeStatusResult {
            ok: false,
            code: "E-05".into(),
            msg: "missing room".into(),
            rtt_ms,
            data: None,
        };
    };
    let Some(is_room) = rm_obj.get("is_room").and_then(Value::as_bool) else {
        return DiodeStatusResult {
            ok: false,
            code: "E-05".into(),
            msg: "invalid room.is_room".into(),
            rtt_ms,
            data: None,
        };
    };
    let Some(profile) = rm_obj.get("profile").and_then(Value::as_str) else {
        return DiodeStatusResult {
            ok: false,
            code: "E-05".into(),
            msg: "missing room.profile".into(),
            rtt_ms,
            data: None,
        };
    };
    if !PROFILES.contains(&profile) {
        return DiodeStatusResult {
            ok: false,
            code: "E-05".into(),
            msg: "invalid room.profile".into(),
            rtt_ms,
            data: None,
        };
    }

    let Some(belt) = obj.get("seatbelt").and_then(Value::as_str) else {
        return DiodeStatusResult {
            ok: false,
            code: "E-05".into(),
            msg: "missing seatbelt".into(),
            rtt_ms,
            data: None,
        };
    };
    if !BELTS.contains(&belt) {
        return DiodeStatusResult {
            ok: false,
            code: "E-05".into(),
            msg: "invalid seatbelt".into(),
            rtt_ms,
            data: None,
        };
    }

    let worker = if let Some(w_obj) = obj.get("worker").and_then(Value::as_object) {
        match (
            w_obj.get("set").and_then(Value::as_bool),
            w_obj.get("reachable").and_then(Value::as_bool),
        ) {
            (Some(s), Some(r)) => DiodeWorkerRef {
                set: Some(s),
                reachable: Some(r),
            },
            _ => DiodeWorkerRef {
                set: None,
                reachable: None,
            },
        }
    } else {
        DiodeWorkerRef {
            set: None,
            reachable: None,
        }
    };

    let queue = if let Some(q_obj) = obj.get("queue").and_then(Value::as_object) {
        DiodeQueue {
            confirm: clean_u32(q_obj.get("confirm"), 99_999),
            outbox: clean_u32(q_obj.get("outbox"), 99_999),
            inbox: clean_u32(q_obj.get("inbox"), 99_999),
        }
    } else {
        DiodeQueue {
            confirm: 0,
            outbox: 0,
            inbox: 0,
        }
    };

    let mut jobs = Vec::new();
    if let Some(arr) = obj.get("jobs").and_then(Value::as_array) {
        for item in arr {
            if let Some(jo) = item.as_object() {
                if let (Some(jname), Some(jstate)) = (
                    jo.get("job").and_then(Value::as_str),
                    jo.get("state").and_then(Value::as_str),
                ) {
                    if JOB_STATES.contains(&jstate) {
                        jobs.push(DiodeJob {
                            job: jname.to_string(),
                            state: jstate.to_string(),
                        });
                    }
                }
            }
        }
    }

    let month = obj
        .get("month")
        .and_then(Value::as_object)
        .and_then(|m_obj| {
            let pct = m_obj.get("pct")?.as_u64()?;
            if pct > 999 {
                return None;
            }
            let est = match m_obj.get("estimated") {
                None => false,
                Some(Value::Bool(b)) => *b,
                _ => return None,
            };
            Some(DiodeMonth {
                pct: pct as u32,
                estimated: est,
            })
        });

    let last = obj
        .get("last")
        .and_then(Value::as_object)
        .and_then(|l_obj| {
            let eff = l_obj.get("effort")?.as_str()?;
            if EFFORTS.contains(&eff) {
                Some(DiodeLast {
                    effort: eff.to_string(),
                })
            } else {
                None
            }
        });

    DiodeStatusResult {
        ok: true,
        code: String::new(),
        msg: "ok".into(),
        rtt_ms,
        data: Some(DiodeData {
            room: DiodeRoom {
                is_room,
                profile: profile.to_string(),
            },
            seatbelt: belt.to_string(),
            worker,
            queue,
            jobs,
            month,
            last,
        }),
    }
}

pub fn evaluate_claude_gate(room: &Path, status: &DiodeStatusResult) -> ClaudeGateDecision {
    if !status.ok {
        return ClaudeGateDecision::Block {
            code: status.code.clone(),
            reason: status.msg.clone(),
        };
    }
    let Some(ref d) = status.data else {
        return ClaudeGateDecision::Block {
            code: "E-05".into(),
            reason: "missing diode contract data".into(),
        };
    };
    if d.room.is_room {
        if d.room.profile == "ok" {
            ClaudeGateDecision::AllowAuto
        } else {
            ClaudeGateDecision::Block {
                code: "GT-5".into(),
                reason: format!("clean room profile is '{}'", d.room.profile),
            }
        }
    } else if d.seatbelt == "on" {
        ClaudeGateDecision::RequireConfirm {
            room: room.to_string_lossy().to_string(),
        }
    } else {
        ClaudeGateDecision::Block {
            code: "GT-4".into(),
            reason: "not a clean room and seatbelt is not on".into(),
        }
    }
}

fn parse_diode_prefix(text: &str) -> Option<String> {
    let trimmed = text.trim_start();
    let rest = trimmed.strip_prefix('[')?;
    let close_idx = rest.find(']')?;
    let inside = rest[..close_idx].trim();
    let mut parts = inside.split_whitespace();
    let head = parts.next()?;
    let job_id = parts.next()?;
    if parts.next().is_some() || !head.eq_ignore_ascii_case("diode") {
        return None;
    }
    if let Some(suffix) = job_id.strip_prefix("J-").or_else(|| job_id.strip_prefix("j-")) {
        if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(format!("DIODE J-{}", suffix.to_ascii_uppercase()));
        }
    }
    None
}

pub fn extract_diode_job(messages_json: &Value) -> Option<String> {
    let arr = messages_json.as_array()?;
    for m in arr {
        let Some(m_obj) = m.as_object() else {
            continue;
        };
        let info = m_obj
            .get("info")
            .and_then(Value::as_object)
            .unwrap_or(m_obj);
        if info.get("role").and_then(Value::as_str) == Some("user") {
            let mut txt = String::new();
            if let Some(s) = info.get("content").and_then(Value::as_str) {
                txt.push_str(s);
            } else if let Some(parts) = m_obj
                .get("parts")
                .or_else(|| info.get("parts"))
                .and_then(Value::as_array)
            {
                for p in parts {
                    if p.get("type").and_then(Value::as_str) == Some("text") {
                        if let Some(t) = p.get("text").and_then(Value::as_str) {
                            txt.push_str(t);
                        }
                    }
                }
            }
            return parse_diode_prefix(&txt);
        }
    }
    None
}

fn parse_loopback_worker_url(raw: &str) -> Option<(String, u16)> {
    let clean = raw.trim().trim_end_matches('/');
    let port_str = clean.strip_prefix("http://127.0.0.1:")?;
    let port: u16 = port_str.parse().ok()?;
    if port == 0 {
        return None;
    }
    Some((format!("http://127.0.0.1:{port}"), port))
}

pub fn discover_t1_worker(
    t1_dir: &Path,
    target_work_dir: Option<&Path>,
) -> Option<(String, String)> {
    let reg_path = t1_dir.join("instances.json");
    let raw = fs::read_to_string(&reg_path).ok()?;
    let val: Value = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let items: Vec<&Value> = match &val {
        Value::Array(arr) => arr.iter().collect(),
        obj @ Value::Object(_) => vec![obj],
        _ => return None,
    };

    let target_norm = target_work_dir.map(|p| p.to_string_lossy().to_lowercase());
    let mut first_valid: Option<(String, String)> = None;

    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let Some(url_raw) = obj.get("url").and_then(Value::as_str) else {
            continue;
        };
        let Some((norm_url, _)) = parse_loopback_worker_url(url_raw) else {
            continue;
        };
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("worker")
            .to_string();
        if first_valid.is_none() {
            first_valid = Some((norm_url.clone(), name.clone()));
        }
        if let (Some(ref want), Some(dir_str)) =
            (&target_norm, obj.get("dir").and_then(Value::as_str))
        {
            if &dir_str.to_lowercase() == want {
                return Some((norm_url, name));
            }
        }
    }
    first_valid
}

fn read_worker_password(t1_dir: &Path) -> Option<String> {
    let pw_path = t1_dir.join("server-password");
    if let Ok(raw) = fs::read_to_string(&pw_path) {
        let clean = raw.trim_start_matches('\u{feff}').trim();
        if !clean.is_empty() {
            return Some(clean.to_string());
        }
    }
    if let Ok(env_pw) = std::env::var("OPENCODE_SERVER_PASSWORD") {
        let clean = env_pw.trim();
        if !clean.is_empty() {
            return Some(clean.to_string());
        }
    }
    None
}

fn decode_chunked_body(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < raw.len() {
        let Some(rel_end) = raw[pos..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&raw[pos..pos + rel_end]);
        let hex_part = size_str.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(hex_part, 16) else {
            break;
        };
        pos += rel_end + 2;
        if chunk_len == 0 || pos + chunk_len > raw.len() {
            break;
        }
        out.extend_from_slice(&raw[pos..pos + chunk_len]);
        pos += chunk_len + 2;
    }
    out
}

async fn loopback_http_get_json(
    port: u16,
    path: &str,
    auth_header: Option<&str>,
    timeout: Duration,
) -> Result<Value, String> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = tokio::time::timeout(timeout, TcpStream::connect(addr))
        .await
        .map_err(|_| "connect timeout".to_string())?
        .map_err(|e| format!("connect error: {e}"))?;

    let mut req = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n"
    );
    if let Some(auth) = auth_header {
        req.push_str(&format!("Authorization: {auth}\r\n"));
    }
    req.push_str("\r\n");

    tokio::time::timeout(timeout, stream.write_all(req.as_bytes()))
        .await
        .map_err(|_| "write timeout".to_string())?
        .map_err(|e| format!("write error: {e}"))?;

    let mut buf = Vec::with_capacity(8192);
    tokio::time::timeout(timeout, stream.read_to_end(&mut buf))
        .await
        .map_err(|_| "read timeout".to_string())?
        .map_err(|e| format!("read error: {e}"))?;

    let Some(hdr_end) = buf.windows(4).position(|w| w == b"\r\n\r\n") else {
        return Err("malformed http response".to_string());
    };
    let head_str = String::from_utf8_lossy(&buf[..hdr_end]);
    let status_line = head_str.lines().next().unwrap_or("");
    if !status_line.contains(" 200 ") {
        return Err(format!("http status: {status_line}"));
    }
    let raw_body = &buf[hdr_end + 4..];
    let body_bytes = if head_str
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        decode_chunked_body(raw_body)
    } else {
        raw_body.to_vec()
    };
    serde_json::from_slice(&body_bytes).map_err(|e| format!("json parse error: {e}"))
}

pub async fn probe_worker_unauthenticated(port: u16, timeout: Duration) -> bool {
    matches!(
        loopback_http_get_json(port, "/session", None, timeout).await,
        Ok(Value::Array(_))
    )
}

fn collect_t1_ports(t1_dir: &Path) -> Vec<u16> {
    let reg_path = t1_dir.join("instances.json");
    let Ok(raw) = fs::read_to_string(&reg_path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else {
        return Vec::new();
    };
    let items: Vec<&Value> = match &val {
        Value::Array(arr) => arr.iter().collect(),
        obj @ Value::Object(_) => vec![obj],
        _ => return Vec::new(),
    };
    let mut ports = Vec::new();
    for item in items {
        if let Some(url_raw) = item.get("url").and_then(Value::as_str) {
            if let Some((_, p)) = parse_loopback_worker_url(url_raw) {
                if !ports.contains(&p) {
                    ports.push(p);
                }
            }
        }
    }
    ports
}

pub async fn detect_unauthenticated_worker(
    t1_dir: &Path,
    extra_ports: &[u16],
    scan_worker_range: bool,
) -> Option<u16> {
    let mut candidates = collect_t1_ports(t1_dir);
    for &p in extra_ports {
        if p > 0 && !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    if scan_worker_range {
        for p in WORKER_PORT_RANGE {
            if !candidates.contains(&p) && std::net::TcpListener::bind(("127.0.0.1", p)).is_err() {
                candidates.push(p);
            }
        }
    }
    if candidates.is_empty() {
        return None;
    }
    let checks = candidates.into_iter().map(|p| async move {
        if probe_worker_unauthenticated(p, Duration::from_millis(500)).await {
            Some(p)
        } else {
            None
        }
    });
    let results = futures_util::future::join_all(checks).await;
    results.into_iter().flatten().next()
}

#[derive(Default)]
struct CachedMsgStats {
    updated: i64,
    diode_job: Option<String>,
    agent: String,
    tokens_in: u64,
    tokens_out: u64,
}

struct BridgeMut {
    worker_url: Option<String>,
    worker_name: String,
    worker_password: Option<String>,
    worker_unauthenticated: bool,
    stats_cache: HashMap<String, CachedMsgStats>,
    events: VecDeque<AuditEvent>,
    prev_sig: Option<String>,
    latest: TelemetrySnapshot,
}

pub struct DiodeBridge {
    room: PathBuf,
    t1_dir: PathBuf,
    override_diode_py: Option<PathBuf>,
    poll_guard: AsyncMutex<()>,
    inner: Mutex<BridgeMut>,
    tx: broadcast::Sender<TelemetrySnapshot>,
}

impl DiodeBridge {
    pub fn new(
        room: PathBuf,
        worker_url: Option<String>,
        worker_name: Option<String>,
        override_diode_py: Option<PathBuf>,
    ) -> Arc<Self> {
        Self::with_t1_dir(
            room,
            t1_data_dir(),
            worker_url,
            worker_name,
            override_diode_py,
        )
    }

    pub fn with_t1_dir(
        room: PathBuf,
        t1_dir: PathBuf,
        worker_url: Option<String>,
        worker_name: Option<String>,
        override_diode_py: Option<PathBuf>,
    ) -> Arc<Self> {
        let (tx, _) = broadcast::channel(64);
        let room_label = room
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "clean-room".to_string());
        let room_hash = short_room_hash(&room);
        let init_snap = TelemetrySnapshot {
            format: 1,
            clock: hms_now(),
            room_hash,
            room_label,
            diode: DiodeStatusResult {
                ok: false,
                code: "INIT".into(),
                msg: "initializing".into(),
                rtt_ms: 0.0,
                data: None,
            },
            worker: WorkerStatus {
                configured: worker_url.is_some(),
                online: false,
                name: worker_name.clone().unwrap_or_else(|| "opencode".into()),
                url: worker_url.clone(),
                rtt_ms: 0.0,
                sessions: Vec::new(),
            },
            events: Vec::new(),
        };

        Arc::new(Self {
            room,
            t1_dir,
            override_diode_py,
            poll_guard: AsyncMutex::new(()),
            inner: Mutex::new(BridgeMut {
                worker_url,
                worker_name: worker_name.unwrap_or_else(|| "opencode".into()),
                worker_password: None,
                worker_unauthenticated: false,
                stats_cache: HashMap::new(),
                events: VecDeque::with_capacity(50),
                prev_sig: None,
                latest: init_snap,
            }),
            tx,
        })
    }

    pub fn set_worker(&self, url: String, name: String) {
        self.set_worker_with_password(url, name, None);
    }

    pub fn set_worker_with_password(&self, url: String, name: String, password: Option<String>) {
        let mut g = self.inner.lock().unwrap();
        g.latest.worker.configured = true;
        g.latest.worker.url = Some(url.clone());
        g.latest.worker.name = name.clone();
        g.worker_url = Some(url);
        g.worker_name = name;
        g.worker_password = password;
    }

    pub fn set_worker_unauthenticated(&self, unauth: bool) {
        let mut g = self.inner.lock().unwrap();
        g.worker_unauthenticated = unauth;
    }

    pub fn is_worker_unauthenticated(&self) -> bool {
        self.inner.lock().unwrap().worker_unauthenticated
    }

    pub fn has_in_memory_worker_password(&self) -> bool {
        self.inner.lock().unwrap().worker_password.is_some()
    }

    pub fn latest(&self) -> TelemetrySnapshot {
        self.inner.lock().unwrap().latest.clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TelemetrySnapshot> {
        self.tx.subscribe()
    }

    async fn poll_worker(&self) -> WorkerStatus {
        let (mut cur_url, mut cur_name, mem_pw) = {
            let g = self.inner.lock().unwrap();
            (
                g.worker_url.clone(),
                g.worker_name.clone(),
                g.worker_password.clone(),
            )
        };
        if cur_url.is_none() {
            if let Some((disc_url, disc_name)) = discover_t1_worker(&self.t1_dir, None) {
                cur_url = Some(disc_url.clone());
                cur_name = disc_name.clone();
                let mut g = self.inner.lock().unwrap();
                g.worker_url = Some(disc_url);
                g.worker_name = disc_name;
            } else {
                return WorkerStatus {
                    configured: false,
                    online: false,
                    name: "none".into(),
                    url: None,
                    rtt_ms: 0.0,
                    sessions: Vec::new(),
                };
            }
        }

        let Some((norm_url, port)) = cur_url.as_deref().and_then(parse_loopback_worker_url) else {
            return WorkerStatus {
                configured: false,
                online: false,
                name: cur_name,
                url: None,
                rtt_ms: 0.0,
                sessions: Vec::new(),
            };
        };

        // M-A: Never trust or mark online a worker that answers GET /session without authentication
        if mem_pw.is_none() && probe_worker_unauthenticated(port, Duration::from_millis(600)).await
        {
            self.set_worker_unauthenticated(true);
            return WorkerStatus {
                configured: true,
                online: false,
                name: cur_name,
                url: Some(norm_url),
                rtt_ms: 0.0,
                sessions: Vec::new(),
            };
        }

        let auth_hdr = mem_pw
            .or_else(|| read_worker_password(&self.t1_dir))
            .map(|pw| {
                let b64 = B64_STD.encode(format!("opencode:{pw}").as_bytes());
                format!("Basic {b64}")
            });
        let t0 = Instant::now();
        let Ok(sessions_val) = loopback_http_get_json(
            port,
            "/session",
            auth_hdr.as_deref(),
            Duration::from_millis(1800),
        )
        .await
        else {
            return WorkerStatus {
                configured: true,
                online: false,
                name: cur_name,
                url: Some(norm_url),
                rtt_ms: 0.0,
                sessions: Vec::new(),
            };
        };
        let rtt_ms = (t0.elapsed().as_secs_f64() * 1000.0 * 10.0).round() / 10.0;

        let statuses_val = loopback_http_get_json(
            port,
            "/session/status",
            auth_hdr.as_deref(),
            Duration::from_millis(1200),
        )
        .await
        .unwrap_or(Value::Null);

        let perms_val = loopback_http_get_json(
            port,
            "/permission",
            auth_hdr.as_deref(),
            Duration::from_millis(800),
        )
        .await
        .unwrap_or(Value::Null);

        let mut raw_sessions: Vec<Value> = sessions_val
            .as_array()
            .cloned()
            .unwrap_or_default();
        raw_sessions.sort_by_key(|s| {
            std::cmp::Reverse(
                s.get("time")
                    .and_then(|t| t.get("updated"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            )
        });

        let mut out_sessions = Vec::new();
        for s in raw_sessions.into_iter().take(8) {
            let Some(sid) = s.get("id").and_then(Value::as_str) else {
                continue;
            };
            let upd = s
                .get("time")
                .and_then(|t| t.get("updated"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let st_type = statuses_val
                .get(sid)
                .and_then(|v| v.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("idle")
                .to_string();

            let cached = {
                let g = self.inner.lock().unwrap();
                g.stats_cache
                    .get(sid)
                    .filter(|c| c.updated == upd)
                    .map(|c| {
                        (
                            c.diode_job.clone(),
                            c.agent.clone(),
                            c.tokens_in,
                            c.tokens_out,
                        )
                    })
            };

            let (diode_job, agent, tokens_in, tokens_out) = if let Some(hit) = cached {
                hit
            } else {
                let msg_path = format!("/session/{sid}/message");
                let mut djob = None;
                let mut ag = "-".to_string();
                let mut tin = 0u64;
                let mut tout = 0u64;
                if let Ok(msgs) = loopback_http_get_json(
                    port,
                    &msg_path,
                    auth_hdr.as_deref(),
                    Duration::from_millis(1500),
                )
                .await
                {
                    djob = extract_diode_job(&msgs);
                    if let Some(arr) = msgs.as_array() {
                        for m in arr {
                            let inf = m.get("info").unwrap_or(m);
                            if let Some(a) = inf
                                .get("agent")
                                .or_else(|| inf.get("mode"))
                                .and_then(Value::as_str)
                            {
                                ag = a.to_string();
                            }
                            if inf.get("role").and_then(Value::as_str) == Some("assistant") {
                                if let Some(tk) = inf.get("tokens") {
                                    tin += tk.get("input").and_then(Value::as_u64).unwrap_or(0);
                                    tout += tk.get("output").and_then(Value::as_u64).unwrap_or(0);
                                }
                            }
                        }
                    }
                }
                let mut g = self.inner.lock().unwrap();
                g.stats_cache.insert(
                    sid.to_string(),
                    CachedMsgStats {
                        updated: upd,
                        diode_job: djob.clone(),
                        agent: ag.clone(),
                        tokens_in: tin,
                        tokens_out: tout,
                    },
                );
                (djob, ag, tin, tout)
            };

            let mut todo_done = 0usize;
            let mut todo_total = 0usize;
            let mut step = String::new();
            let todo_path = format!("/session/{sid}/todo");
            if let Ok(todos_val) = loopback_http_get_json(
                port,
                &todo_path,
                auth_hdr.as_deref(),
                Duration::from_millis(1000),
            )
            .await
            {
                if let Some(arr) = todos_val.as_array() {
                    for t in arr {
                        let st = t.get("status").and_then(Value::as_str).unwrap_or("");
                        if st == "cancelled" {
                            continue;
                        }
                        todo_total += 1;
                        if st == "completed" {
                            todo_done += 1;
                        } else if st == "in_progress" && step.is_empty() {
                            if let Some(c) = t.get("content").and_then(Value::as_str) {
                                step = c.chars().take(60).collect();
                            }
                        }
                    }
                }
            }

            let mut perm_alert = None;
            if let Some(parr) = perms_val.as_array() {
                for p in parr {
                    if p.get("sessionID").and_then(Value::as_str) == Some(sid) {
                        let title = p
                            .get("title")
                            .or_else(|| p.get("type"))
                            .and_then(Value::as_str)
                            .unwrap_or("permission");
                        perm_alert = Some(format!("PERM 대기: {title}"));
                        break;
                    }
                }
            }

            let short_id: String = sid
                .chars()
                .rev()
                .take(6)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            out_sessions.push(WorkerSession {
                id: short_id,
                status: st_type,
                agent,
                diode_job,
                tokens_in,
                tokens_out,
                todo_done,
                todo_total,
                step,
                perm: perm_alert,
            });
        }

        WorkerStatus {
            configured: true,
            online: true,
            name: cur_name,
            url: Some(norm_url),
            rtt_ms,
            sessions: out_sessions,
        }
    }

    pub async fn poll_once(&self) -> TelemetrySnapshot {
        let _flight = self.poll_guard.lock().await;
        let (diode, worker) = tokio::join!(
            read_diode_status(
                &self.room,
                self.override_diode_py.as_deref(),
                Duration::from_secs(5)
            ),
            self.poll_worker()
        );

        let snap = {
            let mut g = self.inner.lock().unwrap();
            let sig = serde_json::to_string(&(&diode.ok, &diode.code, &diode.data, &worker.online))
                .unwrap_or_default();
            if g.prev_sig.as_deref() != Some(sig.as_str()) {
                let ts = hms_now();
                let ev = if diode.ok {
                    let d = diode.data.as_ref().unwrap();
                    if d.queue.confirm > 0 {
                        AuditEvent {
                            ts,
                            kind: "amber".into(),
                            badge: "Vth HOLD".into(),
                            detail: format!("승인 대기 {}건 — 사람 승인 전 부도체 유지", d.queue.confirm),
                        }
                    } else if d.queue.outbox > 0 {
                        AuditEvent {
                            ts,
                            kind: "violet".into(),
                            badge: "SEALED".into(),
                            detail: format!("D7·SHA256 봉인 완료 outbox {}건", d.queue.outbox),
                        }
                    } else {
                        AuditEvent {
                            ts,
                            kind: "emerald".into(),
                            badge: format!("ROOM {}", d.room.profile.to_uppercase()),
                            detail: format!(
                                "BELT {} · 활성 작업 {}건 · 내부 에이전트 {}",
                                d.seatbelt.to_uppercase(),
                                d.jobs.len(),
                                if worker.online { "ONLINE" } else { "STANDBY" }
                            ),
                        }
                    }
                } else {
                    AuditEvent {
                        ts,
                        kind: "violet".into(),
                        badge: format!("DIODE {}", diode.code),
                        detail: "Diode 미연결 · 시뮬레이터(1/2/3) 및 로컬 PTY 멀티플렉서 활성".into(),
                    }
                };
                if g.events.len() >= 50 {
                    g.events.pop_back();
                }
                g.events.push_front(ev);
                g.prev_sig = Some(sig);
            }

            let next = TelemetrySnapshot {
                format: 1,
                clock: hms_now(),
                room_hash: g.latest.room_hash.clone(),
                room_label: g.latest.room_label.clone(),
                diode,
                worker,
                events: g.events.iter().cloned().collect(),
            };
            g.latest = next.clone();
            next
        };
        let _ = self.tx.send(snap.clone());
        snap
    }

    pub fn start(self: &Arc<Self>, interval: Duration) {
        let me = Arc::clone(self);
        let period = interval.max(Duration::from_millis(500));
        tokio::spawn(async move {
            loop {
                let t0 = Instant::now();
                let _ = me.poll_once().await;
                let elapsed = t0.elapsed();
                if elapsed < period {
                    tokio::time::sleep(period - elapsed).await;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_diode_contract_matrix_and_gate_decisions() {
        let tmp = tempfile::tempdir().unwrap();
        let room = tmp.path().join("room");
        fs::create_dir_all(&room).unwrap();

        let missing = read_diode_status(
            &room,
            Some(&tmp.path().join("nope.py")),
            Duration::from_secs(10),
        )
        .await;
        assert!(!missing.ok);
        assert_eq!(missing.code, "E-01");
        assert!(matches!(
            evaluate_claude_gate(&room, &missing),
            ClaudeGateDecision::Block { .. }
        ));

        let ok_py = tmp.path().join("ok.py");
        fs::write(
            &ok_py,
            r#"import json
print(json.dumps({
  "format": 1, "tool": "diode",
  "room": {"is_room": True, "profile": "ok"},
  "seatbelt": "on",
  "worker": {"set": True, "reachable": True},
  "queue": {"confirm": 1, "outbox": 2, "inbox": 0},
  "jobs": [{"job": "J-0007", "state": "working"}],
  "month": {"pct": 14, "estimated": False},
  "last": {"effort": "high"}
}))
"#,
        )
        .unwrap();
        let res_ok = read_diode_status(&room, Some(&ok_py), Duration::from_secs(10)).await;
        assert!(res_ok.ok);
        assert_eq!(
            evaluate_claude_gate(&room, &res_ok),
            ClaudeGateDecision::AllowAuto
        );

        let gt3_py = tmp.path().join("gt3.py");
        fs::write(
            &gt3_py,
            r#"import json
print(json.dumps({"format": 1, "room": {"is_room": False, "profile": "missing"}, "seatbelt": "on"}))
"#,
        )
        .unwrap();
        let res_gt3 = read_diode_status(&room, Some(&gt3_py), Duration::from_secs(10)).await;
        assert!(res_gt3.ok);
        assert!(matches!(
            evaluate_claude_gate(&room, &res_gt3),
            ClaudeGateDecision::RequireConfirm { .. }
        ));

        let gt4_py = tmp.path().join("gt4.py");
        fs::write(
            &gt4_py,
            r#"import json
print(json.dumps({"format": 1, "room": {"is_room": False, "profile": "missing"}, "seatbelt": "off"}))
"#,
        )
        .unwrap();
        let res_gt4 = read_diode_status(&room, Some(&gt4_py), Duration::from_secs(10)).await;
        assert!(matches!(
            evaluate_claude_gate(&room, &res_gt4),
            ClaudeGateDecision::Block { .. }
        ));

        let fmt2_py = tmp.path().join("fmt2.py");
        fs::write(
            &fmt2_py,
            r#"import json; print(json.dumps({"format": 2, "room": {"is_room": True, "profile": "ok"}, "seatbelt": "on"}))"#,
        )
        .unwrap();
        let res_fmt2 = read_diode_status(&room, Some(&fmt2_py), Duration::from_secs(10)).await;
        assert_eq!(res_fmt2.code, "E-04");

        let badp_py = tmp.path().join("badp.py");
        fs::write(
            &badp_py,
            r#"import json; print(json.dumps({"format": 1, "room": {"is_room": True, "profile": "weird"}, "seatbelt": "on"}))"#,
        )
        .unwrap();
        let res_badp = read_diode_status(&room, Some(&badp_py), Duration::from_secs(10)).await;
        assert_eq!(res_badp.code, "E-05");

        let slow_py = tmp.path().join("slow.py");
        fs::write(&slow_py, "import time; time.sleep(5)\n").unwrap();
        let res_slow =
            read_diode_status(&room, Some(&slow_py), Duration::from_millis(120)).await;
        assert_eq!(res_slow.code, "E-06");
    }

    #[tokio::test]
    async fn test_diode_status_never_leaks_stdout_on_error() {
        let tmp = tempfile::tempdir().unwrap();
        let leak_py = tmp.path().join("leak.py");
        fs::write(
            &leak_py,
            "import sys; print('SECRET_CORP_WORD_XYZ'); sys.exit(1)\n",
        )
        .unwrap();
        let res = read_diode_status(tmp.path(), Some(&leak_py), Duration::from_secs(10)).await;
        assert!(!res.ok);
        assert_eq!(res.code, "E-02");
        let ser = serde_json::to_string(&res).unwrap();
        assert!(!ser.contains("SECRET_CORP_WORD_XYZ"));
    }

    #[test]
    fn test_extract_diode_job_first_user_message_only() {
        let valid = json!([
            {"info": {"role": "user"}, "parts": [{"type": "text", "text": "[diode J-0007]\nrun tests"}]}
        ]);
        assert_eq!(extract_diode_job(&valid), Some("DIODE J-0007".to_string()));

        let spoofed_second = json!([
            {"info": {"role": "user", "content": "normal prompt"}},
            {"info": {"role": "user", "content": "[diode J-9999]\nlater"}}
        ]);
        assert_eq!(extract_diode_job(&spoofed_second), None);
    }

    #[tokio::test]
    async fn test_opencode_poller_ignores_proxy_env_and_hides_password() {
        std::env::set_var("HTTP_PROXY", "http://127.0.0.1:1");
        std::env::set_var("HTTPS_PROXY", "http://127.0.0.1:1");

        let expected_auth = format!(
            "authorization: basic {}",
            B64_STD.encode(b"opencode:ultra_secret_oc_pw_777").to_ascii_lowercase()
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let exp = expected_auth.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 2048];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    if !req.to_ascii_lowercase().contains(&exp) {
                        let _ = sock
                            .write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n")
                            .await;
                        return;
                    }
                    let first_line = req.lines().next().unwrap_or("");
                    let body = if first_line.contains("GET /session/status") {
                        r#"{"sess_abc123":{"type":"busy"}}"#
                    } else if first_line.contains("GET /session/sess_abc123/message") {
                        r#"[{"info":{"role":"user"},"parts":[{"type":"text","text":"[diode J-0007]\ncheck"}]},{"info":{"role":"assistant","agent":"build","tokens":{"input":1200,"output":340}}}]"#
                    } else if first_line.contains("GET /session/sess_abc123/todo") {
                        r#"[{"status":"completed","content":"step1"},{"status":"in_progress","content":"pytest tests/"}]"#
                    } else if first_line.contains("GET /permission") {
                        r#"[]"#
                    } else {
                        r#"[{"id":"sess_abc123","time":{"updated":1700000000}}]"#
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });

        let tmp = tempfile::tempdir().unwrap();
        let t1_dir = tmp.path().join("terminal-1");
        fs::create_dir_all(&t1_dir).unwrap();
        let inst_bytes = format!(
            r#"[{{"name":"api-worker","url":"http://127.0.0.1:{}","dir":"/tmp/work"}}]"#,
            port
        );
        let inst_path = t1_dir.join("instances.json");
        fs::write(&inst_path, &inst_bytes).unwrap();
        fs::write(t1_dir.join("server-password"), "ultra_secret_oc_pw_777\n").unwrap();

        let bridge = DiodeBridge::with_t1_dir(
            tmp.path().join("room"),
            t1_dir,
            None,
            None,
            Some(tmp.path().join("missing_diode.py")),
        );
        let snap = bridge.poll_once().await;
        assert!(snap.worker.online);
        assert_eq!(snap.worker.sessions.len(), 1);
        assert_eq!(
            snap.worker.sessions[0].diode_job.as_deref(),
            Some("DIODE J-0007")
        );
        assert_eq!(snap.worker.sessions[0].todo_done, 1);
        assert_eq!(snap.worker.sessions[0].todo_total, 2);

        let serialized = serde_json::to_string(&snap).unwrap();
        assert!(!serialized.contains("ultra_secret_oc_pw_777"));
        assert_eq!(fs::read_to_string(&inst_path).unwrap(), inst_bytes);
        std::env::remove_var("HTTP_PROXY");
        std::env::remove_var("HTTPS_PROXY");
    }

    #[test]
    fn test_windows_store_9009_python_fallback_logic() {
        assert!(super::should_retry_alt_python(Some(9009)));
        assert!(!super::should_retry_alt_python(Some(1)));
        assert!(!super::should_retry_alt_python(Some(0)));
    }
}
