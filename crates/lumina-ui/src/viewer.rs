use crate::i18n::Lang;
use crate::icons::{cover_uv, IconAtlas};
use crate::loader::ImageLoader;
use crate::tokens::{apple_card, primary_button, Palette};
use crate::video_player::{format_mmss, InlineVideoPlayer};
use eframe::egui::{self, Align, Color32, Key, Layout, Pos2, Rect, Rounding, Sense, Stroke, Vec2, ViewportCommand};
use lumina_core::{format_bytes, open_external_url};
use lumina_db::MediaItem;
use std::path::PathBuf;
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
    last_pill_w: f32,
    video: InlineVideoPlayer,
}

impl ViewerState {
    pub fn new(interval_sec: u32) -> Self {
        let now = Instant::now();
        Self {
            open: false,
            index: 0,
            fullscreen: false,
            fill_mode: false,
            inspector_open: false,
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
            last_pill_w: 440.0,
            video: InlineVideoPlayer::default(),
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
        icons: &IconAtlas,
        lang: Lang,
        pal: Palette,
        edit_json: Option<String>,
        thumb_cache_dir: &std::path::Path,
    ) -> ViewerAction {
        if !self.open || items.is_empty() {
            self.video.stop();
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
        let is_video = item.media_type == "video";

        if self.loaded_meta_id != item_id {
            self.loc_draft = item.location_label.clone().unwrap_or_default();
            self.notes_draft = item.notes.clone().unwrap_or_default();
            self.loaded_meta_id = item_id;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
        }

        let fallback_thumb_path = item
            .thumb_relpath
            .as_deref()
            .map(|rel| thumb_cache_dir.join(rel))
            .filter(|p| p.exists())
            .unwrap_or_else(|| PathBuf::from(&item_path));
        let _ = loader.get_or_request_thumb(item_id, fallback_thumb_path);

        if is_video {
            self.video.ensure_loaded(std::path::Path::new(&item_path), ctx);
            self.video.poll(ctx);
        } else {
            self.video.stop();
            loader.request_full(item_id, item_path.clone().into(), edit_json, item.orientation);
        }

        let mut action = ViewerAction::None;
        let typing = ctx.wants_keyboard_input();

        if self.diaporama_active && !is_video {
            if self.last_slide_tick.elapsed() >= Duration::from_secs(u64::from(self.interval_sec)) {
                self.index = (self.index + 1) % items.len();
                self.last_slide_tick = Instant::now();
            }
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let pointer = ctx.input(|i| i.pointer.hover_pos());
        if pointer != self.last_pointer_pos && pointer.is_some() {
            self.last_pointer_pos = pointer;
            self.last_mouse_move = Instant::now();
        }

        let mut req_fullscreen: Option<bool> = None;
        let mut req_toggle_video = false;
        let mut req_close = false;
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
                        req_fullscreen = Some(false);
                    } else {
                        req_close = true;
                    }
                } else if i.key_pressed(Key::F11) || (i.key_pressed(Key::F) && !i.modifiers.ctrl) {
                    req_fullscreen = Some(!self.fullscreen);
                } else if i.key_pressed(Key::Space) && is_video {
                    req_toggle_video = true;
                } else if i.key_pressed(Key::F5) || (i.key_pressed(Key::Space) && !is_video) {
                    self.diaporama_active = !self.diaporama_active;
                    self.last_slide_tick = Instant::now();
                    if self.diaporama_active && !self.fullscreen {
                        req_fullscreen = Some(true);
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
                } else if i.key_pressed(Key::E) && !i.modifiers.ctrl && !is_video {
                    action = ViewerAction::OpenEditor(item_id);
                } else if i.key_pressed(Key::L) && !i.modifiers.ctrl {
                    action = ViewerAction::ToggleFavorite(item_id, !item_fav);
                } else if i.key_pressed(Key::Delete) {
                    action = ViewerAction::Trash(item_id);
                }
            });
        }
        if let Some(on) = req_fullscreen {
            self.set_fullscreen(on, ctx);
        }
        if req_toggle_video {
            self.video.toggle_play(ctx);
        }
        if req_close {
            self.video.stop();
            self.open = false;
            return ViewerAction::Close;
        }

