pub mod app;
pub mod compare;
pub mod creations_ui;
pub mod duplicates_ui;
pub mod editor_ui;
pub mod i18n;
pub mod icons;
pub mod loader;
pub mod locked_ui;
pub mod places_ui;
pub mod quick_viewer;
pub mod tokens;
pub mod video_player;
pub mod viewer;

use eframe::egui::{IconData, ViewportBuilder};
use lumina_core::ConfigManager;
use std::path::PathBuf;
use std::sync::Arc;

fn load_app_icon() -> Option<Arc<IconData>> {
    let mut cands = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(p) = exe.parent() {
            cands.push(p.join("assets").join("lumina_icon.png"));
        }
    }
    cands.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photo_Studio_Rust\assets\lumina_icon.png"));
    cands.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photos_Project\assets\lumina_icon.png"));

    for p in cands {
        if let Ok(img) = image::open(&p) {
            let rgba = img.resize_exact(128, 128, image::imageops::FilterType::Triangle).to_rgba8();
            return Some(Arc::new(IconData {
                width: rgba.width(),
                height: rgba.height(),
                rgba: rgba.into_raw(),
            }));
        }
    }
    None
}

pub fn run_native_ui() -> eframe::Result<()> {
    run_native_ui_with_file(None)
}

pub fn run_native_ui_with_file(initial_file: Option<PathBuf>) -> eframe::Result<()> {
    let cfg = ConfigManager::new(None).ok();
    let (w, h, max) = cfg
        .map(|c| (c.config.window_width as f32, c.config.window_height as f32, c.config.window_maximized))
        .unwrap_or((1360.0, 860.0, false));

    let title = if let Some(ref f) = initial_file {
        format!("{} - Lumina Photo Studio", f.file_name().and_then(|s| s.to_str()).unwrap_or("Viewer"))
    } else {
        "Lumina Photo Studio".into()
    };

    let mut vp = ViewportBuilder::default()
        .with_title(&title)
        .with_inner_size([w.max(960.0), h.max(640.0)])
        .with_maximized(max && initial_file.is_none());

    if let Some(icon) = load_app_icon() {
        vp = vp.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };

    eframe::run_native(
        "Lumina Photo Studio",
        options,
        Box::new(move |cc| {
            if let Some(file) = initial_file {
                Ok(Box::new(quick_viewer::QuickViewerApp::new(cc, file)))
            } else {
                Ok(Box::new(app::LuminaApp::new(cc)))
            }
        }),
    )
}
