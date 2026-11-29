use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

mod generated {
    include!(concat!(env!("OUT_DIR"), "/diode_bundle_meta.rs"));
}

const ARCHIVE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/diode_bundle.gz"));

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleMeta {
    pub diode_version: &'static str,
    pub diode_commit: &'static str,
    pub repo_url: &'static str,
    pub archive_sha256: &'static str,
    pub file_count: usize,
}

#[derive(Debug, Clone)]
pub struct BundledFile {
    pub rel_path: String,
    pub sha256: String,
    pub bytes: Vec<u8>,
}

pub fn hex_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn bundle_meta() -> BundleMeta {
    BundleMeta {
        diode_version: generated::DIODE_VERSION,
        diode_commit: generated::DIODE_COMMIT,
        repo_url: generated::DIODE_REPO_URL,
        archive_sha256: generated::DIODE_ARCHIVE_SHA256,
        file_count: generated::DIODE_FILE_COUNT,
    }
}

pub fn manifest_entries() -> &'static [(&'static str, &'static str)] {
    generated::DIODE_MANIFEST
}

pub fn is_safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() || rel.len() > 260 {
        return false;
    }
    if rel.starts_with('/') || rel.starts_with('\\') || rel.contains('\\') || rel.contains(':') {
        return false;
    }
    if rel.bytes().any(|b| b == 0 || b < 0x20) {
        return false;
    }
    if rel == ".bundle-source.json" {
        return false;
    }
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.first().copied() == Some("bin") {
        return false;
    }
    for part in parts {
        if part.is_empty() || part == "." || part == ".." || part == ".git" {
            return false;
        }
    }
    true
}

