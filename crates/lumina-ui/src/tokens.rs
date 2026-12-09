use eframe::egui::{Color32, Rounding, Stroke, Visuals};

pub const SIDEBAR_WIDTH: f32 = 240.0;
pub const GRID_GAP: f32 = 8.0;
pub const FOOTER_HEIGHT: f32 = 38.0;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub window: Color32,
    pub sidebar: Color32,
    pub surface: Color32,
    pub surface_alt: Color32,
    pub surface_hover: Color32,
    pub text: Color32,
    pub text_secondary: Color32,
    pub text_tertiary: Color32,
    pub separator: Color32,
    pub accent: Color32,
    pub accent_tint: Color32,
    pub danger: Color32,
}

pub const LIGHT: Palette = Palette {
    dark: false,
    window: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    sidebar: Color32::from_rgb(0xEC, 0xEC, 0xF1),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_alt: Color32::from_rgb(0xEE, 0xEE, 0xF3),
    surface_hover: Color32::from_rgb(0xE4, 0xE4, 0xEA),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    text_secondary: Color32::from_rgb(0x6E, 0x6E, 0x73),
    text_tertiary: Color32::from_rgb(0xA1, 0xA1, 0xA6),
    separator: Color32::from_rgba_premultiplied(60, 60, 67, 36),
    accent: Color32::from_rgb(0x0A, 0x74, 0xF0),
    accent_tint: Color32::from_rgba_premultiplied(10, 116, 240, 32),
    danger: Color32::from_rgb(0xE5, 0x34, 0x2B),
};

pub const DARK: Palette = Palette {
    dark: true,
    window: Color32::from_rgb(0x14, 0x14, 0x16),
    sidebar: Color32::from_rgb(0x1C, 0x1C, 0x1F),
    surface: Color32::from_rgb(0x23, 0x23, 0x26),
    surface_alt: Color32::from_rgb(0x2C, 0x2C, 0x30),
    surface_hover: Color32::from_rgb(0x36, 0x36, 0x3B),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    text_secondary: Color32::from_rgb(0x9A, 0x9A, 0xA2),
    text_tertiary: Color32::from_rgb(0x63, 0x63, 0x68),
    separator: Color32::from_rgba_premultiplied(255, 255, 255, 24),
    accent: Color32::from_rgb(0x3D, 0x93, 0xFF),
    accent_tint: Color32::from_rgba_premultiplied(61, 147, 255, 48),
    danger: Color32::from_rgb(0xFF, 0x62, 0x59),
};

pub fn apply_palette(ctx: &eframe::egui::Context, p: Palette) {
    let mut visuals = if p.dark { Visuals::dark() } else { Visuals::light() };
    visuals.panel_fill = p.window;
    visuals.window_fill = p.surface;
    visuals.extreme_bg_color = p.surface_alt;
    visuals.faint_bg_color = p.surface_alt;
    visuals.selection.bg_fill = p.accent_tint;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.accent);
    visuals.window_rounding = Rounding::same(12.0);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.bg_fill = p.surface_alt;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.rounding = Rounding::same(8.0);
    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.rounding = Rounding::same(8.0);
    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(8.0);
    ctx.set_visuals(visuals);
}