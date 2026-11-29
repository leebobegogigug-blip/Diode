use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn test_cli_bundle_info_and_non_tty_startup_never_blocks_on_first_run_prompt() {
    let exe = env!("CARGO_BIN_EXE_diode-mux");
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let local_app = tmp.path().join("appdata");
    let room = tmp.path().join("room");
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&local_app).unwrap();
    std::fs::create_dir_all(&work).unwrap();

    // 1. --bundle-info prints embedded Diode version, commit, file count, and archive SHA-256
    let info_out = Command::new(exe)
        .arg("--bundle-info")
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("LOCALAPPDATA", &local_app)
        .output()
        .expect("failed running --bundle-info");
    assert!(
        info_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&info_out.stderr)
    );
    let info_txt = String::from_utf8_lossy(&info_out.stdout);
    assert!(info_txt.contains("embedded Diode"), "got: {info_txt}");
    assert!(info_txt.contains("archive sha256:"), "got: {info_txt}");

    // 2. Non-TTY startup (stdin = null, --no-browser) when Diode is NOT installed must NEVER block on [Y/n] prompt!
    let mut child = Command::new(exe)
        .args([
            "--no-browser",
            "--room",
            &room.to_string_lossy(),
            "--work-dir",
            &work.to_string_lossy(),
        ])
        .current_dir(&work)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("LOCALAPPDATA", &local_app)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed spawning diode-mux");

    let rt_path = local_app.join("diode-mux").join("runtime.json");
    let dl = Instant::now() + Duration::from_secs(5);
    while Instant::now() < dl && !Path::new(&rt_path).is_file() {
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(
        rt_path.is_file(),
        "diode-mux must write runtime.json quickly without blocking on non-TTY stdin"
    );

    let stop_out = Command::new(exe)
        .arg("--stop")
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("LOCALAPPDATA", &local_app)
        .output()
        .expect("failed running --stop");
    assert!(stop_out.status.success());

    let wait_dl = Instant::now() + Duration::from_secs(5);
    while Instant::now() < wait_dl {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}
