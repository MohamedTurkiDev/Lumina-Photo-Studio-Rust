pub mod config;
pub mod error;
pub mod undo;
pub mod updater;
pub mod win_utils;

pub use config::{get_default_data_dir, AppConfig, ConfigManager};
pub use error::{LuminaError, Result};
pub use undo::{UndoEntry, UndoManager};
pub use updater::{is_newer_version, parse_semver, select_installer_asset, ReleaseAsset};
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
        assert_eq!(reloaded.config.update_repo, "MohamedTurkiDev/Lumina-Photo-Studio");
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
}