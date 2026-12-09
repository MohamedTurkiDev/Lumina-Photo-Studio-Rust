pub mod app;
pub mod compare;
pub mod creations_ui;
pub mod editor_ui;
pub mod loader;
pub mod locked_ui;
pub mod places_ui;
pub mod tokens;
pub mod viewer;

use eframe::egui::ViewportBuilder;
use lumina_core::ConfigManager;

pub fn run_native_ui() -> eframe::Result<()> {
    let cfg = ConfigManager::new(None).ok();
    let (w, h, max) = cfg
        .map(|c| (c.config.window_width as f32, c.config.window_height as f32, c.config.window_maximized))
        .unwrap_or((1360.0, 860.0, false));

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Lumina Photo Studio")
            .with_inner_size([w.max(960.0), h.max(640.0)])
            .with_maximized(max),
        ..Default::default()
    };

    eframe::run_native(
        "Lumina Photo Studio",
        options,
        Box::new(|cc| Ok(Box::new(app::LuminaApp::new(cc)))),
    )
}