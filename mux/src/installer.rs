use crate::diode_bundle::{bundle_meta, extract_bundle_atomic, hex_sha256};
use crate::runtime::{resolve_claude_cmd, save_claude_cmd};
use crate::ws::{resolve_executable_in_path, wrap_platform_command};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct InstallPaths {
    pub diode_dir: PathBuf,
    pub room_dir: PathBuf,
    pub mux_bin_path: PathBuf,
    pub current_exe: PathBuf,
    pub mux_data_dir: PathBuf,
    pub t1_data_dir: PathBuf,
    pub diode_data_dir: PathBuf,
    pub shortcut_path: Option<PathBuf>,
    pub require_drive_root: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct InstallOpts {
    pub yes: bool,
    pub from_git: bool,
    pub no_self_copy: bool,
    pub no_shortcut: bool,
    pub skip_claude: bool,
    pub skip_setup: bool,
    pub claude_cmd_override: Option<String>,
    pub interactive_tty: bool,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateOpts {
    pub yes: bool,
    pub no_self_copy: bool,
    pub skip_claude: bool,
    pub claude_cmd_override: Option<String>,
    pub interactive_tty: bool,
}

#[derive(Debug, Clone, Default)]
pub struct UninstallOpts {
    pub yes: bool,
    pub claude_cmd_override: Option<String>,
    pub interactive_tty: bool,
}

#[derive(Debug, Clone)]
pub struct CmdOutput {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner {
    fn run(
        &self,
        program: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<CmdOutput, String>;
}

pub struct RealRunner;

impl CommandRunner for RealRunner {
    fn run(
        &self,
        program: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<CmdOutput, String> {
        let mut cmd = Command::new(program);
        for a in args {
            cmd.arg(a);
        }
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd
            .output()
            .map_err(|e| format!("failed to launch '{program}': {e}"))?;
        Ok(CmdOutput {
            code: out.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&out.stdout).to_string(),
            stderr: String::from_utf8_lossy(&out.stderr).to_string(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleReceipt {
    pub format: u8,
    pub mode: String,
    pub diode_version: String,
    pub diode_commit: String,
    pub diode_dir: String,
    pub mux_bin_path: Option<String>,
    pub shortcut_path: Option<String>,
    pub files: BTreeMap<String, String>,
}

pub fn default_install_paths(mux_data_dir: &Path, t1_data_dir: &Path) -> InstallPaths {
    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("diode-mux"));
    #[cfg(windows)]
    {
        let local_app = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| {
            let up = std::env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\Default".into());
            format!(r"{up}\AppData\Local")
        });
        let shortcut = std::env::var("APPDATA").ok().map(|ap| {
            PathBuf::from(ap)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Diode Mux.lnk")
        });
        InstallPaths {
            diode_dir: PathBuf::from(r"D:\claude\diode"),
            room_dir: PathBuf::from(r"D:\claude\room"),
            mux_bin_path: PathBuf::from(r"D:\claude\mux\diode-mux.exe"),
            current_exe,
            mux_data_dir: mux_data_dir.to_path_buf(),
            t1_data_dir: t1_data_dir.to_path_buf(),
            diode_data_dir: PathBuf::from(local_app).join("diode"),
            shortcut_path: shortcut,
            require_drive_root: Some(PathBuf::from(r"D:\")),
        }
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".into());
        let hp = PathBuf::from(&home);
        InstallPaths {
            diode_dir: hp.join(".local").join("share").join("diode-plugin"),
            room_dir: hp.join("claude").join("room"),
            mux_bin_path: hp.join(".local").join("bin").join("diode-mux"),
            current_exe,
            mux_data_dir: mux_data_dir.to_path_buf(),
            t1_data_dir: t1_data_dir.to_path_buf(),
            diode_data_dir: hp.join(".local").join("share").join("diode"),
            shortcut_path: None,
            require_drive_root: None,
        }
    }
}

pub fn format_bundle_info(paths: &InstallPaths) -> String {
    let meta = bundle_meta();
    format!(
        "diode-mux {} (embedded Diode {} @ {})\n\
         files: {} · archive sha256: {}\n\
         target diode_dir: {}\n\
         target room_dir : {}\n\
         target mux_bin  : {}",
        env!("CARGO_PKG_VERSION"),
        meta.diode_version,
        meta.diode_commit,
        meta.file_count,
        meta.archive_sha256,
        paths.diode_dir.display(),
        paths.room_dir.display(),
        paths.mux_bin_path.display()
    )
}

fn receipt_file(paths: &InstallPaths) -> PathBuf {
    paths.mux_data_dir.join("bundle-receipt.json")
}

fn read_receipt(paths: &InstallPaths) -> Option<BundleReceipt> {
    let raw = fs::read_to_string(receipt_file(paths)).ok()?;
    serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()
}

fn write_receipt(paths: &InstallPaths, receipt: &BundleReceipt) -> Result<(), String> {
    fs::create_dir_all(&paths.mux_data_dir).map_err(|e| format!("mkdir mux_data_dir: {e}"))?;
    let bytes =
        serde_json::to_vec_pretty(receipt).map_err(|e| format!("serialize receipt: {e}"))?;
    let dst = receipt_file(paths);
    let tmp = dst.with_extension(format!("tmp.{}", std::process::id()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| format!("open tmp receipt: {e}"))?;
        f.write_all(&bytes)
            .map_err(|e| format!("write tmp receipt: {e}"))?;
        let _ = f.sync_all();
    }
    #[cfg(not(unix))]
    {
        fs::write(&tmp, &bytes).map_err(|e| format!("write tmp receipt: {e}"))?;
    }
    fs::rename(&tmp, &dst).map_err(|e| format!("rename receipt: {e}"))
}

fn detect_python(runner: &dyn CommandRunner) -> Result<String, String> {
    let candidates: &[&str] = if cfg!(windows) {
        &["python"]
    } else {
        &["python3", "python"]
    };
    for &bin in candidates {
        let ver_args = vec![
            "-c".to_string(),
            "import sys; assert sys.version_info >= (3, 8); print('%d.%d.%d' % sys.version_info[:3])"
                .to_string(),
        ];
        if let Ok(res) = runner.run(bin, &ver_args, &[]) {
            if res.code == 0 && res.code != 9009 {
                let tk_args = vec!["-c".to_string(), "import tkinter; print('tk-ok')".to_string()];
                match runner.run(bin, &tk_args, &[]) {
                    Ok(tk) if tk.code == 0 => return Ok(bin.to_string()),
                    _ => {
                        return Err(
                            "Python >= 3.8 found, but 'tkinter' is missing (required for Diode approval/policy windows)"
                                .to_string(),
                        );
                    }
                }
            }
        }
    }
    Err("Python 3.8+ ('python' command) with tkinter is required in PATH".to_string())
}

fn parse_semver_triplet(text: &str) -> Option<(u32, u32, u32)> {
    for token in text.split(|c: char| !(c.is_ascii_digit() || c == '.')) {
        let parts: Vec<&str> = token.split('.').filter(|s| !s.is_empty()).collect();
        if parts.len() >= 3 {
            if let (Ok(maj), Ok(min), Ok(pat)) = (
                parts[0].parse::<u32>(),
                parts[1].parse::<u32>(),
                parts[2].parse::<u32>(),
            ) {
                return Some((maj, min, pat));
            }
        }
    }
    None
}

fn prepare_claude_invocation(raw_cmd: &str, extra_args: Vec<String>) -> (String, Vec<String>) {
    if let Some(resolved) = resolve_executable_in_path(raw_cmd) {
        wrap_platform_command(&resolved, extra_args)
    } else {
        (raw_cmd.to_string(), extra_args)
    }
}

fn resolve_and_verify_claude(
    paths: &InstallPaths,
    override_cmd: Option<&str>,
    runner: &dyn CommandRunner,
) -> Result<String, String> {
    let primary = override_cmd
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| resolve_claude_cmd(&paths.mux_data_dir, &paths.t1_data_dir));

    let mut candidates = vec![primary.clone()];
    if primary != "claude" {
        candidates.push("claude".to_string());
    }

    let mut last_ver = None;
    for cand in candidates {
        let (prog, args) = prepare_claude_invocation(&cand, vec!["--version".to_string()]);
        if let Ok(out) = runner.run(&prog, &args, &[]) {
            if out.code == 0 {
                let combined = format!("{}\n{}", out.stdout, out.stderr);
                if let Some(ver) = parse_semver_triplet(&combined) {
                    if ver >= (2, 1, 295) {
                        return Ok(cand);
                    }
                    last_ver = Some(ver);
                }
            }
        }
    }

    if let Some((maj, min, pat)) = last_ver {
        Err(format!(
            "claude CLI version {maj}.{min}.{pat} is older than required 2.1.295 (onFailure: block support)"
        ))
    } else {
        Err("claude CLI (>= 2.1.295) was not found or did not respond to --version".to_string())
    }
}

fn check_parent_clean(paths: &InstallPaths) -> Result<(), String> {
    if let Some(ref drive) = paths.require_drive_root {
        if !drive.is_dir() {
            return Err(format!(
                "required drive root '{}' does not exist",
                drive.display()
            ));
        }
    }
    for base in [paths.diode_dir.parent(), paths.room_dir.parent()]
        .into_iter()
        .flatten()
    {
        if !base.exists() {
            continue;
        }
        for forbidden in [
            base.join(".git"),
            base.join("CLAUDE.md"),
            base.join("AGENTS.md"),
            base.join(".claude").join("CLAUDE.md"),
        ] {
            if forbidden.exists() {
                return Err(
                    "parent directory of Diode/room contains .git or CLAUDE.md/AGENTS.md (violates clean-room isolation)"
                        .to_string(),
                );
            }
        }
    }
    Ok(())
}

fn list_regular_files_rel(root: &Path, cur: &Path, out: &mut BTreeMap<String, PathBuf>) -> Result<(), String> {
    let rd = fs::read_dir(cur).map_err(|e| format!("read_dir failed: {e}"))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
        let p = entry.path();
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
        if name == "__pycache__" || name.ends_with(".pyc") || name == ".DS_Store" {
            continue;
        }
        let meta = fs::symlink_metadata(&p).map_err(|e| format!("stat failed: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err("refusing symlink inside target Diode directory".to_string());
        }
        if meta.is_dir() {
            list_regular_files_rel(root, &p, out)?;
        } else if meta.is_file() {
            let rel = p
                .strip_prefix(root)
                .map_err(|_| "strip_prefix failed".to_string())?
                .components()
                .map(|c| c.as_os_str().to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(rel, p);
        }
    }
    Ok(())
}

fn verify_existing_matches_receipt(diode_dir: &Path, receipt: Option<&BundleReceipt>) -> Result<(), String> {
    if !diode_dir.exists() {
        return Ok(());
    }
    let mut existing = BTreeMap::new();
    list_regular_files_rel(diode_dir, diode_dir, &mut existing)?;
    if existing.is_empty() {
        return Ok(());
    }
    let Some(rec) = receipt else {
        return Err(
            "target Diode directory already exists without a diode-mux receipt; refusing to overwrite unmanaged files"
                .to_string(),
        );
    };
    for (rel, full) in &existing {
        let Some(exp_sha) = rec.files.get(rel) else {
            return Err(format!(
                "refusing overwrite: unmanaged file '{rel}' exists in Diode directory"
            ));
        };
        let bytes = fs::read(full).map_err(|e| format!("read '{rel}': {e}"))?;
        if &hex_sha256(&bytes) != exp_sha {
            return Err(format!(
                "refusing overwrite: locally modified file '{rel}' detected in Diode directory"
            ));
        }
    }
    Ok(())
}

fn prompt_yes_no(
    prompt: &str,
    default_yes: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> bool {
    let _ = write!(out, "{prompt}");
    let _ = out.flush();
    let mut line = String::new();
    if input.read_line(&mut line).is_err() {
        return false;
    }
    let trimmed = line.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        default_yes
    } else {
        matches!(trimmed.as_str(), "y" | "yes")
    }
}

fn copy_self_binary(paths: &InstallPaths, stop_live: &dyn Fn() -> bool) -> Result<String, String> {
    if paths.current_exe == paths.mux_bin_path {
        return Ok(paths.mux_bin_path.to_string_lossy().to_string());
    }
    let _ = stop_live();
    if let Some(parent) = paths.mux_bin_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed creating mux bin dir: {e}"))?;
    }
    let tmp = paths
        .mux_bin_path
        .with_extension(format!("tmp.{}", std::process::id()));
    fs::copy(&paths.current_exe, &tmp)
        .map_err(|e| format!("failed copying diode-mux binary: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755));
    }
    fs::rename(&tmp, &paths.mux_bin_path)
        .map_err(|e| format!("failed promoting diode-mux binary: {e}"))?;
    Ok(paths.mux_bin_path.to_string_lossy().to_string())
}

fn create_windows_shortcut(
    lnk_path: &Path,
    target_exe: &Path,
    runner: &dyn CommandRunner,
) -> Option<String> {
    if !cfg!(windows) {
        return None;
    }
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let ps = "$ws = New-Object -ComObject WScript.Shell; \
              $s = $ws.CreateShortcut($env:DIODE_MUX_LNK_PATH); \
              $s.TargetPath = $env:DIODE_MUX_TARGET_EXE; \
              $s.Save()";
    let args = vec![
        "-NoLogo".into(),
        "-NoProfile".into(),
        "-Command".into(),
        ps.into(),
    ];
    let env = vec![
        (
            "DIODE_MUX_LNK_PATH".into(),
            lnk_path.to_string_lossy().to_string(),
        ),
        (
            "DIODE_MUX_TARGET_EXE".into(),
            target_exe.to_string_lossy().to_string(),
        ),
    ];
    match runner.run("powershell.exe", &args, &env) {
        Ok(o) if o.code == 0 => Some(lnk_path.to_string_lossy().to_string()),
        _ => None,
    }
}

pub fn run_install(
    paths: &InstallPaths,
    opts: &InstallOpts,
    runner: &dyn CommandRunner,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    stop_live: &dyn Fn() -> bool,
) -> i32 {
    if let Err(e) = check_parent_clean(paths) {
        let _ = writeln!(out, "[diode-mux] pre-flight failed: {e}\n결과: 점검 실패");
        return 1;
    }
    let py_bin = match detect_python(runner) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(out, "[diode-mux] pre-flight failed: {e}\n결과: 점검 실패");
            return 1;
        }
    };
    let claude_cmd = if opts.skip_claude {
        None
    } else {
        match resolve_and_verify_claude(paths, opts.claude_cmd_override.as_deref(), runner) {
            Ok(c) => Some(c),
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] pre-flight failed: {e}\n결과: 점검 실패");
                return 1;
            }
        }
    };

    if !opts.yes && opts.interactive_tty {
        let _ = writeln!(
            out,
            "[diode-mux] One-shot installation targets:\n  Diode plugin : {}\n  Clean room   : {}\n  Mux binary   : {}",
            paths.diode_dir.display(),
            paths.room_dir.display(),
            paths.mux_bin_path.display()
        );
        if !prompt_yes_no("Proceed with installation? [Y/n]: ", true, input, out) {
            let _ = writeln!(out, "[diode-mux] installation cancelled by user.\n결과: 확인 필요");
            return 3;
        }
    }

    if let Some(ref c_override) = opts.claude_cmd_override {
        if !c_override.trim().is_empty() {
            let _ = save_claude_cmd(&paths.mux_data_dir, Some(c_override));
        }
    }

    let meta = bundle_meta();
    let prev_receipt = read_receipt(paths);
    let mut receipt_mode = "embedded".to_string();
    let mut receipt_files = BTreeMap::new();

    if paths.diode_dir.join(".git").exists() {
        receipt_mode = "git".to_string();
        let st_args = vec![
            "-C".into(),
            paths.diode_dir.to_string_lossy().to_string(),
            "status".into(),
            "--porcelain".into(),
        ];
        match runner.run("git", &st_args, &[]) {
            Ok(st) if st.code == 0 && st.stdout.trim().is_empty() => {
                let pull_args = vec![
                    "-C".into(),
                    paths.diode_dir.to_string_lossy().to_string(),
                    "pull".into(),
                    "--ff-only".into(),
                ];
                match runner.run("git", &pull_args, &[]) {
                    Ok(pl) if pl.code == 0 => {}
                    _ => {
                        let _ = writeln!(
                            out,
                            "[diode-mux] git pull --ff-only failed on existing Diode checkout.\n결과: 점검 실패"
                        );
                        return 1;
                    }
                }
            }
            Ok(_) => {
                let _ = writeln!(
                    out,
                    "[diode-mux] existing git checkout has local modifications; keeping without overwrite."
                );
            }
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] git status failed: {e}\n결과: 점검 실패");
                return 1;
            }
        }
    } else if opts.from_git {
        receipt_mode = "git".to_string();
        if paths.diode_dir.exists() {
            let _ = writeln!(
                out,
                "[diode-mux] target Diode directory already exists; refusing --from-git overwrite.\n결과: 점검 실패"
            );
            return 1;
        }
        if let Some(parent) = paths.diode_dir.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let clone_args = vec![
            "clone".into(),
            meta.repo_url.to_string(),
            paths.diode_dir.to_string_lossy().to_string(),
        ];
        match runner.run("git", &clone_args, &[]) {
            Ok(cl) if cl.code == 0 => {}
            _ => {
                let _ = writeln!(
                    out,
                    "[diode-mux] git clone failed (--from-git does not silently fall back to embedded).\n결과: 점검 실패"
                );
                return 1;
            }
        }
    } else {
        if let Err(e) = verify_existing_matches_receipt(&paths.diode_dir, prev_receipt.as_ref()) {
            let _ = writeln!(out, "[diode-mux] {e}\n결과: 점검 실패");
            return 1;
        }
        match extract_bundle_atomic(&paths.diode_dir) {
            Ok(rows) => {
                for (rel, sha) in rows {
                    receipt_files.insert(rel, sha);
                }
            }
            Err(e) => {
                let _ = writeln!(
                    out,
                    "[diode-mux] embedded bundle extraction failed: {e}\n결과: 점검 실패"
                );
                return 1;
            }
        }
    }

    let copied_bin = if opts.no_self_copy {
        None
    } else {
        match copy_self_binary(paths, stop_live) {
            Ok(p) => Some(p),
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] {e}\n결과: 점검 실패");
                return 1;
            }
        }
    };

    let created_lnk = if opts.no_shortcut {
        None
    } else if let Some(ref lnk) = paths.shortcut_path {
        let target = if opts.no_self_copy {
            &paths.current_exe
        } else {
            &paths.mux_bin_path
        };
        create_windows_shortcut(lnk, target, runner)
    } else {
        None
    };

    let receipt = BundleReceipt {
        format: 1,
        mode: receipt_mode,
        diode_version: meta.diode_version.to_string(),
        diode_commit: meta.diode_commit.to_string(),
        diode_dir: paths.diode_dir.to_string_lossy().to_string(),
        mux_bin_path: copied_bin,
        shortcut_path: created_lnk,
        files: receipt_files,
    };
    if let Err(e) = write_receipt(paths, &receipt) {
        let _ = writeln!(out, "[diode-mux] failed saving receipt: {e}\n결과: 점검 실패");
        return 1;
    }

    if let Some(ref c_cmd) = claude_cmd {
        let (p1, a1) = prepare_claude_invocation(
            c_cmd,
            vec![
                "plugin".into(),
                "marketplace".into(),
                "add".into(),
                paths.diode_dir.to_string_lossy().to_string(),
            ],
        );
        if !matches!(runner.run(&p1, &a1, &[]), Ok(o) if o.code == 0) {
            let _ = writeln!(
                out,
                "[diode-mux] claude plugin marketplace add failed.\n결과: 점검 실패"
            );
            return 1;
        }
        let (p2, a2) = prepare_claude_invocation(
            c_cmd,
            vec!["plugin".into(), "install".into(), "diode@diode".into()],
        );
        if !matches!(runner.run(&p2, &a2, &[]), Ok(o) if o.code == 0) {
            let _ = writeln!(
                out,
                "[diode-mux] claude plugin install diode@diode failed.\n결과: 점검 실패"
            );
            return 1;
        }
    }

    if !opts.skip_setup {
        let diode_py = paths.diode_dir.join("diode.py").to_string_lossy().to_string();
        let chk = runner.run(&py_bin, &[diode_py.clone(), "check".into()], &[]);
        if !matches!(chk, Ok(o) if o.code == 0) {
            let _ = writeln!(out, "[diode-mux] diode.py check failed.\n결과: 점검 실패");
            return 1;
        }
        let st1 = match runner.run(&py_bin, &[diode_py.clone(), "setup".into()], &[]) {
            Ok(o) => o,
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] diode.py setup failed: {e}\n결과: 점검 실패");
                return 1;
            }
        };
        if st1.code == 3 {
            if opts.interactive_tty && !opts.yes {
                let _ = write!(
                    out,
                    "[diode-mux] 'Diode - 정책' 창에서 사전 · 원자료 폴더를 입력하고 [저장]한 뒤 Enter를 누르세요 (건너뛰기: s): "
                );
                let _ = out.flush();
                let mut line = String::new();
                let _ = input.read_line(&mut line);
                if line.trim().eq_ignore_ascii_case("s") {
                    let _ = writeln!(out, "결과: 확인 필요");
                    return 3;
                }
                match runner.run(&py_bin, &[diode_py, "setup".into()], &[]) {
                    Ok(st2) if st2.code == 0 => {}
                    Ok(st2) if st2.code == 3 => {
                        let _ = writeln!(out, "결과: 확인 필요");
                        return 3;
                    }
                    _ => {
                        let _ = writeln!(out, "[diode-mux] diode.py setup failed.\n결과: 점검 실패");
                        return 1;
                    }
                }
            } else {
                let _ = writeln!(
                    out,
                    "[diode-mux] policy setup requires human input in 'Diode - 정책' window.\n결과: 확인 필요"
                );
                return 3;
            }
        } else if st1.code != 0 {
            let _ = writeln!(out, "[diode-mux] diode.py setup failed.\n결과: 점검 실패");
            return 1;
        }
    }

    let _ = writeln!(out, "[diode-mux] installation complete.\n결과: OK");
    0
}

