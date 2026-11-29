use flate2::write::GzEncoder;
use flate2::Compression;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROOT_FILES: &[&str] = &[
    ".gitattributes",
    ".gitignore",
    ".mcp.json",
    "AGENTS.md",
    "INSTALL.md",
    "LICENSE",
    "README.md",
    "RULES.md",
    "diode.py",
];

const ROOT_DIRS: &[&str] = &[
    ".claude-plugin",
    "commands",
    "diodelib",
    "docs",
    "hooks",
    "kit",
    "schema",
    "skills",
    "tests",
    "tools",
];

fn hex_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn should_skip_rel(rel: &str, name: &str) -> bool {
    if matches!(
        name,
        ".git" | "__pycache__" | "bin" | ".DS_Store" | "Thumbs.db" | "desktop.ini" | "out" | "img"
    ) {
        return true;
    }
    if name.ends_with(".pyc")
        || name.ends_with(".pyo")
        || name.ends_with(".tmp")
        || name.ends_with(".broken")
        || name.starts_with("binding.local")
    {
        return true;
    }
    rel.starts_with("mux/")
        || rel.starts_with("docs/img/")
        || rel.starts_with("kit/out/")
        || rel.starts_with("adapters.local/")
}

fn collect_dir_files(root: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) {
    let entries = fs::read_dir(cur).expect("failed to read parent Diode directory");
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|x| x.path())).collect();
    paths.sort();

    for path in paths {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let rel = path
            .strip_prefix(root)
            .expect("strip_prefix")
            .components()
            .map(|c| c.as_os_str().to_str().expect("utf-8 Diode path"))
            .collect::<Vec<_>>()
            .join("/");
        if should_skip_rel(&rel, name) {
            continue;
        }
        let meta = fs::symlink_metadata(&path).expect("failed to stat Diode file");
        if meta.file_type().is_symlink() {
            panic!("refusing symlink inside Diode tree: {}", path.display());
        }
        if meta.is_dir() {
            collect_dir_files(root, &path, out);
        } else if meta.is_file() {
            out.push((rel, path));
        }
    }
}

fn read_git_commit(diode_root: &Path) -> String {
    Command::new("git")
        .arg("-C")
        .arg(diode_root)
        .args(["rev-parse", "--short=7", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "local".to_string())
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let diode_root = manifest_dir
        .parent()
        .expect("mux/ Cargo project must sit inside Diode repository root")
        .to_path_buf();

    let plugin_json_path = diode_root.join(".claude-plugin").join("plugin.json");
    println!("cargo:rerun-if-changed={}", plugin_json_path.display());

    let plugin_raw =
        fs::read_to_string(&plugin_json_path).expect("missing ../.claude-plugin/plugin.json");
    let plugin_val: Value =
        serde_json::from_str(&plugin_raw).expect("invalid ../.claude-plugin/plugin.json");
    let diode_version = plugin_val
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("0.0.1")
        .to_string();
    let diode_repo = plugin_val
        .get("repository")
        .and_then(Value::as_str)
        .map(|r| {
            if r.ends_with(".git") {
                r.to_string()
            } else {
                format!("{r}.git")
            }
        })
        .unwrap_or_else(|| "https://github.com/leebobegogigug-blip/Diode.git".to_string());
    let diode_commit = read_git_commit(&diode_root);

    for req in [
        "diode.py",
        ".claude-plugin/plugin.json",
        ".claude-plugin/marketplace.json",
        "hooks/hooks.json",
    ] {
        let p = req
            .split('/')
            .fold(diode_root.clone(), |acc, part| acc.join(part));
        assert!(
            p.is_file(),
            "parent Diode root is missing required marker file: {req}"
        );
    }

    let mut files = Vec::new();
    for &rf in ROOT_FILES {
        let p = diode_root.join(rf);
        if p.is_file() {
            files.push((rf.to_string(), p));
        }
    }
    for &rd in ROOT_DIRS {
        let d = diode_root.join(rd);
        println!("cargo:rerun-if-changed={}", d.display());
        if d.is_dir() {
            collect_dir_files(&diode_root, &d, &mut files);
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files.dedup_by(|a, b| a.0 == b.0);

    let mut framed = Vec::new();
    let mut manifest_rows = Vec::with_capacity(files.len());

    for (rel, full_path) in &files {
        println!("cargo:rerun-if-changed={}", full_path.display());
        let data = fs::read(full_path).expect("failed to read Diode file");
        let sha = hex_sha256(&data);
        let rel_bytes = rel.as_bytes();
        let path_len = u32::try_from(rel_bytes.len()).expect("path too long");
        let data_len = data.len() as u64;
        framed.extend_from_slice(&path_len.to_le_bytes());
        framed.extend_from_slice(rel_bytes);
        framed.extend_from_slice(&data_len.to_le_bytes());
        framed.extend_from_slice(&data);
        manifest_rows.push((rel.clone(), sha));
    }

    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&framed)
        .expect("gzip write failed in build.rs");
    let compressed = encoder.finish().expect("gzip finish failed in build.rs");
    let archive_sha = hex_sha256(&compressed);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let gz_path = out_dir.join("diode_bundle.gz");
    fs::write(&gz_path, &compressed).expect("failed to write diode_bundle.gz");

    let mut meta_rs = String::new();
    meta_rs.push_str(&format!(
        "pub const DIODE_VERSION: &str = {:?};\n",
        diode_version
    ));
    meta_rs.push_str(&format!(
        "pub const DIODE_COMMIT: &str = {:?};\n",
        diode_commit
    ));
    meta_rs.push_str(&format!(
        "pub const DIODE_REPO_URL: &str = {:?};\n",
        diode_repo
    ));
    meta_rs.push_str(&format!(
        "pub const DIODE_ARCHIVE_SHA256: &str = {:?};\n",
        archive_sha
    ));
    meta_rs.push_str(&format!(
        "pub const DIODE_FILE_COUNT: usize = {};\n",
        manifest_rows.len()
    ));
    meta_rs.push_str("pub const DIODE_MANIFEST: &[(&str, &str)] = &[\n");
    for (rel, sha) in &manifest_rows {
        meta_rs.push_str(&format!("    ({:?}, {:?}),\n", rel, sha));
    }
    meta_rs.push_str("];\n");

    fs::write(out_dir.join("diode_bundle_meta.rs"), meta_rs)
        .expect("failed to write diode_bundle_meta.rs");
}
