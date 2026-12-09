use eframe::egui::{self, Color32, FontId, Margin, Pos2, Rounding, Sense, Stroke, Vec2, Visuals};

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
    surface_alt: Color32::from_rgb(0xE8, 0xE8, 0xEE),
    surface_hover: Color32::from_rgb(0xDC, 0xDC, 0xE4),
    text: Color32::from_rgb(0x1D, 0x1D, 0x1F),
    text_secondary: Color32::from_rgb(0x6E, 0x6E, 0x73),
    text_tertiary: Color32::from_rgb(0x8E, 0x8E, 0x93),
    separator: Color32::from_rgba_premultiplied(60, 60, 67, 36),
    accent: Color32::from_rgb(0x0A, 0x74, 0xF0),
    accent_hover: Color32::from_rgb(0x08, 0x66, 0xD6),
    accent_tint: Color32::from_rgba_premultiplied(10, 116, 240, 34),
    danger: Color32::from_rgb(0xE5, 0x34, 0x2B),
    success: Color32::from_rgb(0x2D, 0xB8, 0x4D),
};

pub const DARK: Palette = Palette {
    dark: true,
    window: Color32::from_rgb(0x14, 0x14, 0x16),
    sidebar: Color32::from_rgb(0x1C, 0x1C, 0x1F),
    surface: Color32::from_rgb(0x23, 0x23, 0x27),
    surface_alt: Color32::from_rgb(0x2C, 0x2C, 0x31),
    surface_hover: Color32::from_rgb(0x38, 0x38, 0x3E),
    text: Color32::from_rgb(0xF5, 0xF5, 0xF7),
    text_secondary: Color32::from_rgb(0x9A, 0x9A, 0xA2),
    text_tertiary: Color32::from_rgb(0x72, 0x72, 0x7A),
    separator: Color32::from_rgba_premultiplied(255, 255, 255, 22),
    accent: Color32::from_rgb(0x3D, 0x93, 0xFF),
    accent_hover: Color32::from_rgb(0x5A, 0xA4, 0xFF),
    accent_tint: Color32::from_rgba_premultiplied(61, 147, 255, 52),
    danger: Color32::from_rgb(0xFF, 0x62, 0x59),
    success: Color32::from_rgb(0x4A, 0xDE, 0x70),
};

pub fn apply_palette(ctx: &egui::Context, p: Palette) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.slider_width = 120.0;

    let mut visuals = if p.dark { Visuals::dark() } else { Visuals::light() };
    visuals.panel_fill = p.window;
    visuals.window_fill = p.surface;
    visuals.window_stroke = Stroke::new(1.0_f32, p.separator);
    visuals.extreme_bg_color = p.surface_alt;
    visuals.faint_bg_color = p.surface_alt;
    visuals.selection.bg_fill = p.accent_tint;
    visuals.selection.stroke = Stroke::new(1.5_f32, p.accent);
    visuals.window_rounding = Rounding::same(14.0);
    visuals.menu_rounding = Rounding::same(10.0);

    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.separator);
    visuals.widgets.inactive.bg_fill = p.surface_alt;
    visuals.widgets.inactive.weak_bg_fill = p.surface_alt;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.rounding = Rounding::same(9.0);
    visuals.widgets.hovered.bg_fill = p.surface_hover;
    visuals.widgets.hovered.weak_bg_fill = p.surface_hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.rounding = Rounding::same(9.0);
    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.weak_bg_fill = p.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(9.0);

    style.visuals = visuals;
    ctx.set_style(style);
}

/// Apple macOS/iPadOS left-aligned sidebar row with crisp guaranteed-contrast active pill.
pub fn sidebar_row(ui: &mut egui::Ui, icon: &str, label: &str, badge: Option<usize>, active: bool, pal: Palette) -> bool {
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

    ui.painter().text(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        icon,
        FontId::proportional(14.0),
        icon_color,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        fg,
    );

    if let Some(cnt) = badge {
        if cnt > 0 {
            let b_fg = if active { Color32::from_rgba_unmultiplied(255, 255, 255, 215) } else { pal.text_tertiary };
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
            .rounding(Rounding::same(9.0)),
    )
}

pub fn chip_button(ui: &mut egui::Ui, text: &str, active: bool, pal: Palette) -> bool {
    let fill = if active { pal.accent } else { pal.surface_alt };
    let fg = if active { Color32::WHITE } else { pal.text };
    ui.add(
        egui::Button::new(egui::RichText::new(text).color(fg).size(12.5))
            .fill(fill)
            .rounding(Rounding::same(14.0)),
    )
    .clicked()
}

pub fn apple_card(pal: Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0_f32, pal.separator))
        .rounding(Rounding::same(14.0))
        .inner_margin(Margin::same(16.0))
}