pub fn run_update(
    paths: &InstallPaths,
    opts: &UpdateOpts,
    runner: &dyn CommandRunner,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    stop_live: &dyn Fn() -> bool,
) -> i32 {
    let py_bin = match detect_python(runner) {
        Ok(p) => p,
        Err(e) => {
            let _ = writeln!(out, "[diode-mux] update pre-flight failed: {e}\n결과: 점검 실패");
            return 1;
        }
    };
    let claude_cmd = if opts.skip_claude {
        None
    } else {
        match resolve_and_verify_claude(paths, opts.claude_cmd_override.as_deref(), runner) {
            Ok(c) => Some(c),
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] update pre-flight failed: {e}\n결과: 점검 실패");
                return 1;
            }
        }
    };

    if !opts.yes
        && opts.interactive_tty
        && !prompt_yes_no("Proceed with diode-mux + Diode update? [Y/n]: ", true, input, out)
    {
        let _ = writeln!(out, "결과: 확인 필요");
        return 3;
    }

    let meta = bundle_meta();
    let prev = read_receipt(paths);
    let mut receipt_mode = "embedded".to_string();
    let mut receipt_files = BTreeMap::new();

    if paths.diode_dir.join(".git").exists() {
        receipt_mode = "git".to_string();
        let pull_args = vec![
            "-C".into(),
            paths.diode_dir.to_string_lossy().to_string(),
            "pull".into(),
            "--ff-only".into(),
        ];
        if !matches!(runner.run("git", &pull_args, &[]), Ok(o) if o.code == 0) {
            let _ = writeln!(out, "[diode-mux] git pull --ff-only failed.\n결과: 점검 실패");
            return 1;
        }
    } else {
        if let Err(e) = verify_existing_matches_receipt(&paths.diode_dir, prev.as_ref()) {
            let _ = writeln!(out, "[diode-mux] {e}\n결과: 점검 실패");
            return 1;
        }
        match extract_bundle_atomic(&paths.diode_dir) {
            Ok(rows) => {
                for (rel, sha) in rows {
                    receipt_files.insert(rel, sha);
                }
            }
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] bundle update failed: {e}\n결과: 점검 실패");
                return 1;
            }
        }
    }

    let copied_bin = if opts.no_self_copy {
        prev.as_ref().and_then(|r| r.mux_bin_path.clone())
    } else {
        match copy_self_binary(paths, stop_live) {
            Ok(p) => Some(p),
            Err(e) => {
                let _ = writeln!(out, "[diode-mux] {e}\n결과: 점검 실패");
                return 1;
            }
        }
    };

    let receipt = BundleReceipt {
        format: 1,
        mode: receipt_mode,
        diode_version: meta.diode_version.to_string(),
        diode_commit: meta.diode_commit.to_string(),
        diode_dir: paths.diode_dir.to_string_lossy().to_string(),
        mux_bin_path: copied_bin,
        shortcut_path: prev.and_then(|r| r.shortcut_path),
        files: receipt_files,
    };
    let _ = write_receipt(paths, &receipt);

    if let Some(ref c_cmd) = claude_cmd {
        let (p1, a1) = prepare_claude_invocation(
            c_cmd,
            vec![
                "plugin".into(),
                "marketplace".into(),
                "update".into(),
                "diode".into(),
            ],
        );
        let _ = runner.run(&p1, &a1, &[]);
        let (p2, a2) = prepare_claude_invocation(
            c_cmd,
            vec!["plugin".into(), "update".into(), "diode@diode".into()],
        );
        if !matches!(runner.run(&p2, &a2, &[]), Ok(o) if o.code == 0) {
            let _ = writeln!(out, "[diode-mux] claude plugin update failed.\n결과: 점검 실패");
            return 1;
        }
    }

    let diode_py = paths.diode_dir.join("diode.py").to_string_lossy().to_string();
    match runner.run(&py_bin, &[diode_py, "setup".into(), "--check".into()], &[]) {
        Ok(o) if o.code == 0 => {
            let _ = writeln!(out, "[diode-mux] update complete.\n결과: OK");
            0
        }
        Ok(o) if o.code == 3 => {
            let _ = writeln!(out, "결과: 확인 필요");
            3
        }
        _ => {
            let _ = writeln!(out, "결과: 점검 실패");
            1
        }
    }
}

