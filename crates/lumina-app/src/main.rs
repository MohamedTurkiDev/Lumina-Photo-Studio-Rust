#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use lumina_ai::OfflineModelRegistry;
use lumina_core::ConfigManager;
use lumina_db::{Database, MediaRepository};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--self-check") {
        let mgr = ConfigManager::new(None).expect("ConfigManager init failed");
        let live_count = if mgr.db_path.exists() {
            let db = Database::new(&mgr.db_path).expect("Database handle failed");
            MediaRepository::new(db).count_active_media().unwrap_or(-1)
        } else {
            0
        };
        let models = OfflineModelRegistry::new(vec![mgr.models_dir.clone()]).list_available();
        let line = format!(
            "SELF_CHECK_OK version={} data_dir={} live_active_media={} offline_models={}",
            env!("CARGO_PKG_VERSION"),
            mgr.data_dir.display(),
            live_count,
            models.len()
        );
        let _ = std::fs::write(mgr.logs_dir.join("self_check.txt"), &line);
        println!("{line}");
        return;
    }

    let initial_file = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .filter(|p| p.is_file());

    if let Err(e) = lumina_ui::run_native_ui_with_file(initial_file) {
        eprintln!("Lumina UI failed: {e}");
        std::process::exit(1);
    }
}
