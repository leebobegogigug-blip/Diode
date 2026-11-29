use diode_mux::auth::AuthGuard;
use diode_mux::diode_bridge::{default_diode_py, DiodeBridge};
use diode_mux::installer::{
    default_install_paths, format_bundle_info, run_install, run_uninstall, run_update, InstallOpts,
    RealRunner, UninstallOpts, UpdateOpts,
};
use diode_mux::pty_hub::PtyHub;
use diode_mux::runtime::{
    clear_runtime, data_dir, probe_live_runtime, resolve_claude_cmd, save_claude_cmd, t1_data_dir,
    write_runtime, RuntimeInfo, MUX_PORT_RANGE,
};
use diode_mux::ws::{bootstrap_default_panes, build_router, AppState};
use std::io::{BufRead, IsTerminal, Read, Write};
use std::net::{SocketAddr, TcpListener as StdTcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Notify;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn default_room_dir() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(r"D:\claude\room")
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let std_room = PathBuf::from(&home).join("claude").join("room");
        if std_room.is_dir() {
            std_room
        } else {
            PathBuf::from(home).join(".local").join("share").join("diode-room")
        }
    }
}

fn pick_mux_port(preferred: u16) -> u16 {
    if preferred > 0 {
        return preferred;
    }
    for p in MUX_PORT_RANGE {
        if StdTcpListener::bind(("127.0.0.1", p)).is_ok() {
            return p;
        }
    }
    0
}