pub fn unpack_bundled_files() -> Result<Vec<BundledFile>, String> {
    let actual_arch_sha = hex_sha256(ARCHIVE_GZ);
    if actual_arch_sha != generated::DIODE_ARCHIVE_SHA256 {
        return Err("embedded Diode archive SHA-256 mismatch".to_string());
    }

    let mut decoder = GzDecoder::new(ARCHIVE_GZ);
    let mut raw = Vec::new();
    decoder
        .read_to_end(&mut raw)
        .map_err(|e| format!("failed to decompress embedded Diode archive: {e}"))?;

    let expected_map: HashMap<&str, &str> = generated::DIODE_MANIFEST.iter().copied().collect();
    let mut out = Vec::with_capacity(generated::DIODE_FILE_COUNT);
    let mut pos = 0usize;

    while pos < raw.len() {
        if pos + 4 > raw.len() {
            return Err("corrupt bundle header (path_len)".to_string());
        }
        let path_len = u32::from_le_bytes(raw[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if pos + path_len + 8 > raw.len() {
            return Err("corrupt bundle frame (path/data_len)".to_string());
        }
        let rel = std::str::from_utf8(&raw[pos..pos + path_len])
            .map_err(|_| "invalid utf-8 path in bundle".to_string())?
            .to_string();
        pos += path_len;
        if !is_safe_rel_path(&rel) {
            return Err(format!("unsafe relative path in bundle: {rel}"));
        }

        let data_len = u64::from_le_bytes(raw[pos..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        if pos + data_len > raw.len() {
            return Err("corrupt bundle frame (payload truncated)".to_string());
        }
        let bytes = raw[pos..pos + data_len].to_vec();
        pos += data_len;

        let sha = hex_sha256(&bytes);
        let Some(&expected_sha) = expected_map.get(rel.as_str()) else {
            return Err(format!("unexpected file in bundle: {rel}"));
        };
        if sha != expected_sha {
            return Err(format!("SHA-256 mismatch for bundled file: {rel}"));
        }

        out.push(BundledFile {
            rel_path: rel,
            sha256: sha,
            bytes,
        });
    }

    if out.len() != generated::DIODE_FILE_COUNT {
        return Err(format!(
            "bundled file count mismatch: expected {}, got {}",
            generated::DIODE_FILE_COUNT,
            out.len()
        ));
    }
    Ok(out)
}

fn ensure_no_symlinks_in_tree(path: &Path) -> Result<(), String> {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return Ok(());
    };
    if meta.file_type().is_symlink() {
        return Err(format!(
            "refusing symlink in target tree: {}",
            path.display()
        ));
    }
    if meta.is_dir() {
        let rd = fs::read_dir(path).map_err(|e| format!("read_dir failed: {e}"))?;
        for entry in rd {
            let entry = entry.map_err(|e| format!("dir entry error: {e}"))?;
            ensure_no_symlinks_in_tree(&entry.path())?;
        }
    }
    Ok(())
}

fn rel_to_local_path(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |acc, p| acc.join(p))
}

pub fn extract_bundle_atomic(target_dir: &Path) -> Result<Vec<(String, String)>, String> {
    ensure_no_symlinks_in_tree(target_dir)?;
    let parent = target_dir
        .parent()
        .ok_or_else(|| "target directory has no parent".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|e| format!("failed to create parent directory {}: {e}", parent.display()))?;
    if let Ok(pm) = fs::symlink_metadata(parent) {
        if pm.file_type().is_symlink() {
            return Err("refusing symlink parent directory".to_string());
        }
    }

    let files = unpack_bundled_files()?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let stage_dir = parent.join(format!(".diode-mux-stage-{pid}-{stamp}"));
    let backup_dir = parent.join(format!(".diode-mux-backup-{pid}-{stamp}"));

    if stage_dir.exists() {
        let _ = fs::remove_dir_all(&stage_dir);
    }
    fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("failed to create staging directory: {e}"))?;

    let write_res: Result<Vec<(String, String)>, String> = (|| {
        let mut receipt_rows = Vec::with_capacity(files.len());
        for f in &files {
            if !is_safe_rel_path(&f.rel_path) {
                return Err(format!("unsafe path rejected: {}", f.rel_path));
            }
            let dst = rel_to_local_path(&stage_dir, &f.rel_path);
            if let Some(p) = dst.parent() {
                fs::create_dir_all(p)
                    .map_err(|e| format!("failed creating parent for {}: {e}", f.rel_path))?;
            }
            fs::write(&dst, &f.bytes)
                .map_err(|e| format!("failed writing {}: {e}", f.rel_path))?;
            let on_disk = fs::read(&dst)
                .map_err(|e| format!("failed reading back {}: {e}", f.rel_path))?;
            if hex_sha256(&on_disk) != f.sha256 {
                return Err(format!("post-write SHA-256 verification failed: {}", f.rel_path));
            }
            #[cfg(unix)]
            if f.rel_path == "diode.py" {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dst, fs::Permissions::from_mode(0o755));
            }
            receipt_rows.push((f.rel_path.clone(), f.sha256.clone()));
        }
        Ok(receipt_rows)
    })();

    let receipt_rows = match write_res {
        Ok(r) => r,
        Err(e) => {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(e);
        }
    };

    let had_existing = target_dir.exists();
    if had_existing {
        ensure_no_symlinks_in_tree(target_dir)?;
        if let Err(e) = fs::rename(target_dir, &backup_dir) {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!("failed moving previous Diode dir to backup: {e}"));
        }
    }

    if let Err(e) = fs::rename(&stage_dir, target_dir) {
        let _ = fs::remove_dir_all(&stage_dir);
        if had_existing && backup_dir.exists() {
            let _ = fs::rename(&backup_dir, target_dir);
        }
        return Err(format!("failed promoting staged Diode directory: {e}"));
    }

    if had_existing && backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }

    Ok(receipt_rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn test_safe_rel_path_rejects_traversal_drive_and_symlinks() {
        for bad in [
            "",
            "../evil.py",
            "a/../../b.py",
            "/etc/passwd",
            r"\windows\system32",
            r"C:\evil.py",
            "bin/runner",
            "bin",
            ".bundle-source.json",
            "diodelib/\0bad.py",
        ] {
            assert!(!is_safe_rel_path(bad), "expected {bad:?} to be rejected");
        }
        for good in [
            "diode.py",
            ".claude-plugin/plugin.json",
            "diodelib/room.py",
            "skills/diode/SKILL.md",
        ] {
            assert!(is_safe_rel_path(good), "expected {good:?} to be accepted");
        }

        #[cfg(unix)]
        {
            let tmp = tempfile::tempdir().unwrap();
            let real = tmp.path().join("real_dir");
            std::fs::create_dir_all(&real).unwrap();
            let link = tmp.path().join("sym_target");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            let res = extract_bundle_atomic(&link);
            assert!(res.is_err(), "extract_bundle_atomic must reject symlink target");
        }
    }

    #[test]
    fn test_bundle_unpacks_validates_hashes_and_runs_diode_status_json() {
        let meta = bundle_meta();
        assert_eq!(meta.diode_version, "0.0.1");
        assert!(
            meta.file_count >= 40,
            "expected >=40 files, got {}",
            meta.file_count
        );
        assert_eq!(meta.archive_sha256.len(), 64);

        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("diode");
        let extracted = extract_bundle_atomic(&target).expect("extract should succeed");
        assert_eq!(extracted.len(), meta.file_count);
        assert!(target.join("diode.py").is_file());
        assert!(target.join(".claude-plugin").join("plugin.json").is_file());
        assert!(!target.join(".bundle-source.json").exists());
        assert!(!target.join("bin").exists());

        #[cfg(windows)]
        let py = "python";
        #[cfg(not(windows))]
        let py = "python3";

        let room = tmp.path().join("room");
        let diode_home = tmp.path().join("diode_home");
        std::fs::create_dir_all(&diode_home).unwrap();
        let out = Command::new(py)
            .arg(target.join("diode.py"))
            .args(["--status", "--json", "--room"])
            .arg(&room)
            .env("DIODE_HOME", &diode_home)
            .output()
            .expect("python diode.py --status --json");
        assert!(out.status.success(), "diode.py failed: {:?}", out.status);
        let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(parsed["format"], 1);
    }
}
