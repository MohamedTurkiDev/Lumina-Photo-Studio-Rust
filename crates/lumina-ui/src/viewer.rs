use crate::loader::ImageLoader;
use crate::tokens::Palette;
use eframe::egui::{self, Align, Color32, Key, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2, ViewportCommand};
use lumina_core::format_bytes;
use lumina_db::MediaItem;
use std::time::{Duration, Instant};

pub enum ViewerAction {
    None,
    Close,
    ToggleFavorite(i64, bool),
    Trash(i64),
    SaveMetadata { id: i64, location: String, notes: String },
    Reveal(String),
    SetWallpaper(String),
    OpenEditor(i64),
}

pub struct ViewerState {
    pub open: bool,
    pub index: usize,
    pub fullscreen: bool,
    pub fill_mode: bool,
    pub inspector_open: bool,
    pub diaporama_active: bool,
    pub interval_sec: u32,
    pub last_slide_tick: Instant,
    pub last_mouse_move: Instant,
    pub last_pointer_pos: Option<Pos2>,
    pub zoom: f32,
    pub pan: Vec2,
    pub loc_draft: String,
    pub notes_draft: String,
    pub loaded_meta_id: i64,
}

impl ViewerState {
    pub fn new(interval_sec: u32) -> Self {
        let now = Instant::now();
        Self {
            open: false,
            index: 0,
            fullscreen: false,
            fill_mode: false,
            inspector_open: false, // Closed by default (parity with v1.5.1)
            diaporama_active: false,
            interval_sec: if matches!(interval_sec, 3 | 5 | 8) { interval_sec } else { 5 },
            last_slide_tick: now,
            last_mouse_move: now,
            last_pointer_pos: None,
            zoom: 1.0,
            pan: Vec2::ZERO,
            loc_draft: String::new(),
            notes_draft: String::new(),
            loaded_meta_id: -1,
        }
    }

    pub fn open_at(&mut self, idx: usize, auto_diaporama: bool, ctx: &egui::Context) {
        self.open = true;
        self.index = idx;
        self.inspector_open = false;
        self.fill_mode = false;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.loaded_meta_id = -1;
        self.diaporama_active = auto_diaporama;
        self.last_slide_tick = Instant::now();
        self.last_mouse_move = Instant::now();
        if auto_diaporama {
            self.set_fullscreen(true, ctx);
        }
    }

    pub fn set_fullscreen(&mut self, on: bool, ctx: &egui::Context) {
        if self.fullscreen != on {
            self.fullscreen = on;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            if on {
                self.inspector_open = false;
            }
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        }
    }

