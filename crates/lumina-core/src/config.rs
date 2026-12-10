use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Returns true when portable.txt sits next to the executable (external/USB drive mode).
pub fn is_portable_mode() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("portable.txt").is_file();
        }
    }
    false
}

/// Returns <exe_dir>\data in Portable Mode, or %LOCALAPPDATA%\Lumina Photo Studio otherwise.
pub fn get_default_data_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("portable.txt").is_file() {
                return dir.join("data");
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local).join("Lumina Photo Studio");
        }
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        return PathBuf::from(home).join(".lumina");
    }
    PathBuf::from(".lumina")
}

fn default_theme() -> String { "system".into() }
fn default_accent() -> String { "#0A74F0".into() }
fn default_view_mode() -> String { "month".into() }
fn default_thumb_size() -> u32 { 190 }
fn default_import_mode() -> String { "index".into() }
fn default_managed_dir() -> String {
    let base = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    PathBuf::from(base).join("Pictures").join("Lumina Library").to_string_lossy().into_owned()
}
fn default_backup_dir() -> String {
    let base = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    PathBuf::from(base).join("Documents").join("Lumina Backups").to_string_lossy().into_owned()
}
fn default_slideshow_sec() -> u32 { 5 }
fn default_trash_days() -> u32 { 30 }
fn default_dup_thresh() -> u32 { 8 }
fn default_true() -> bool { true }
fn default_ai_device() -> String { "auto".into() }
fn default_face_cluster() -> f32 { 0.42 }
fn default_face_uncertain() -> f32 { 0.52 }
fn default_vault_lock() -> u32 { 5 }
fn default_perf_mode() -> String { "auto".into() }
fn default_update_repo() -> String { "MohamedTurkiDev/Lumina-Photo-Studio-Rust".into() }
fn default_win_w() -> u32 { 1360 }
fn default_win_h() -> u32 { 860 }
fn default_grid_thumb() -> u32 { 180 }
fn default_sort_order() -> String { "newest".into() }
fn default_language() -> String { "en".into() }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_accent")]
    pub accent_color: String,
    #[serde(default = "default_view_mode")]
    pub default_view_mode: String,
    #[serde(default = "default_thumb_size")]
    pub thumbnail_size: u32,
    #[serde(default = "default_import_mode")]
    pub default_import_mode: String,
    #[serde(default = "default_managed_dir")]
    pub managed_library_dir: String,
    #[serde(default = "default_slideshow_sec")]
    pub slideshow_interval_sec: u32,
    #[serde(default = "default_trash_days")]
    pub trash_retention_days: u32,
    pub stack_similar_in_timeline: bool,
    #[serde(default = "default_dup_thresh")]
    pub duplicate_similarity_threshold: u32,
    #[serde(default = "default_true")]
    pub face_recognition_enabled: bool,
    #[serde(default = "default_ai_device")]
    pub ai_device_preference: String,
    #[serde(default = "default_face_cluster")]
    pub face_cluster_threshold: f32,
    #[serde(default = "default_face_uncertain")]
    pub face_uncertain_threshold: f32,
    #[serde(default = "default_vault_lock")]
    pub vault_auto_lock_minutes: u32,
    #[serde(default = "default_backup_dir")]
    pub backup_dir: String,
    pub backup_schedule_days: u32,
    pub last_backup_at: String,
    #[serde(default = "default_true")]
    pub auto_index_on_import: bool,
    #[serde(default = "default_true")]
    pub online_map_tiles: bool,
    #[serde(default = "default_perf_mode")]
    pub performance_mode: String,
    #[serde(default = "default_update_repo")]
    pub update_repo: String,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default = "default_win_w")]
    pub window_width: u32,
    #[serde(default = "default_win_h")]
    pub window_height: u32,
    pub window_maximized: bool,
    #[serde(default = "default_grid_thumb")]
    pub grid_thumb_size: u32,
    #[serde(default = "default_sort_order")]
    pub sort_order: String,
    #[serde(default = "default_language")]
    pub language: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            accent_color: default_accent(),
            default_view_mode: default_view_mode(),
            thumbnail_size: default_thumb_size(),
            default_import_mode: default_import_mode(),
            managed_library_dir: default_managed_dir(),
            slideshow_interval_sec: default_slideshow_sec(),
            trash_retention_days: default_trash_days(),
            stack_similar_in_timeline: false,
            duplicate_similarity_threshold: default_dup_thresh(),
            face_recognition_enabled: true,
            ai_device_preference: default_ai_device(),
            face_cluster_threshold: default_face_cluster(),
            face_uncertain_threshold: default_face_uncertain(),
            vault_auto_lock_minutes: default_vault_lock(),
            backup_dir: default_backup_dir(),
            backup_schedule_days: 0,
            last_backup_at: String::new(),
            auto_index_on_import: true,
            online_map_tiles: true,
            performance_mode: default_perf_mode(),
            update_repo: default_update_repo(),
            auto_check_updates: true,
            window_width: default_win_w(),
            window_height: default_win_h(),
            window_maximized: false,
            grid_thumb_size: default_grid_thumb(),
            sort_order: default_sort_order(),
            language: default_language(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfigManager {
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
    pub thumb_cache_dir: PathBuf,
    pub face_cache_dir: PathBuf,
    pub vault_dir: PathBuf,
    pub models_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub config_path: PathBuf,
    pub config: AppConfig,
}

impl ConfigManager {
    pub fn new(data_dir: Option<PathBuf>) -> Result<Self> {
        let data_dir = data_dir.unwrap_or_else(get_default_data_dir);
        let db_path = data_dir.join("lumina.db");
        let thumb_cache_dir = data_dir.join("cache").join("thumbnails");
        let face_cache_dir = data_dir.join("cache").join("faces");
        let vault_dir = data_dir.join("vault");
        let models_dir = data_dir.join("models");
        let logs_dir = data_dir.join("logs");
        let config_path = data_dir.join("config.json");

        for d in [&data_dir, &thumb_cache_dir, &face_cache_dir, &vault_dir, &models_dir, &logs_dir] {
            fs::create_dir_all(d)?;
        }

        let config = Self::load_file(&config_path);
        Ok(Self {
            data_dir,
            db_path,
            thumb_cache_dir,
            face_cache_dir,
            vault_dir,
            models_dir,
            logs_dir,
            config_path,
            config,
        })
    }

    fn load_file(path: &Path) -> AppConfig {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) {
                if cfg.managed_library_dir.is_empty() {
                    cfg.managed_library_dir = default_managed_dir();
                }
                if cfg.backup_dir.is_empty() {
                    cfg.backup_dir = default_backup_dir();
                }
                return cfg;
            }
        }
        AppConfig::default()
    }

    pub fn save(&self) -> Result<()> {
        let tmp = self.config_path.with_extension("tmp");
        let json = serde_json::to_string_pretty(&self.config)?;
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &self.config_path)?;
        Ok(())
    }
}