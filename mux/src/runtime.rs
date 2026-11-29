use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RuntimeInfo {
    pub pid: u32,
    pub port: u16,
    pub token: String,
    pub auth_url: String,
}

// diodelib/hook.py LOOPBACK_GUARD_PORTS 와 같은 상수
pub const MUX_PORT_RANGE: std::ops::RangeInclusive<u16> = 8795..=8814;

fn base_app_data() -> PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.trim().is_empty() {
            return PathBuf::from(local);
        }
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local").join("share")
}

pub fn data_dir() -> PathBuf {
    base_app_data().join("diode-mux")
}

pub fn t1_data_dir() -> PathBuf {
    base_app_data().join("terminal-1")
}

pub fn is_valid_claude_cmd(s: &str) -> bool {
    let trimmed = s.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 200
        && !trimmed.chars().any(|c| {
            c.is_control()
                || matches!(c, ';' | '&' | '|' | '<' | '>' | '^' | '%' | '"')
        })
}

fn read_settings_map(dir: &Path) -> Map<String, Value> {
    let path = dir.join("settings.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return Map::new();
    };
    let clean = raw.trim_start_matches('\u{feff}');
    match serde_json::from_str::<Value>(clean) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

fn read_cmd_from_dir(dir: &Path) -> Option<String> {
    let map = read_settings_map(dir);
    let cand = map.get("claude_cmd")?.as_str()?.trim();
    if is_valid_claude_cmd(cand) {
        Some(cand.to_string())
    } else {
        None
    }
}

pub fn resolve_claude_cmd(mux_dir: &Path, t1_dir: &Path) -> String {
    read_cmd_from_dir(mux_dir)
        .or_else(|| read_cmd_from_dir(t1_dir))
        .unwrap_or_else(|| "claude".to_string())
}

fn atomic_write_bytes(path: &Path, bytes: &[u8], restricted: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
        #[cfg(unix)]
        if restricted {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
        }
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        #[cfg(unix)]
        let mut f = {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mode = if restricted { 0o600 } else { 0o644 };
            let file = fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(mode)
                .open(&tmp)?;
            if restricted {
                let _ = file.set_permissions(fs::Permissions::from_mode(0o600));
            }
            file
        };
        #[cfg(not(unix))]
        let mut f = {
            let _ = restricted;
            fs::File::create(&tmp)?
        };
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

pub fn save_claude_cmd(mux_dir: &Path, cmd: Option<&str>) -> Result<String, String> {
    let mut map = read_settings_map(mux_dir);
    if !map.contains_key("version") {
        map.insert("version".to_string(), Value::from(1));
    }
    let resolved = match cmd.map(str::trim) {
        None | Some("") | Some("-") => {
            map.remove("claude_cmd");
            "claude".to_string()
        }
        Some(c) => {
            if !is_valid_claude_cmd(c) {
                return Err(
                    "invalid claude_cmd: must be <= 200 chars without control or shell metacharacters"
                        .to_string(),
                );
            }
            map.insert("claude_cmd".to_string(), Value::String(c.to_string()));
            c.to_string()
        }
    };
    let encoded = serde_json::to_vec_pretty(&Value::Object(map))
        .map_err(|e| format!("serialize error: {e}"))?;
    atomic_write_bytes(&mux_dir.join("settings.json"), &encoded, false)
        .map_err(|e| format!("write error: {e}"))?;
    Ok(resolved)
}

pub fn write_runtime(mux_dir: &Path, info: &RuntimeInfo) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(info)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    atomic_write_bytes(&mux_dir.join("runtime.json"), &bytes, true)
}

pub fn clear_runtime(mux_dir: &Path) {
    let _ = fs::remove_file(mux_dir.join("runtime.json"));
}

pub fn probe_live_runtime(mux_dir: &Path) -> Option<RuntimeInfo> {
    let path = mux_dir.join("runtime.json");
    let raw = fs::read_to_string(&path).ok()?;
    let info: RuntimeInfo = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    if info.port == 0 || info.token.is_empty() {
        clear_runtime(mux_dir);
        return None;
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], info.port));
    let timeout = Duration::from_millis(400);
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, timeout) else {
        clear_runtime(mux_dir);
        return None;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let req = format!(
        "GET /healthz HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Mux-Token: {}\r\nConnection: close\r\n\r\n",
        info.port, info.token
    );
    if stream.write_all(req.as_bytes()).is_err() {
        clear_runtime(mux_dir);
        return None;
    }
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    if (resp.starts_with("HTTP/1.1 200") || resp.starts_with("HTTP/1.0 200"))
        && resp.contains("diode-mux:ok")
    {
        Some(info)
    } else {
        clear_runtime(mux_dir);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn test_claude_cmd_priority_validation_and_sibling_key_preservation() {
        let tmp = tempfile::tempdir().unwrap();
        let mux_d = tmp.path().join("mux");
        let t1_d = tmp.path().join("t1");
        fs::create_dir_all(&mux_d).unwrap();
        fs::create_dir_all(&t1_d).unwrap();
        // Include UTF-8 BOM as written by PowerShell 5.1
        fs::write(
            t1_d.join("settings.json"),
            "\u{feff}{\"company\":\"acme\",\"claude_cmd\":\"fake-claude-t1\"}",
        )
        .unwrap();
        assert_eq!(resolve_claude_cmd(&mux_d, &t1_d), "fake-claude-t1");

        assert!(save_claude_cmd(&mux_d, Some("claude & calc")).is_err());
        assert!(save_claude_cmd(&mux_d, Some("claude\nwhoami")).is_err());
        assert!(save_claude_cmd(&mux_d, Some(&"a".repeat(201))).is_err());

        fs::write(mux_d.join("settings.json"), r#"{"theme":"dark"}"#).unwrap();
        save_claude_cmd(&mux_d, Some("fake-claude-mux")).unwrap();
        assert_eq!(resolve_claude_cmd(&mux_d, &t1_d), "fake-claude-mux");
        let raw: Value =
            serde_json::from_slice(&fs::read(mux_d.join("settings.json")).unwrap()).unwrap();
        assert_eq!(raw["theme"], "dark");

        save_claude_cmd(&mux_d, Some("-")).unwrap();
        assert_eq!(resolve_claude_cmd(&mux_d, &t1_d), "fake-claude-t1");
    }

    #[test]
    fn test_runtime_lock_recovers_from_stale_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let stale = RuntimeInfo {
            pid: 999_999,
            port: 9,
            token: "tok".into(),
            auth_url: "http://127.0.0.1:9/?token=tok".into(),
        };
        write_runtime(tmp.path(), &stale).unwrap();
        assert!(probe_live_runtime(tmp.path()).is_none());
        assert!(!tmp.path().join("runtime.json").exists());

        // Also verify live healthz re-attach succeeds
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            if let Ok((mut sock, _)) = listener.accept() {
                let mut buf = [0u8; 512];
                let _ = sock.read(&mut buf);
                let _ = sock.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 12\r\n\r\ndiode-mux:ok",
                );
            }
        });
        let live = RuntimeInfo {
            pid: std::process::id(),
            port,
            token: "live-tok".into(),
            auth_url: format!("http://127.0.0.1:{}/?token=live-tok", port),
        };
        write_runtime(tmp.path(), &live).unwrap();
        let detected = probe_live_runtime(tmp.path()).expect("should detect live instance");
        assert_eq!(detected.port, port);
        let _ = handle.join();
    }

    #[cfg(unix)]
    #[test]
    fn test_mb_runtime_json_and_mux_dir_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let mux_d = tmp.path().join("diode-mux");
        let rt = RuntimeInfo {
            pid: 42,
            port: 8795,
            token: "tok".into(),
            auth_url: "http://127.0.0.1:8795/?token=tok".into(),
        };
        write_runtime(&mux_d, &rt).unwrap();
        let f_mode = fs::metadata(mux_d.join("runtime.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        let d_mode = fs::metadata(&mux_d).unwrap().permissions().mode() & 0o777;
        assert_eq!(f_mode, 0o600, "runtime.json must be 0600, got {f_mode:o}");
        assert_eq!(d_mode, 0o700, "diode-mux data dir must be 0700, got {d_mode:o}");
    }
}