fn prune_empty_dirs(dir: &Path) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            prune_empty_dirs(&p);
        }
    }
    if let Ok(mut check) = fs::read_dir(dir) {
        if check.next().is_none() {
            let _ = fs::remove_dir(dir);
        }
    }
}

pub fn run_uninstall(
    paths: &InstallPaths,
    opts: &UninstallOpts,
    runner: &dyn CommandRunner,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
    stop_live: &dyn Fn() -> bool,
) -> i32 {
    if !opts.yes && opts.interactive_tty {
        let _ = writeln!(
            out,
            "[diode-mux] Uninstall removes plugin registration, unchanged bundled files, and diode-mux binary.\n  Preserved (not deleted): {} and {}",
            paths.diode_data_dir.display(),
            paths.room_dir.display()
        );
        if !prompt_yes_no("Proceed with uninstall? [y/N]: ", false, input, out) {
            let _ = writeln!(out, "결과: 확인 필요");
            return 3;
        }
    }

    let _ = stop_live();

    let c_raw = opts
        .claude_cmd_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .unwrap_or_else(|| resolve_claude_cmd(&paths.mux_data_dir, &paths.t1_data_dir));
    let (p1, a1) = prepare_claude_invocation(
        &c_raw,
        vec!["plugin".into(), "uninstall".into(), "diode@diode".into()],
    );
    let _ = runner.run(&p1, &a1, &[]);
    let (p2, a2) = prepare_claude_invocation(
        &c_raw,
        vec![
            "plugin".into(),
            "marketplace".into(),
            "remove".into(),
            "diode".into(),
        ],
    );
    let _ = runner.run(&p2, &a2, &[]);

    if let Some(rec) = read_receipt(paths) {
        if rec.mode == "embedded" && paths.diode_dir.is_dir() {
            for (rel, exp_sha) in &rec.files {
                let fp = rel
                    .split('/')
                    .fold(paths.diode_dir.clone(), |acc, part| acc.join(part));
                if let Ok(bytes) = fs::read(&fp) {
                    if &hex_sha256(&bytes) == exp_sha {
                        let _ = fs::remove_file(&fp);
                    }
                }
            }
            prune_empty_dirs(&paths.diode_dir);
        }
        if let Some(lnk) = rec.shortcut_path {
            let _ = fs::remove_file(lnk);
        }
    }
    if let Some(ref lnk) = paths.shortcut_path {
        let _ = fs::remove_file(lnk);
    }
    if paths.mux_bin_path.is_file() {
        if paths.current_exe == paths.mux_bin_path {
            let _ = writeln!(
                out,
                "[diode-mux] note: running from installed binary; delete '{}' manually after exit.",
                paths.mux_bin_path.display()
            );
        } else {
            let _ = fs::remove_file(&paths.mux_bin_path);
            if let Some(p) = paths.mux_bin_path.parent() {
                prune_empty_dirs(p);
            }
        }
    }
    let _ = fs::remove_file(receipt_file(paths));

    let _ = writeln!(
        out,
        "[diode-mux] uninstall complete (audit data & room preserved).\n결과: OK"
    );
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::Cursor;

    struct FakeRunner {
        calls: RefCell<Vec<(String, Vec<String>)>>,
        claude_ver: String,
        git_clone_ok: bool,
        setup_codes: RefCell<Vec<i32>>,
    }

    impl FakeRunner {
        fn new() -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
                claude_ver: "2.1.318 (Claude Code)".to_string(),
                git_clone_ok: true,
                setup_codes: RefCell::new(vec![0]),
            }
        }
    }

    impl CommandRunner for FakeRunner {
        fn run(
            &self,
            program: &str,
            args: &[String],
            _env: &[(String, String)],
        ) -> Result<CmdOutput, String> {
            self.calls
                .borrow_mut()
                .push((program.to_string(), args.to_vec()));
            let joined = format!("{program} {}", args.join(" "));
            if joined.contains("sys.version_info") {
                return Ok(CmdOutput {
                    code: 0,
                    stdout: "3.11.8\n".into(),
                    stderr: String::new(),
                });
            }
            if joined.contains("import tkinter") {
                return Ok(CmdOutput {
                    code: 0,
                    stdout: "tk-ok\n".into(),
                    stderr: String::new(),
                });
            }
            if args.iter().any(|a| a == "--version") && !program.contains("python") && program != "git"
            {
                return Ok(CmdOutput {
                    code: 0,
                    stdout: format!("{}\n", self.claude_ver),
                    stderr: String::new(),
                });
            }
            if program == "git" && args.iter().any(|a| a == "clone") {
                if self.git_clone_ok {
                    if let Some(dst) = args.last() {
                        let p = Path::new(dst);
                        let _ = fs::create_dir_all(p.join(".git"));
                        let _ = fs::write(p.join("diode.py"), "# git diode\n");
                    }
                    return Ok(CmdOutput {
                        code: 0,
                        stdout: "cloned\n".into(),
                        stderr: String::new(),
                    });
                } else {
                    return Ok(CmdOutput {
                        code: 128,
                        stdout: String::new(),
                        stderr: "fatal: repository unreachable\n".into(),
                    });
                }
            }
            if program == "git" && args.iter().any(|a| a == "status") {
                return Ok(CmdOutput {
                    code: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                });
            }
            if program == "git" && args.iter().any(|a| a == "pull") {
                return Ok(CmdOutput {
                    code: 0,
                    stdout: "Already up to date.\n".into(),
                    stderr: String::new(),
                });
            }
            if args.iter().any(|a| a == "setup") && !args.iter().any(|a| a == "--check") {
                let mut q = self.setup_codes.borrow_mut();
                let c = if q.is_empty() { 0 } else { q.remove(0) };
                return Ok(CmdOutput {
                    code: c,
                    stdout: if c == 0 {
                        "결과: OK\n".into()
                    } else {
                        "결과: 확인 필요\n".into()
                    },
                    stderr: String::new(),
                });
            }
            Ok(CmdOutput {
                code: 0,
                stdout: "결과: OK\n".into(),
                stderr: String::new(),
            })
        }
    }

    fn make_temp_paths(tmp: &Path) -> InstallPaths {
        let fake_exe = tmp.join("downloads").join("diode-mux-dl");
        fs::create_dir_all(fake_exe.parent().unwrap()).unwrap();
        fs::write(&fake_exe, b"FAKE_MUX_BINARY_PAYLOAD").unwrap();

        let claude_parent = tmp.join("claude_root");
        let mux_data = tmp.join("appdata").join("diode-mux");
        let t1_data = tmp.join("appdata").join("terminal-1");
        let diode_data = tmp.join("appdata").join("diode");
        fs::create_dir_all(&mux_data).unwrap();
        fs::create_dir_all(&t1_data).unwrap();
        fs::create_dir_all(&diode_data).unwrap();

        InstallPaths {
            diode_dir: claude_parent.join("diode"),
            room_dir: claude_parent.join("room"),
            mux_bin_path: claude_parent.join("mux").join("diode-mux.exe"),
            current_exe: fake_exe,
            mux_data_dir: mux_data,
            t1_data_dir: t1_data,
            diode_data_dir: diode_data,
            shortcut_path: None,
            require_drive_root: Some(tmp.to_path_buf()),
        }
    }

    #[test]
    fn test_fresh_embedded_install_and_clean_uninstall_preserves_data_and_room() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = make_temp_paths(tmp.path());
        let runner = FakeRunner::new();
        let mut out = Vec::new();
        let mut inp = Cursor::new(b"" as &[u8]);

        let opts = InstallOpts {
            yes: true,
            no_shortcut: true,
            ..Default::default()
        };
        let code = run_install(&paths, &opts, &runner, &mut inp, &mut out, &|| false);
        assert_eq!(code, 0, "install output: {}", String::from_utf8_lossy(&out));
        assert!(paths.diode_dir.join("diode.py").is_file());
        assert!(paths.diode_dir.join("docs").join("CHECKLIST.md").is_file());
        assert!(!paths.diode_dir.join("bundle-receipt.json").exists());
        assert!(paths.mux_data_dir.join("bundle-receipt.json").is_file());
        assert!(paths.mux_bin_path.is_file());

        let calls = runner.calls.borrow();
        assert!(calls
            .iter()
            .any(|(_, a)| a.contains(&"marketplace".to_string()) && a.contains(&"add".to_string())));
        assert!(calls
            .iter()
            .any(|(_, a)| a.contains(&"install".to_string()) && a.contains(&"diode@diode".to_string())));
        assert!(calls.iter().any(|(_, a)| a.contains(&"check".to_string())));
        assert!(calls.iter().any(|(_, a)| a.contains(&"setup".to_string())));
        drop(calls);

        fs::create_dir_all(&paths.room_dir).unwrap();
        fs::write(paths.room_dir.join("J-0001.md"), "sealed").unwrap();
        fs::write(paths.diode_data_dir.join("audit.json"), "{}").unwrap();
        fs::write(paths.diode_dir.join("README.md"), "user edited readme").unwrap();

        let mut out_u = Vec::new();
        let mut inp_u = Cursor::new(b"" as &[u8]);
        let u_code = run_uninstall(
            &paths,
            &UninstallOpts {
                yes: true,
                ..Default::default()
            },
            &runner,
            &mut inp_u,
            &mut out_u,
            &|| false,
        );
        assert_eq!(u_code, 0);
        assert!(!paths.diode_dir.join("diode.py").exists());
        assert!(
            paths.diode_dir.join("README.md").is_file(),
            "modified file must not be deleted by uninstall"
        );
        assert!(paths.room_dir.join("J-0001.md").is_file());
        assert!(paths.diode_data_dir.join("audit.json").is_file());
    }

    #[test]
    fn test_install_refuses_tampered_files_and_old_claude_version() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = make_temp_paths(tmp.path());
        let mut runner = FakeRunner::new();
        runner.claude_ver = "2.1.294 (Claude Code)".to_string();

        let mut out = Vec::new();
        let mut inp = Cursor::new(b"" as &[u8]);
        let opts = InstallOpts {
            yes: true,
            claude_cmd_override: Some("corp-custom-claude-wrapper".into()),
            ..Default::default()
        };
        let code = run_install(&paths, &opts, &runner, &mut inp, &mut out, &|| false);
        assert_eq!(code, 1);
        assert!(!paths.diode_dir.exists());
        let out_str = String::from_utf8_lossy(&out);
        assert!(
            !out_str.contains("corp-custom-claude-wrapper"),
            "IH-3: custom claude command name must never be printed: {out_str}"
        );

        runner.claude_ver = "2.1.318 (Claude Code)".to_string();
        fs::create_dir_all(&paths.diode_dir).unwrap();
        fs::write(paths.diode_dir.join("untracked.txt"), "custom").unwrap();
        let mut out2 = Vec::new();
        let code2 = run_install(
            &paths,
            &InstallOpts {
                yes: true,
                ..Default::default()
            },
            &runner,
            &mut Cursor::new(b"" as &[u8]),
            &mut out2,
            &|| false,
        );
        assert_eq!(code2, 1);
    }

    #[test]
    fn test_existing_git_repo_preserved_and_from_git_fails_fast_without_silent_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = make_temp_paths(tmp.path());
        fs::create_dir_all(paths.diode_dir.join(".git")).unwrap();
        fs::write(paths.diode_dir.join("diode.py"), "# git checkout\n").unwrap();

        let runner = FakeRunner::new();
        let mut out = Vec::new();
        let code = run_install(
            &paths,
            &InstallOpts {
                yes: true,
                no_shortcut: true,
                ..Default::default()
            },
            &runner,
            &mut Cursor::new(b"" as &[u8]),
            &mut out,
            &|| false,
        );
        assert_eq!(code, 0);
        assert_eq!(
            fs::read_to_string(paths.diode_dir.join("diode.py")).unwrap(),
            "# git checkout\n"
        );
        assert!(runner
            .calls
            .borrow()
            .iter()
            .any(|(p, a)| p == "git" && a.contains(&"pull".to_string())));

        let tmp2 = tempfile::tempdir().unwrap();
        let paths2 = make_temp_paths(tmp2.path());
        let mut bad_git = FakeRunner::new();
        bad_git.git_clone_ok = false;
        let mut out2 = Vec::new();
        let code2 = run_install(
            &paths2,
            &InstallOpts {
                yes: true,
                from_git: true,
                ..Default::default()
            },
            &bad_git,
            &mut Cursor::new(b"" as &[u8]),
            &mut out2,
            &|| false,
        );
        assert_eq!(code2, 1);
        assert!(!paths2.diode_dir.join("diode.py").exists());
    }

    #[test]
    fn test_interactive_setup_code_3_waits_and_reruns_to_create_room() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = make_temp_paths(tmp.path());
        let runner = FakeRunner::new();
        *runner.setup_codes.borrow_mut() = vec![3, 0];

        let mut out = Vec::new();
        let mut inp = Cursor::new(b"y\n\n" as &[u8]);
        let code = run_install(
            &paths,
            &InstallOpts {
                yes: false,
                interactive_tty: true,
                no_shortcut: true,
                ..Default::default()
            },
            &runner,
            &mut inp,
            &mut out,
            &|| false,
        );
        assert_eq!(code, 0);
        let setup_count = runner
            .calls
            .borrow()
            .iter()
            .filter(|(_, a)| a.contains(&"setup".to_string()))
            .count();
        assert_eq!(setup_count, 2);

        let tmp2 = tempfile::tempdir().unwrap();
        let paths2 = make_temp_paths(tmp2.path());
        let runner2 = FakeRunner::new();
        *runner2.setup_codes.borrow_mut() = vec![3];
        let mut out2 = Vec::new();
        let code2 = run_install(
            &paths2,
            &InstallOpts {
                yes: true,
                no_shortcut: true,
                ..Default::default()
            },
            &runner2,
            &mut Cursor::new(b"" as &[u8]),
            &mut out2,
            &|| false,
        );
        assert_eq!(code2, 3);
    }

    #[test]
    fn test_update_stops_live_instance_and_upgrades_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = make_temp_paths(tmp.path());
        let runner = FakeRunner::new();
        let mut out = Vec::new();
        assert_eq!(
            run_install(
                &paths,
                &InstallOpts {
                    yes: true,
                    no_shortcut: true,
                    ..Default::default()
                },
                &runner,
                &mut Cursor::new(b"" as &[u8]),
                &mut out,
                &|| false,
            ),
            0
        );

        let stopped = std::cell::Cell::new(false);
        let mut out_up = Vec::new();
        let ucode = run_update(
            &paths,
            &UpdateOpts {
                yes: true,
                ..Default::default()
            },
            &runner,
            &mut Cursor::new(b"" as &[u8]),
            &mut out_up,
            &|| {
                stopped.set(true);
                true
            },
        );
        assert_eq!(ucode, 0);
        assert!(stopped.get(), "update must stop live diode-mux before overwriting binary");
        let calls = runner.calls.borrow();
        assert!(calls
            .iter()
            .any(|(_, a)| a.contains(&"update".to_string()) && a.contains(&"diode@diode".to_string())));
    }
}
