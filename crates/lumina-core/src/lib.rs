pub mod backup;
pub mod config;
pub mod error;
pub mod http;
pub mod updater_net;
pub mod undo;
pub mod updater;
pub mod vault;
pub mod win_utils;

pub use backup::{create_verified_backup, verify_backup_dir, BackupManifest, BackupSummary};
pub use config::{get_default_data_dir, is_portable_mode, AppConfig, ConfigManager};
pub use error::{LuminaError, Result};
pub use http::https_get_bytes;
pub use updater_net::{check_github_release, open_external_url, parse_github_release_json, ReleaseCheck};
pub use undo::{UndoEntry, UndoManager};
pub use updater::{is_newer_version, parse_semver, select_installer_asset, ReleaseAsset};
pub use vault::{LockedVaultEngine, VAULT_MAGIC};
pub use win_utils::{format_bytes, reveal_in_explorer, set_as_desktop_wallpaper};

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
    use tempfile::tempdir;

    #[test]
    fn config_roundtrip_preserves_python_fields() {
        let dir = tempdir().unwrap();
        let mut mgr = ConfigManager::new(Some(dir.path().to_path_buf())).unwrap();
        mgr.config.theme = "dark".into();
        mgr.config.grid_thumb_size = 240;
        mgr.config.slideshow_interval_sec = 8;
        mgr.save().unwrap();

        let reloaded = ConfigManager::new(Some(dir.path().to_path_buf())).unwrap();
        assert_eq!(reloaded.config.theme, "dark");
        assert_eq!(reloaded.config.grid_thumb_size, 240);
        assert_eq!(reloaded.config.slideshow_interval_sec, 8);
        assert_eq!(reloaded.config.update_repo, "MohamedTurkiDev/Lumina-Photo-Studio-Rust");
    }

    #[test]
    fn undo_manager_and_format_bytes_match_python() {
        let flag = Arc::new(AtomicBool::new(true));
        let flag_c = flag.clone();
        let mut um = UndoManager::default();
        um.push(UndoEntry::new("Trash photo", move || {
            flag_c.store(false, Ordering::SeqCst);
        }));
        assert!(um.can_undo());
        assert_eq!(um.undo().as_deref(), Some("Trash photo"));
        assert!(!flag.load(Ordering::SeqCst));
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn updater_semver_and_asset_selection() {
        assert!(is_newer_version("1.5.0", "v1.5.1"));
        assert!(!is_newer_version("1.5.1", "1.5.1"));
        let assets = vec![
            ReleaseAsset { name: "SHA256SUMS.txt".into(), download_url: "u1".into() },
            ReleaseAsset { name: "Lumina_Photo_Studio_Setup_1.5.1.exe".into(), download_url: "u2".into() },
        ];
        assert_eq!(select_installer_asset(&assets).unwrap().download_url, "u2");
    }

    #[test]
    fn lmv1_vault_encrypt_decrypt_lock_and_password_change() {
        let dir = tempdir().unwrap();
        let mut vault = LockedVaultEngine::new(dir.path()).unwrap();
        assert!(!vault.is_initialized());
        vault.setup_password("secret123").unwrap();
        assert!(vault.is_initialized() && vault.is_unlocked());

        let blob = vault.encrypt_blob(b"private photo bytes", b"file:uid1").unwrap();
        assert_eq!(&blob[..4], VAULT_MAGIC);
        assert_eq!(vault.decrypt_blob(&blob, b"file:uid1").unwrap(), b"private photo bytes");
        assert!(vault.decrypt_blob(&blob, b"file:wrong_aad").is_err());

        vault.lock();
        assert!(!vault.is_unlocked());
        assert!(!vault.unlock("wrong").unwrap());
        assert!(vault.unlock("secret123").unwrap());
        vault.change_password("secret123", "newpass456").unwrap();
        vault.lock();
        assert!(vault.unlock("newpass456").unwrap());
        assert_eq!(vault.decrypt_blob(&blob, b"file:uid1").unwrap(), b"private photo bytes");
    }

    #[test]
    fn backup_creates_and_verifies_sha256_manifest() {
        let dir = tempdir().unwrap();
        let mgr = ConfigManager::new(Some(dir.path().join("data"))).unwrap();
        mgr.save().unwrap();
        let out = tempdir().unwrap();
        let summary = create_verified_backup(&mgr, out.path(), false).unwrap();
        assert!(summary.file_count >= 1);
        assert_eq!(verify_backup_dir(&summary.backup_dir).unwrap(), summary.file_count);
    }
}