        let screen = ctx.screen_rect();
        let hover_top = pointer.map(|p| p.y <= screen.top() + 72.0).unwrap_or(false);
        let hover_bottom = pointer.map(|p| p.y >= screen.bottom() - 150.0).unwrap_or(false);
        let recently_moved = self.last_mouse_move.elapsed() < Duration::from_millis(1800);
        let show_top = !self.fullscreen || hover_top || recently_moved;
        let show_bottom = !self.fullscreen || hover_bottom || recently_moved;

        if self.inspector_open && !self.fullscreen {
            egui::SidePanel::right("viewer_inspector")
                .exact_width(310.0)
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(14.0))
                .show(ctx, |ui| {
                    apple_card(pal).show(ui, |ui| {
                        ui.heading(lang.t("Photo Info"));
                        ui.add_space(6.0);
                        let dims = match (item.width, item.height) {
                            (Some(w), Some(h)) => format!("{w} x {h}"),
                            _ => "Unknown".into(),
                        };
                        let cam = [item.camera_make.as_deref().unwrap_or(""), item.camera_model.as_deref().unwrap_or("")]
                            .join(" ")
                            .trim()
                            .to_string();
                        ui.label(format!("File: {}", item.original_filename));
                        ui.label(format!("Dimensions: {dims}"));
                        ui.label(format!("Size: {}", format_bytes(item.file_size.max(0) as u64)));
                        ui.label(format!("Taken: {}", item.date_taken));
                        ui.label(format!("Camera: {}", if cam.is_empty() { "Unknown" } else { &cam }));
                        ui.label(format!("Quality: {:.1}", item.quality_score));
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Location").small().color(pal.text_secondary));
                        ui.text_edit_singleline(&mut self.loc_draft);
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("Notes").small().color(pal.text_secondary));
                        ui.add(egui::TextEdit::multiline(&mut self.notes_draft).desired_rows(3));
                        ui.add_space(8.0);
                        if primary_button(ui, lang.t("Save Details"), pal).clicked() {
                            action = ViewerAction::SaveMetadata {
                                id: item_id,
                                location: self.loc_draft.trim().to_string(),
                                notes: self.notes_draft.trim().to_string(),
                            };
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Explorer").clicked() {
                                action = ViewerAction::Reveal(item_path.clone());
                            }
                            if !is_video && ui.button(lang.t("Set as Wallpaper")).clicked() {
                                action = ViewerAction::SetWallpaper(item_path.clone());
                            }
                        });
                    });
                });
        }

        if !self.fullscreen {
            egui::TopBottomPanel::top("viewer_top")
                .exact_height(52.0)
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
                .show(ctx, |ui| {
                    self.draw_top_bar(ui, item, items.len(), &mut action, ctx, icons, lang, pal, false);
                });

            egui::TopBottomPanel::bottom("viewer_bottom_dock")
                .exact_height(if is_video { 142.0 } else { 106.0 })
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(16.0, 6.0)))
                .show(ctx, |ui| {
                    if is_video {
                        self.draw_video_bar(ui, &item_path, ctx, icons, lang, pal, false);
                        ui.add_space(4.0);
                    }
                    self.draw_centered_pill(ui, items.len(), ctx, icons, lang, pal, false);
                    ui.add_space(6.0);
                    self.draw_filmstrip(ui, items, loader, thumb_cache_dir, pal);
                });
        }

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

                let active_tex = if is_video {
                    self.video.texture.as_ref().or_else(|| loader.get_cached_thumb(item_id))
                } else {
                    loader
                        .full_texture
                        .as_ref()
                        .and_then(|(id, tex)| if *id == item_id { Some(tex) } else { None })
                        .or_else(|| loader.get_cached_thumb(item_id))
                };

                if let Some(tex) = active_tex {
                    let ts = tex.size_vec2();
                    let scale = if self.fill_mode {
                        (rect.width() / ts.x).max(rect.height() / ts.y)
                    } else {
                        (rect.width() / ts.x).min(rect.height() / ts.y)
                    } * self.zoom;
                    let draw_size = ts * scale;
                    let draw_rect = Rect::from_center_size(rect.center() + self.pan, draw_size);
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    ui.painter().image(tex.id(), draw_rect, uv, Color32::WHITE);
                } else {
                    ui.centered_and_justified(|ui| ui.spinner());
                }

                if is_video && !self.video.has_ffmpeg {
                    let badge = Rect::from_center_size(rect.center(), Vec2::new(260.0, 44.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(badge));
                    child.centered_and_justified(|ui| {
                        if primary_button(ui, lang.t("External Player"), pal).clicked() {
                            open_external_url(&item_path);
                        }
                    });
                }

                if self.fullscreen && show_top {
                    let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 54.0));
                    ui.painter().rect_filled(top_rect, 0.0, Color32::from_rgba_unmultiplied(12, 12, 16, 224));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(18.0, 8.0))));
                    Self::apply_dark_glass_visuals(&mut child);
                    self.draw_top_bar(&mut child, item, items.len(), &mut action, ctx, icons, lang, pal, true);
                }

                if self.fullscreen && show_bottom {
                    let bot_h = if is_video { 150.0 } else { 114.0 };
                    let bot_rect = Rect::from_min_size(
                        Pos2::new(rect.left(), rect.bottom() - bot_h),
                        Vec2::new(rect.width(), bot_h),
                    );
                    ui.painter().rect_filled(bot_rect, 0.0, Color32::from_rgba_unmultiplied(12, 12, 16, 228));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bot_rect.shrink2(Vec2::new(16.0, 8.0))));
                    Self::apply_dark_glass_visuals(&mut child);
                    if is_video {
                        self.draw_video_bar(&mut child, &item_path, ctx, icons, lang, pal, true);
                        child.add_space(4.0);
                    }
                    self.draw_centered_pill(&mut child, items.len(), ctx, icons, lang, pal, true);
                    child.add_space(6.0);
                    self.draw_filmstrip(&mut child, items, loader, thumb_cache_dir, pal);
                }

                if items.len() > 1 && (!self.fullscreen || recently_moved) {
                    let left_btn = Rect::from_center_size(Pos2::new(rect.left() + 34.0, rect.center().y), Vec2::new(42.0, 68.0));
                    let right_btn = Rect::from_center_size(Pos2::new(rect.right() - 34.0, rect.center().y), Vec2::new(42.0, 68.0));
                    for (r, glyph, step) in [(left_btn, "<", -1isize), (right_btn, ">", 1isize)] {
                        let bresp = ui.allocate_rect(r, Sense::click());
                        let fill = if bresp.hovered() {
                            Color32::from_rgba_unmultiplied(24, 24, 30, 230)
                        } else {
                            Color32::from_rgba_unmultiplied(18, 18, 22, 145)
                        };
                        ui.painter().rect(r, Rounding::same(12.0), fill, Stroke::NONE);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(24.0), Color32::WHITE);
                        if bresp.clicked() {
                            self.index = ((self.index as isize + step).rem_euclid(items.len() as isize)) as usize;
                            self.last_slide_tick = Instant::now();
                        }
                    }
                }
            });

        action
    }

    fn apply_dark_glass_visuals(ui: &mut egui::Ui) {
        let v = ui.visuals_mut();
        v.override_text_color = Some(Color32::WHITE);
        v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 26);
        v.widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 26);
        v.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 52);
        v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 52);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42));
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 84));
    }

    fn draw_video_bar(
        &mut self,
        ui: &mut egui::Ui,
        item_path: &str,
        ctx: &egui::Context,
        icons: &IconAtlas,
        lang: Lang,
        pal: Palette,
        dark_glass: bool,
    ) {
        let tint = if dark_glass { Color32::WHITE } else { pal.text };
        let sub = if dark_glass { Color32::from_gray(200) } else { pal.text_secondary };
        ui.horizontal(|ui| {
            let bar_w = 560.0_f32.min(ui.available_width());
            ui.add_space(((ui.available_width() - bar_w) * 0.5).max(0.0));
            let (ico, lbl) = if self.video.playing { ("pause", lang.t("Pause")) } else { ("play", lang.t("Play")) };
            if icons.icon_text_btn(ui, ico, lbl, tint).clicked() {
                self.video.toggle_play(ctx);
            }
            let dur = self.video.duration_sec.max(1.0);
            let mut pos = self.video.position_sec.clamp(0.0, dur);
            ui.label(egui::RichText::new(format_mmss(pos)).small().color(sub));
            let sresp = ui.add(egui::Slider::new(&mut pos, 0.0..=dur).show_value(false));
            if sresp.drag_stopped() || (sresp.changed() && !sresp.dragged()) {
                self.video.seek_to(pos, ctx);
            }
            ui.label(egui::RichText::new(format_mmss(dur)).small().color(sub));
            if ui.button(if self.video.muted { lang.t("Unmute") } else { lang.t("Mute") }).clicked() {
                self.video.toggle_mute();
            }
            if ui.button(lang.t("External Player")).clicked() {
                open_external_url(item_path);
            }
        });
    }

    fn draw_top_bar(
        &mut self,
        ui: &mut egui::Ui,
        item: &MediaItem,
        total: usize,
        action: &mut ViewerAction,
        ctx: &egui::Context,
        icons: &IconAtlas,
        lang: Lang,
        pal: Palette,
        dark_glass: bool,
    ) {
        let tint = if dark_glass { Color32::WHITE } else { pal.text };
        ui.horizontal_centered(|ui| {
            if icons.icon_text_btn(ui, "chevron_left", lang.t("Back"), tint).clicked() {
                if self.fullscreen {
                    self.set_fullscreen(false, ctx);
                } else {
                    self.video.stop();
                    self.open = false;
                    *action = ViewerAction::Close;
                }
            }
            ui.add_space(10.0);
            ui.strong(&item.original_filename);
            let sub_col = if dark_glass { Color32::from_gray(200) } else { pal.text_secondary };
            ui.label(egui::RichText::new(format!("{}  |  {} / {}", item.date_taken, self.index + 1, total)).color(sub_col));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !self.fullscreen {
                    if icons.icon_text_btn(ui, "info", lang.t("Info"), if self.inspector_open { pal.accent } else { tint }).clicked() {
                        self.inspector_open = !self.inspector_open;
                    }
                } else if ui.button(lang.t("Exit Fullscreen (Esc)")).clicked() {
                    self.set_fullscreen(false, ctx);
                }
                if !self.fullscreen && item.media_type == "photo" && icons.icon_text_btn(ui, "edit", lang.t("Edit"), tint).clicked() {
                    *action = ViewerAction::OpenEditor(item.id);
                }
                let fav_tint = if item.is_favorite { Color32::from_rgb(255, 70, 90) } else { tint };
                if icons.icon_text_btn(ui, "favorites", if item.is_favorite { lang.t("Favorited") } else { lang.t("Favorite") }, fav_tint).clicked() {
                    *action = ViewerAction::ToggleFavorite(item.id, !item.is_favorite);
                }
            });
        });
    }

    fn draw_centered_pill(
        &mut self,
        ui: &mut egui::Ui,
        total: usize,
        ctx: &egui::Context,
        icons: &IconAtlas,
        lang: Lang,
        pal: Palette,
        dark_glass: bool,
    ) {
        let tint = if dark_glass { Color32::WHITE } else { pal.text };
        let pill_bg = if dark_glass { Color32::from_rgba_unmultiplied(36, 36, 44, 240) } else { pal.surface };
        let border = if dark_glass { Color32::from_rgba_unmultiplied(255, 255, 255, 38) } else { pal.separator };
        let pill_w = self.last_pill_w.min(ui.available_width());
        let left_pad = ((ui.available_width() - pill_w) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(left_pad);
            let pill_resp = egui::Frame::none()
                .fill(pill_bg)
                .stroke(Stroke::new(1.0_f32, border))
                .rounding(Rounding::same(18.0))
                .inner_margin(egui::Margin::symmetric(14.0, 5.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if icons.icon_btn(ui, "chevron_left", "<", tint).on_hover_text("Previous (Left)").clicked() && total > 1 {
                            self.index = (self.index + total - 1) % total;
                        }
                        if icons.icon_btn(ui, "chevron_right", ">", tint).on_hover_text("Next (Right)").clicked() && total > 1 {
                            self.index = (self.index + 1) % total;
                        }
                        ui.separator();
                        let (s_ico, s_txt) = if self.diaporama_active { ("pause", lang.t("Pause")) } else { ("play", lang.t("Diaporama")) };
                        if icons.icon_text_btn(ui, s_ico, s_txt, tint).on_hover_text("Slideshow (F5 / Space)").clicked() {
                            self.diaporama_active = !self.diaporama_active;
                            self.last_slide_tick = Instant::now();
                            if self.diaporama_active && !self.fullscreen {
                                self.set_fullscreen(true, ctx);
                            }
                        }
                        if ui.button(format!("{}s", self.interval_sec)).on_hover_text("3s / 5s / 8s").clicked() {
                            self.cycle_speed();
                        }
                        ui.separator();
                        if icons.icon_btn(ui, "zoom_out", "-", tint).clicked() {
                            self.zoom = (self.zoom / 1.25).max(1.0);
                        }
                        if icons.icon_btn(ui, "zoom_in", "+", tint).clicked() {
                            self.zoom = (self.zoom * 1.25).min(8.0);
                        }
                        if ui.button(lang.t("Fit")).clicked() {
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                            self.fill_mode = false;
                        }
                        let fill_btn = if self.fill_mode {
                            egui::Button::new(egui::RichText::new(lang.t("Fill")).color(Color32::WHITE).strong()).fill(pal.accent).stroke(Stroke::NONE)
                        } else {
                            egui::Button::new(egui::RichText::new(lang.t("Fill")).color(tint))
                        };
                        if ui.add(fill_btn.rounding(Rounding::same(8.0))).clicked() {
                            self.fill_mode = !self.fill_mode;
                            self.zoom = 1.0;
                            self.pan = Vec2::ZERO;
                        }
                        ui.separator();
                        if icons.icon_text_btn(ui, "fullscreen", if self.fullscreen { lang.t("Windowed") } else { lang.t("Fullscreen") }, tint).on_hover_text("F11").clicked() {
                            self.set_fullscreen(!self.fullscreen, ctx);
                        }
                    });
                });
            let actual_w = pill_resp.response.rect.width();
            if actual_w > 100.0 && (actual_w - self.last_pill_w).abs() > 1.0 {
                self.last_pill_w = actual_w;
            }
        });
    }

    fn draw_filmstrip(
        &mut self,
        ui: &mut egui::Ui,
        items: &[MediaItem],
        loader: &mut ImageLoader,
        thumb_cache_dir: &std::path::Path,
        pal: Palette,
    ) {
        let half = 7usize;
        let start = self.index.saturating_sub(half);
        let end = (self.index + half + 1).min(items.len());
        let count = end.saturating_sub(start);
        let strip_w = (count as f32) * 54.0;
        let left_pad = ((ui.available_width() - strip_w) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            ui.add_space(left_pad);
            ui.spacing_mut().item_spacing.x = 6.0;
            for idx in start..end {
                let it = &items[idx];
                let tpath = it
                    .thumb_relpath
                    .as_deref()
                    .map(|rel| thumb_cache_dir.join(rel))
                    .filter(|p| p.exists())
                    .unwrap_or_else(|| PathBuf::from(&it.file_path));
                let active = idx == self.index;
                let sz = if active { Vec2::new(56.0, 44.0) } else { Vec2::new(46.0, 38.0) };
                let (rect, resp) = ui.allocate_exact_size(sz, Sense::click());
                ui.painter().rect_filled(rect, Rounding::same(6.0), Color32::from_gray(40));
                if let Some(tex) = loader.get_or_request_thumb(it.id, tpath) {
                    let uv = cover_uv(tex.size_vec2(), rect.size(), 0.5);
                    egui::Image::new((tex.id(), rect.shrink(1.0).size()))
                        .uv(uv)
                        .rounding(Rounding::same(5.0))
                        .paint_at(ui, rect.shrink(1.0));
                }
                if active {
                    ui.painter().rect_stroke(rect, Rounding::same(6.0), Stroke::new(2.0_f32, pal.accent));
                }
                if resp.clicked() {
                    self.index = idx;
                    self.last_slide_tick = Instant::now();
                }
            }
        });
    }
}
