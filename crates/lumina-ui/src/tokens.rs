use crate::icons::IconAtlas;
use eframe::egui::{self, Color32, FontId, Margin, Pos2, Rect, Rounding, Sense, Shadow, Stroke, Vec2, Visuals};

pub const SIDEBAR_WIDTH: f32 = 244.0;
pub const GRID_GAP: f32 = 8.0;
pub const FOOTER_HEIGHT: f32 = 42.0;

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
    pub accent_hover: Color32,
    pub accent_tint: Color32,
    pub danger: Color32,
    pub success: Color32,
}

pub const LIGHT: Palette = Palette {
    dark: false,
    window: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    sidebar: Color32::from_rgb(0xEC, 0xEC, 0xF1),
    surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    surface_alt: Color32::from_rgb(0xE8, 0xE8, 0xEF),
    surface_hover: Color32::from_rgb(0xDC, 0xDC, 0xE6),
    text: Color32::from_rgb(0x11, 0x11, 0x14),
    text_secondary: Color32::from_rgb(0x4A, 0x4A, 0x52),
    text_tertiary: Color32::from_rgb(0x6E, 0x6E, 0x76),
    separator: Color32::from_rgb(0xC6, 0xC6, 0xD0),
    accent: Color32::from_rgb(0x0A, 0x74, 0xF0),
    accent_hover: Color32::from_rgb(0x08, 0x66, 0xD6),
    accent_tint: Color32::from_rgba_premultiplied(10, 116, 240, 34),
    danger: Color32::from_rgb(0xD9, 0x2B, 0x24),
    success: Color32::from_rgb(0x23, 0x99, 0x3D),
};

pub const DARK: Palette = Palette {
    dark: true,
    window: Color32::from_rgb(0x14, 0x14, 0x16),
    sidebar: Color32::from_rgb(0x1C, 0x1C, 0x1F),
    surface: Color32::from_rgb(0x22, 0x22, 0x26),
    surface_alt: Color32::from_rgb(0x2B, 0x2B, 0x30),
    surface_hover: Color32::from_rgb(0x36, 0x36, 0x3D),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    text_secondary: Color32::from_rgb(0x9E, 0x9E, 0xA6),
    text_tertiary: Color32::from_rgb(0x72, 0x72, 0x7A),
    separator: Color32::from_rgb(0x32, 0x32, 0x39),
    accent: Color32::from_rgb(0x3D, 0x93, 0xFF),
    accent_hover: Color32::from_rgb(0x5A, 0xA4, 0xFF),
    accent_tint: Color32::from_rgba_premultiplied(61, 147, 255, 52),
    danger: Color32::from_rgb(0xFF, 0x62, 0x59),
    success: Color32::from_rgb(0x4A, 0xDE, 0x70),
};

pub fn load_native_windows_font(ctx: &egui::Context) {
    for p in [r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\SegoeUI.ttf"] {
        if let Ok(bytes) = std::fs::read(p) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert("segoe_ui".into(), egui::FontData::from_owned(bytes));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "segoe_ui".into());
            ctx.set_fonts(fonts);
            break;
        }
    }
}