fn open_app_window(url: &str) {
    let app_arg = format!("--app={url}");
    #[cfg(windows)]
    {
        let candidates = [
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        ];
        for bin in candidates {
            if Path::new(bin).is_file() && Command::new(bin).arg(&app_arg).spawn().is_ok() {
                return;
            }
        }
        if Command::new("cmd")
            .args(["/c", "start", "msedge", &app_arg])
            .spawn()
            .is_ok()
        {
            return;
        }
        let _ = Command::new("cmd").args(["/c", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let candidates = [
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        ];
        for bin in candidates {
            if Path::new(bin).is_file() && Command::new(bin).arg(&app_arg).spawn().is_ok() {
                return;
            }
        }
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for bin in ["microsoft-edge", "google-chrome", "chromium", "chromium-browser"] {
            if Command::new(bin).arg(&app_arg).spawn().is_ok() {
                return;
            }
        }
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn stop_running_instance(mux_dir: &Path, quiet_when_absent: bool) -> bool {
    let Some(info) = probe_live_runtime(mux_dir) else {
        if !quiet_when_absent {
            println!("[diode-mux] no running instance found.");
        }
        clear_runtime(mux_dir);
        return false;
    };
    let addr = SocketAddr::from(([127, 0, 0, 1], info.port));
    if let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(800)) {
        let _ = s.set_write_timeout(Some(Duration::from_millis(800)));
        let _ = s.set_read_timeout(Some(Duration::from_millis(800)));
        let req = format!(
            "POST /api/shutdown HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nX-Mux-Token: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            info.port, info.token
        );
        let _ = s.write_all(req.as_bytes());
        let mut buf = [0u8; 256];
        let _ = s.read(&mut buf);
    }
    clear_runtime(mux_dir);
    println!("[diode-mux] stopped instance on 127.0.0.1:{}.", info.port);
    true
}

fn print_help() {
    println!(
        "diode-mux {VERSION} — Single-Binary Browser tmux Multiplexer & Diode Airlock\n\n\
         USAGE:\n  \
           diode-mux [OPTIONS]\n  \
           diode-mux --install [INSTALL_OPTS]\n  \
           diode-mux --update [--yes] [--no-self-copy] [--skip-claude]\n  \
           diode-mux --uninstall [--yes]\n  \
           diode-mux --bundle-info\n  \
           diode-mux claude-cmd [<command> | -]\n  \
           diode-mux --stop\n\n\
         OPTIONS:\n  \
           --port <N>          Bind 127.0.0.1:<N> (default: auto 8795..8814)\n  \
           --room <DIR>        Claude clean-room directory (default: D:\\claude\\room)\n  \
           --work-dir <DIR>    Inside worker project directory (default: current directory)\n  \
           --no-browser        Do not launch Edge/Chrome --app window automatically\n  \
           --skip-install      Skip interactive first-run install prompt when Diode is absent\n  \
           --install           One-shot install embedded Diode + diode-mux\n  \
           --update            Update installed Diode + diode-mux\n  \
           --uninstall         Remove Diode plugin registration & unchanged bundled files\n  \
           --bundle-info       Print embedded Diode version, commit, and archive SHA-256\n  \
           -y, --yes           Non-interactive confirmation for --install/--update/--uninstall\n  \
           --from-git          Clone Diode via git instead of embedded archive on --install\n  \
           --no-self-copy      Do not copy diode-mux binary to target install directory\n  \
           --no-shortcut       Do not create Windows Start Menu shortcut\n  \
           --skip-claude       Skip Claude CLI plugin marketplace/install commands\n  \
           --skip-setup        Skip running diode.py check & diode.py setup\n  \
           --claude-cmd <CMD>  Custom corporate Claude CLI command name/path\n  \
           --stop              Gracefully stop running diode-mux server & child PTYs\n  \
           --version           Print version\n  \
           --help              Print help"
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LifecycleCmd {
    None,
    Install,
    Update,
    Uninstall,
    BundleInfo,
}

#[tokio::main]
async fn main() {
    let mux_dir = data_dir();
    let t1_dir = t1_data_dir();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut port_arg: u16 = 0;
    let mut room_arg: Option<PathBuf> = None;
    let mut work_arg: Option<PathBuf> = None;
    let mut no_browser = false;
    let mut skip_install = false;
    let mut lifecycle = LifecycleCmd::None;
    let mut yes = false;
    let mut from_git = false;
    let mut no_self_copy = false;
    let mut no_shortcut = false;
    let mut skip_claude = false;
    let mut skip_setup = false;
    let mut claude_cmd_override: Option<String> = None;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" | "help" => {
                print_help();
                return;
            }
            "-v" | "--version" | "version" => {
                println!("diode-mux {VERSION}");
                return;
            }
            "--stop" | "stop" => {
                let _ = stop_running_instance(&mux_dir, false);
                return;
            }
            "--install" => lifecycle = LifecycleCmd::Install,
            "--update" => lifecycle = LifecycleCmd::Update,
            "--uninstall" => lifecycle = LifecycleCmd::Uninstall,
            "--bundle-info" => lifecycle = LifecycleCmd::BundleInfo,
            "-y" | "--yes" => yes = true,
            "--from-git" => from_git = true,
            "--no-self-copy" => no_self_copy = true,
            "--no-shortcut" => no_shortcut = true,
            "--skip-claude" => skip_claude = true,
            "--skip-setup" => skip_setup = true,
            "--skip-install" => skip_install = true,
            "--claude-cmd" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("error: --claude-cmd requires a command value");
                    std::process::exit(2);
                };
                claude_cmd_override = Some(v.clone());
            }
            "claude-cmd" => {
                if i + 1 >= args.len() {
                    println!("{}", resolve_claude_cmd(&mux_dir, &t1_dir));
                    return;
                }
                match save_claude_cmd(&mux_dir, Some(&args[i + 1])) {
                    Ok(_) => {
                        println!("[diode-mux] claude_cmd updated.");
                        return;
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        std::process::exit(2);
                    }
                }
            }
            "--no-browser" => {
                no_browser = true;
            }
            "--port" => {
                i += 1;
                port_arg = args
                    .get(i)
                    .and_then(|s| s.parse::<u16>().ok())
                    .unwrap_or_else(|| {
                        eprintln!("error: --port requires a valid port number");
                        std::process::exit(2);
                    });
            }
            "--room" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("error: --room requires a directory path");
                    std::process::exit(2);
                };
                room_arg = Some(PathBuf::from(v));
            }
            "--work-dir" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    eprintln!("error: --work-dir requires a directory path");
                    std::process::exit(2);
                };
                work_arg = Some(PathBuf::from(v));
            }
            other => {
                eprintln!("error: unknown option '{other}' (try --help)");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let inst_paths = default_install_paths(&mux_dir, &t1_dir);
    let interactive_tty = std::io::stdin().is_terminal();

    match lifecycle {
        LifecycleCmd::BundleInfo => {
            println!("{}", format_bundle_info(&inst_paths));
            return;
        }
        LifecycleCmd::Install => {
            let stdin = std::io::stdin();
            let mut reader = stdin.lock();
            let mut stdout = std::io::stdout();
            let code = run_install(
                &inst_paths,
                &InstallOpts {
                    yes,
                    from_git,
                    no_self_copy,
                    no_shortcut,
                    skip_claude,
                    skip_setup,
                    claude_cmd_override,
                    interactive_tty,
                },
                &RealRunner,
                &mut reader,
                &mut stdout,
                &|| stop_running_instance(&mux_dir, true),
            );
            std::process::exit(code);
        }
        LifecycleCmd::Update => {
            let stdin = std::io::stdin();
            let mut reader = stdin.lock();
            let mut stdout = std::io::stdout();
            let code = run_update(
                &inst_paths,
                &UpdateOpts {
                    yes,
                    no_self_copy,
                    skip_claude,
                    claude_cmd_override,
                    interactive_tty,
                },
                &RealRunner,
                &mut reader,
                &mut stdout,
                &|| stop_running_instance(&mux_dir, true),
            );
            std::process::exit(code);
        }
        LifecycleCmd::Uninstall => {
            let stdin = std::io::stdin();
            let mut reader = stdin.lock();
            let mut stdout = std::io::stdout();
            let code = run_uninstall(
                &inst_paths,
                &UninstallOpts {
                    yes,
                    claude_cmd_override,
                    interactive_tty,
                },
                &RealRunner,
                &mut reader,
                &mut stdout,
                &|| stop_running_instance(&mux_dir, true),
            );
            std::process::exit(code);
        }
        LifecycleCmd::None => {}
    }

    // Single-instance tmux attach behavior when default port auto-selection is used
    if port_arg == 0 {
        if let Some(existing) = probe_live_runtime(&mux_dir) {
            println!(
                "[diode-mux] re-attaching to running session on http://127.0.0.1:{}",
                existing.port
            );
            if !no_browser {
                open_app_window(&existing.auth_url);
            }
            return;
        }
    }

    // First-run interactive prompt when Diode is not installed yet (never runs in non-TTY / --no-browser)
    if port_arg == 0 && !no_browser && !skip_install && interactive_tty && !default_diode_py().is_file() {
        print!("[diode-mux] Diode plugin is not installed yet. Run one-shot installation now? [Y/n]: ");
        let _ = std::io::stdout().flush();
        let mut ans = String::new();
        if std::io::stdin().lock().read_line(&mut ans).is_ok() {
            let t = ans.trim().to_ascii_lowercase();
            if t.is_empty() || t == "y" || t == "yes" {
                let stdin = std::io::stdin();
                let mut reader = stdin.lock();
                let mut stdout = std::io::stdout();
                let code = run_install(
                    &inst_paths,
                    &InstallOpts {
                        yes: false,
                        from_git,
                        no_self_copy,
                        no_shortcut,
                        skip_claude,
                        skip_setup,
                        claude_cmd_override,
                        interactive_tty: true,
                    },
                    &RealRunner,
                    &mut reader,
                    &mut stdout,
                    &|| stop_running_instance(&mux_dir, true),
                );
                if code != 0 {
                    std::process::exit(code);
                }
            }
        }
    }

    let chosen_port = pick_mux_port(port_arg);
    let listener = match TcpListener::bind(("127.0.0.1", chosen_port)).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("error: failed to bind 127.0.0.1:{chosen_port}: {e}");
            std::process::exit(1);
        }
    };
    let actual_port = listener.local_addr().unwrap().port();

    let room_dir = room_arg.unwrap_or_else(default_room_dir);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let work_dir = work_arg.unwrap_or_else(|| {
        if cwd == room_dir {
            std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .map(PathBuf::from)
                .unwrap_or(cwd)
        } else {
            cwd
        }
    });

    let auth = AuthGuard::new(actual_port);
    let auth_url = format!("http://127.0.0.1:{actual_port}/?token={}", auth.token());

    let bridge = DiodeBridge::with_t1_dir(room_dir.clone(), t1_dir.clone(), None, None, None);
    let shutdown = Arc::new(Notify::new());

    let state = Arc::new(AppState {
        auth: auth.clone(),
        pty_hub: PtyHub::new(),
        bridge: Arc::clone(&bridge),
        room_dir: room_dir.clone(),
        work_dir: work_dir.clone(),
        mux_data_dir: mux_dir.clone(),
        t1_data_dir: t1_dir,
        override_diode_py: None,
        shutdown: Arc::clone(&shutdown),
    });

    bootstrap_default_panes(&state, &room_dir, &work_dir).await;
    bridge.start(Duration::from_secs(5));

    let rt_info = RuntimeInfo {
        pid: std::process::id(),
        port: actual_port,
        token: auth.token().to_string(),
        auth_url: auth_url.clone(),
    };
    let _ = write_runtime(&mux_dir, &rt_info);

    // W-04: Never print auth token to stdout/logs
    println!("[diode-mux {VERSION}] listening on http://127.0.0.1:{actual_port}");

    if !no_browser {
        let launch_url = auth_url.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(220));
            open_app_window(&launch_url);
        });
    }

    let app = build_router(Arc::clone(&state));
    let shutdown_sig = Arc::clone(&shutdown);
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = shutdown_sig.notified() => {}
        }
    });

    let _ = server.await;
    state.pty_hub.shutdown_all();
    clear_runtime(&mux_dir);
}
