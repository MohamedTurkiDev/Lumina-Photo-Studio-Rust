use crate::config::ConfigManager;
use crate::error::{LuminaError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub app_version: String,
    pub created_unix: u64,
    pub includes_vault: bool,
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct BackupSummary {
    pub backup_dir: PathBuf,
    pub file_count: usize,
    pub total_bytes: u64,
}

fn sha256_file(path: &Path) -> Result<String> {
    let f = File::open(path)?;
    let mut r = BufReader::with_capacity(64 * 1024, f);
    let mut h = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    let mut hex = String::with_capacity(64);
    for b in h.finalize() {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    Ok(hex)
}

fn copy_dir_hashed(
    src_root: &Path,
    dst_root: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, String>,
    total_bytes: &mut u64,
) -> Result<()> {
    if !src_root.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(src_root)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        let dst = dst_root.join(&name);
        if path.is_dir() {
            fs::create_dir_all(&dst)?;
            copy_dir_hashed(&path, &dst, &rel, files, total_bytes)?;
        } else if path.is_file() {
            fs::copy(&path, &dst)?;
            *total_bytes += fs::metadata(&dst)?.len();
            files.insert(rel, sha256_file(&dst)?);
        }
    }
    Ok(())
}

pub fn create_verified_backup(cfg: &ConfigManager, dest_parent: &Path, include_vault: bool) -> Result<BackupSummary> {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let backup_dir = dest_parent.join(format!("lumina_backup_{ts}"));
    fs::create_dir_all(&backup_dir)?;

    let mut files = BTreeMap::new();
    let mut total_bytes = 0u64;

    for (src, rel) in [(&cfg.db_path, "lumina.db"), (&cfg.config_path, "config.json")] {
        if src.is_file() {
            let dst = backup_dir.join(rel);
            fs::copy(src, &dst)?;
            total_bytes += fs::metadata(&dst)?.len();
            files.insert(rel.to_string(), sha256_file(&dst)?);
        }
    }

    if include_vault && cfg.vault_dir.is_dir() {
        let vault_dst = backup_dir.join("vault");
        fs::create_dir_all(&vault_dst)?;
        copy_dir_hashed(&cfg.vault_dir, &vault_dst, "vault", &mut files, &mut total_bytes)?;
    }

    let manifest = BackupManifest {
        app_version: env!("CARGO_PKG_VERSION").into(),
        created_unix: ts,
        includes_vault: include_vault,
        files,
    };
    let manifest_path = backup_dir.join("manifest.json");
    fs::write(&manifest_path, serde_json::to_string_pretty(&manifest)?)?;

    verify_backup_dir(&backup_dir)?;
    Ok(BackupSummary {
        backup_dir,
        file_count: manifest.files.len(),
        total_bytes,
    })
}

pub fn verify_backup_dir(backup_dir: &Path) -> Result<usize> {
    let manifest_path = backup_dir.join("manifest.json");
    let raw = fs::read_to_string(&manifest_path)?;
    let manifest: BackupManifest = serde_json::from_str(&raw)?;
    for (rel, expected_sha) in &manifest.files {
        let fp = backup_dir.join(rel);
        if !fp.is_file() {
            return Err(LuminaError::InvalidInput(format!("Missing backup file: {rel}")));
        }
        let actual = sha256_file(&fp)?;
        if !actual.eq_ignore_ascii_case(expected_sha) {
            return Err(LuminaError::InvalidInput(format!("Checksum mismatch for {rel}")));
        }
    }
    Ok(manifest.files.len())
}