pub fn apply_palette(ctx: &egui::Context, p: Palette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.slider_width = 130.0;

    let btn_bg = if p.dark { Color32::from_rgb(0x2B, 0x2B, 0x32) } else { Color32::WHITE };
    let btn_hover = if p.dark { Color32::from_rgb(0x38, 0x38, 0x42) } else { Color32::from_rgb(0xEA, 0xEA, 0xF2) };
    let btn_stroke = if p.dark { Color32::from_rgb(0x3E, 0x3E, 0x48) } else { Color32::from_rgb(0xC0, 0xC0, 0xCC) };
    let btn_hover_stroke = if p.dark { Color32::from_rgb(0x54, 0x54, 0x62) } else { Color32::from_rgb(0x9E, 0x9E, 0xAE) };

    let mut visuals = if p.dark { Visuals::dark() } else { Visuals::light() };
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.window;
    visuals.window_fill = p.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, p.separator);
    visuals.extreme_bg_color = if p.dark { Color32::from_rgb(0x18, 0x18, 0x1C) } else { Color32::WHITE };
    visuals.faint_bg_color = p.surface_alt;
    visuals.selection.bg_fill = p.accent_tint;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.accent);
    visuals.window_rounding = Rounding::same(14.0);
    visuals.menu_rounding = Rounding::same(10.0);

    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.separator);

    // Crisp native macOS/iOS button surfaces (white + 1px hairline in Light Mode)
    visuals.widgets.inactive.bg_fill = btn_bg;
    visuals.widgets.inactive.weak_bg_fill = btn_bg;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, btn_stroke);
    visuals.widgets.inactive.rounding = Rounding::same(9.0);

    visuals.widgets.hovered.bg_fill = btn_hover;
    visuals.widgets.hovered.weak_bg_fill = btn_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, btn_hover_stroke);
    visuals.widgets.hovered.rounding = Rounding::same(9.0);

    // In egui 0.29, Visuals::strong_text_color() reads widgets.active.fg_stroke.color!
    // Keeping fg_stroke = p.text guarantees crisp dark bold headings in Light Mode.
    visuals.widgets.active.bg_fill = btn_hover;
    visuals.widgets.active.weak_bg_fill = btn_hover;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.active.rounding = Rounding::same(9.0);

    visuals.widgets.open.bg_fill = btn_hover;
    visuals.widgets.open.weak_bg_fill = btn_hover;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.accent);
    visuals.widgets.open.rounding = Rounding::same(9.0);

    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn sidebar_row(
    ui: &mut egui::Ui,
    icons: &IconAtlas,
    icon_name: &str,
    label: &str,
    badge: Option<usize>,
    active: bool,
    pal: Palette,
) -> bool {
    let desired = Vec2::new(ui.available_width(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let bg = if active {
        pal.accent
    } else if resp.hovered() {
        pal.surface_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
    }

    let fg = if active { Color32::WHITE } else { pal.text };
    let icon_color = if active { Color32::WHITE } else { pal.accent };

    let ico_rect = Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
    if !icons.paint(ui, icon_name, ico_rect, icon_color) {
        ui.painter().circle_filled(ico_rect.center(), 3.5, icon_color);
    }

    ui.painter().text(
        Pos2::new(rect.left() + 36.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        fg,
    );

    if let Some(cnt) = badge {
        if cnt > 0 {
            let b_fg = if active {
                Color32::from_rgba_unmultiplied(255, 255, 255, 215)
            } else {
                pal.text_tertiary
            };
            ui.painter().text(
                Pos2::new(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                cnt.to_string(),
                FontId::proportional(11.5),
                b_fg,
            );
        }
    }
    resp.clicked()
}

pub fn primary_button(ui: &mut egui::Ui, text: &str, pal: Palette) -> egui::Response {
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(Color32::WHITE).strong())
            .fill(pal.accent)
            .stroke(Stroke::NONE)
            .rounding(Rounding::same(9.0)),
    )
}

pub fn chip_button(ui: &mut egui::Ui, text: &str, active: bool, pal: Palette) -> bool {
    let fill = if active {
        pal.accent
    } else if pal.dark {
        pal.surface_alt
    } else {
        Color32::WHITE
    };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, if pal.dark { pal.separator } else { Color32::from_rgb(0xC0, 0xC0, 0xCC) })
    };
    let fg = if active { Color32::WHITE } else { pal.text };
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(fg).size(12.5))
            .fill(fill)
            .stroke(stroke)
            .rounding(Rounding::same(14.0)),
    )
    .clicked()
}

pub fn apple_card(pal: Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0_f32, pal.separator))
        .rounding(Rounding::same(14.0))
        .shadow(Shadow {
            offset: Vec2::new(0.0, 2.0),
            blur: 8.0,
            spread: 0.0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if pal.dark { 45 } else { 14 }),
        })
        .inner_margin(Margin::same(18.0))
}