    pub fn cycle_speed(&mut self) -> u32 {
        self.interval_sec = match self.interval_sec {
            3 => 5,
            5 => 8,
            _ => 3,
        };
        self.last_slide_tick = Instant::now();
        self.interval_sec
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        items: &[MediaItem],
        loader: &mut ImageLoader,
        pal: Palette,
        edit_json: Option<String>,
    ) -> ViewerAction {
        if !self.open || items.is_empty() {
            self.open = false;
            return ViewerAction::None;
        }
        if self.index >= items.len() {
            self.index = items.len() - 1;
        }
        let item = &items[self.index];
        let item_id = item.id;
        let item_fav = item.is_favorite;
        let item_path = item.file_path.clone();

        if self.loaded_meta_id != item_id {
            self.loc_draft = item.location_label.clone().unwrap_or_default();
            self.notes_draft = item.notes.clone().unwrap_or_default();
            self.loaded_meta_id = item_id;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
        }

        loader.request_full(item_id, item_path.clone().into(), edit_json);

        let mut action = ViewerAction::None;
        let typing = ctx.wants_keyboard_input();

        // Diaporama timer tick
        if self.diaporama_active {
            if self.last_slide_tick.elapsed() >= Duration::from_secs(u64::from(self.interval_sec)) {
                self.index = (self.index + 1) % items.len();
                self.last_slide_tick = Instant::now();
            }
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        // Track pointer movement for fullscreen auto-hide HUD
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        if pointer != self.last_pointer_pos && pointer.is_some() {
            self.last_pointer_pos = pointer;
            self.last_mouse_move = Instant::now();
        }

        // Bulletproof keyboard shortcuts (never stolen by filmstrip/canvas)
        if !typing {
            ctx.input(|i| {
                if i.key_pressed(Key::ArrowRight) && items.len() > 1 {
                    self.index = (self.index + 1) % items.len();
                    self.last_slide_tick = Instant::now();
                } else if i.key_pressed(Key::ArrowLeft) && items.len() > 1 {
                    self.index = (self.index + items.len() - 1) % items.len();
                    self.last_slide_tick = Instant::now();
                } else if i.key_pressed(Key::Home) {
                    self.index = 0;
                } else if i.key_pressed(Key::End) {
                    self.index = items.len().saturating_sub(1);
                } else if i.key_pressed(Key::Escape) {
                    if self.diaporama_active {
                        self.diaporama_active = false;
                    }
                    if self.fullscreen {
                        self.set_fullscreen(false, ctx);
                    } else {
                        self.open = false;
                        action = ViewerAction::Close;
                    }
                } else if i.key_pressed(Key::F11) || (i.key_pressed(Key::F) && !i.modifiers.ctrl) {
                    self.set_fullscreen(!self.fullscreen, ctx);
                } else if i.key_pressed(Key::F5) || i.key_pressed(Key::Space) {
                    self.diaporama_active = !self.diaporama_active;
                    self.last_slide_tick = Instant::now();
                    if self.diaporama_active && !self.fullscreen {
                        self.set_fullscreen(true, ctx);
                    }
                } else if i.key_pressed(Key::I) && !i.modifiers.ctrl {
                    self.inspector_open = !self.inspector_open;
                } else if i.key_pressed(Key::M) && !i.modifiers.ctrl {
                    self.fill_mode = !self.fill_mode;
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                } else if i.key_pressed(Key::Num0) {
                    self.zoom = 1.0;
                    self.pan = Vec2::ZERO;
                    self.fill_mode = false;
                } else if i.key_pressed(Key::Num1) {
                    self.zoom = 2.0;
                } else if i.key_pressed(Key::E) && !i.modifiers.ctrl {
                    action = ViewerAction::OpenEditor(item_id);
                } else if i.key_pressed(Key::L) && !i.modifiers.ctrl {
                    action = ViewerAction::ToggleFavorite(item_id, !item_fav);
                } else if i.key_pressed(Key::Delete) {
                    action = ViewerAction::Trash(item_id);
                }
            });
        }

        let screen = ctx.screen_rect();
        let hover_top = pointer.map(|p| p.y <= screen.top() + 68.0).unwrap_or(false);
        let hover_bottom = pointer.map(|p| p.y >= screen.bottom() - 124.0).unwrap_or(false);
        let recently_moved = self.last_mouse_move.elapsed() < Duration::from_millis(1600);
        let show_top = !self.fullscreen || hover_top || recently_moved;
        let show_bottom = !self.fullscreen || hover_bottom || recently_moved;

        // Right Inspector Panel (only when toggled open)
        if self.inspector_open && !self.fullscreen {
            egui::SidePanel::right("viewer_inspector")
                .exact_width(300.0)
                .frame(egui::Frame::none().fill(pal.surface).inner_margin(16.0))
                .show(ctx, |ui| {
                    ui.heading("Info");
                    ui.add_space(8.0);
                    let dims = match (item.width, item.height) {
                        (Some(w), Some(h)) => format!("{w} x {h}"),
                        _ => "Unknown".into(),
                    };
                    let cam = [item.camera_make.as_deref().unwrap_or(""), item.camera_model.as_deref().unwrap_or("")]
                        .join(" ")
                        .trim()
                        .to_string();
                    ui.label(format!("Type: {}", item.media_type));
                    ui.label(format!("Dimensions: {dims}"));
                    ui.label(format!("Size: {}", format_bytes(item.file_size.max(0) as u64)));
                    ui.label(format!("Date: {}", item.date_taken));
                    ui.label(format!("Camera: {}", if cam.is_empty() { "Unknown" } else { &cam }));
                    ui.label(format!("Quality: {:.1}", item.quality_score));
                    ui.separator();
                    ui.label("Location");
                    ui.text_edit_singleline(&mut self.loc_draft);
                    ui.add_space(6.0);
                    ui.label("Notes");
                    ui.add(egui::TextEdit::multiline(&mut self.notes_draft).desired_rows(3));
                    ui.add_space(8.0);
                    if ui.button("Save Details").clicked() {
                        action = ViewerAction::SaveMetadata {
                            id: item_id,
                            location: self.loc_draft.trim().to_string(),
                            notes: self.notes_draft.trim().to_string(),
                        };
                    }
                    ui.add_space(8.0);
                    if ui.button("Reveal in Explorer").clicked() {
                        action = ViewerAction::Reveal(item_path.clone());
                    }
                    if ui.button("Set as Wallpaper").clicked() {
                        action = ViewerAction::SetWallpaper(item_path.clone());
                    }
                });
        }

        // Top Bar (docked in normal mode)
        if !self.fullscreen {
            egui::TopBottomPanel::top("viewer_top")
                .exact_height(52.0)
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(14.0, 8.0)))
                .show(ctx, |ui| {
                    self.draw_top_bar(ui, item, items.len(), &mut action, ctx);
                });

            egui::TopBottomPanel::bottom("viewer_bottom")
                .exact_height(52.0)
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(14.0, 8.0)))
                .show(ctx, |ui| {
                    self.draw_bottom_pill(ui, items.len(), ctx);
                });
        }

        // Main Edge-to-Edge Canvas
        let bg = if self.fullscreen { Color32::BLACK } else { pal.window };
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(bg))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let resp = ui.allocate_rect(rect, Sense::click_and_drag());

                if resp.double_clicked() {
                    self.set_fullscreen(!self.fullscreen, ctx);
                }
                if resp.dragged() && self.zoom > 1.01 {
                    self.pan += resp.drag_delta();
                }
                let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
                if scroll_y.abs() > 0.1 && resp.hovered() {
                    let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
                    self.zoom = (self.zoom * factor).clamp(1.0, 8.0);
                    if self.zoom <= 1.02 {
                        self.pan = Vec2::ZERO;
                    }
                }

                if let Some((loaded_id, tex)) = &loader.full_texture {
                    if *loaded_id == item_id {
                        let ts = tex.size_vec2();
                        let scale = if self.fill_mode {
                            (rect.width() / ts.x).max(rect.height() / ts.y)
                        } else {
                            (rect.width() / ts.x).min(rect.height() / ts.y)
                        } * self.zoom;
                        let draw_size = ts * scale;
                        let draw_rect = Rect::from_center_size(rect.center() + self.pan, draw_size);
                        let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                        ui.painter().image(tex.id(), draw_rect, uv, Color32::WHITE);
                    } else {
                        ui.centered_and_justified(|ui| ui.spinner());
                    }
                } else {
                    ui.centered_and_justified(|ui| ui.spinner());
                }

                // Fullscreen Dark-Glass Floating Overlays (high contrast in both Light & Dark mode)
                if self.fullscreen && show_top {
                    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 54.0));
                    ui.painter().rect_filled(top_rect, 0.0, Color32::from_rgba_unmultiplied(12, 12, 16, 218));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(16.0, 8.0))));
                    child.visuals_mut().override_text_color = Some(Color32::WHITE);
                    self.draw_top_bar(&mut child, item, items.len(), &mut action, ctx);
                }

                if self.fullscreen && show_bottom {
                    let bot_rect = Rect::from_min_size(
                        Pos2::new(rect.left(), rect.bottom() - 58.0),
                        Vec2::new(rect.width(), 58.0),
                    );
                    ui.painter().rect_filled(bot_rect, 0.0, Color32::from_rgba_unmultiplied(12, 12, 16, 224));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bot_rect.shrink2(Vec2::new(16.0, 10.0))));
                    child.visuals_mut().override_text_color = Some(Color32::WHITE);
                    self.draw_bottom_pill(&mut child, items.len(), ctx);
                }

                // Subtle edge arrows
                if items.len() > 1 && (!self.fullscreen || recently_moved) {
                    let left_btn = Rect::from_center_size(Pos2::new(rect.left() + 34.0, rect.center().y), Vec2::new(40.0, 64.0));
                    let right_btn = Rect::from_center_size(Pos2::new(rect.right() - 34.0, rect.center().y), Vec2::new(40.0, 64.0));
                    for (r, glyph, step) in [(left_btn, "<", -1isize), (right_btn, ">", 1isize)] {
                        let bresp = ui.allocate_rect(r, Sense::click());
                        let fill = if bresp.hovered() {
                            Color32::from_rgba_unmultiplied(18, 18, 22, 220)
                        } else {
                            Color32::from_rgba_unmultiplied(18, 18, 22, 130)
                        };
                        ui.painter().rect(r, Rounding::same(10.0), fill, Stroke::NONE);
                        ui.painter().text(
                            r.center(),
                            egui::Align2::CENTER_CENTER,
                            glyph,
                            egui::FontId::proportional(24.0),
                            Color32::WHITE,
                        );
                        if bresp.clicked() {
                            self.index = ((self.index as isize + step).rem_euclid(items.len() as isize)) as usize;
                            self.last_slide_tick = Instant::now();
                        }
                    }
                }
            });

        action
    }

    fn draw_top_bar(
        &mut self,
        ui: &mut egui::Ui,
        item: &MediaItem,
        total: usize,
        action: &mut ViewerAction,
        ctx: &egui::Context,
    ) {
        ui.horizontal(|ui| {
            if ui.button("X Close").clicked() {
                if self.fullscreen {
                    self.set_fullscreen(false, ctx);
                } else {
                    self.open = false;
                    *action = ViewerAction::Close;
                }
            }
            ui.add_space(8.0);
            ui.strong(&item.original_filename);
            ui.label(format!("{}  |  {} of {}", item.date_taken, self.index + 1, total));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.fullscreen {
                    if ui.selectable_label(self.inspector_open, "Info (I)").clicked() {
                        self.inspector_open = !self.inspector_open;
                    }
                } else if ui.button("Exit Fullscreen (Esc)").clicked() {
                    self.set_fullscreen(false, ctx);
                }
                if !self.fullscreen && item.media_type == "photo" && ui.button("Edit (E)").clicked() {
                    *action = ViewerAction::OpenEditor(item.id);
                }
                let fav_lbl = if item.is_favorite { "♥ Favorited" } else { "♡ Favorite" };
                if ui.button(fav_lbl).clicked() {
                    *action = ViewerAction::ToggleFavorite(item.id, !item.is_favorite);
                }
            });
        });
    }

    fn draw_bottom_pill(&mut self, ui: &mut egui::Ui, total: usize, ctx: &egui::Context) {
        ui.horizontal_centered(|ui| {
            if ui.button("< Prev").clicked() && total > 1 {
                self.index = (self.index + total - 1) % total;
            }
            if ui.button("Next >").clicked() && total > 1 {
                self.index = (self.index + 1) % total;
            }
            ui.separator();
            let slide_txt = if self.diaporama_active { "Pause (Space)" } else { "Diaporama (F5)" };
            if ui.button(slide_txt).clicked() {
                self.diaporama_active = !self.diaporama_active;
                self.last_slide_tick = Instant::now();
                if self.diaporama_active && !self.fullscreen {
                    self.set_fullscreen(true, ctx);
                }
            }
            if ui.button(format!("{}s", self.interval_sec)).on_hover_text("Cycle Diaporama speed").clicked() {
                self.cycle_speed();
            }
            ui.separator();
            if ui.button("-").clicked() {
                self.zoom = (self.zoom / 1.25).max(1.0);
            }
            if ui.button("+").clicked() {
                self.zoom = (self.zoom * 1.25).min(8.0);
            }
            if ui.button("Fit (0)").clicked() {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.fill_mode = false;
            }
            if ui.button(if self.fill_mode { "Fill: ON (M)" } else { "Fill (M)" }).clicked() {
                self.fill_mode = !self.fill_mode;
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            }
            ui.separator();
            if ui.button(if self.fullscreen { "Windowed (F11)" } else { "Fullscreen (F11)" }).clicked() {
                self.set_fullscreen(!self.fullscreen, ctx);
            }
        });
    }
}