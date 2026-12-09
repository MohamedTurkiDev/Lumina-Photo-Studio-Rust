use crate::tokens::Palette;
use eframe::egui::{self, Color32, ColorImage, Context, Key, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use lumina_db::MediaItem;
use lumina_media::apply_exif_orientation;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub enum CompareAction {
    None,
    Close,
    ToggleFavorite(i64, bool),
    Trash(i64),
}

pub struct CompareState {
    pub open: bool,
    pub items: Vec<MediaItem>,
    textures: Vec<Option<TextureHandle>>,
    rx: Option<Receiver<(usize, ColorImage)>>,
    zoom: f32,
    pan: Vec2,
}

impl Default for CompareState {
    fn default() -> Self {
        Self {
            open: false,
            items: Vec::new(),
            textures: Vec::new(),
            rx: None,
            zoom: 1.0,
            pan: Vec2::ZERO,
        }
    }
}

impl CompareState {
    pub fn open_items(&mut self, items: Vec<MediaItem>, ctx: &Context) {
        let limited: Vec<MediaItem> = items.into_iter().take(4).collect();
        if limited.len() < 2 {
            return;
        }
        let n = limited.len();
        self.items = limited.clone();
        self.textures = vec![None; n];
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.open = true;

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let paths: Vec<(PathBuf, i32)> = limited.iter().map(|m| (PathBuf::from(&m.file_path), m.orientation)).collect();
        let ctx_bg = ctx.clone();

        thread::spawn(move || {
            for (i, (p, ori)) in paths.into_iter().enumerate() {
                if let Ok(img) = image::open(&p) {
                    let img = apply_exif_orientation(img, ori);
                    let resized = if img.width().max(img.height()) > 1600 {
                        img.resize(1600, 1600, image::imageops::FilterType::Triangle)
                    } else {
                        img
                    };
                    let rgb = resized.to_rgb8();
                    let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
                    let _ = tx.send((i, ci));
                    ctx_bg.request_repaint();
                }
            }
        });
    }

    pub fn show(&mut self, ctx: &Context, pal: Palette) -> CompareAction {
        if !self.open {
            return CompareAction::None;
        }
        if let Some(rx) = &self.rx {
            while let Ok((idx, ci)) = rx.try_recv() {
                if idx < self.textures.len() {
                    self.textures[idx] = Some(ctx.load_texture(format!("cmp_{idx}"), ci, TextureOptions::LINEAR));
                }
            }
        }

        let mut action = CompareAction::None;
        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                self.open = false;
                action = CompareAction::Close;
            } else if i.key_pressed(Key::Num0) {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            }
        });

        egui::TopBottomPanel::top("compare_top")
            .exact_height(48.0)
            .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(14.0, 8.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if ui.button("X Close (Esc)").clicked() {
                        self.open = false;
                        action = CompareAction::Close;
                    }
                    ui.add_space(10.0);
                    ui.strong(format!("Side-by-Side Compare ({} photos — synchronized zoom & pan)", self.items.len()));
                    ui.separator();
                    if ui.button("Fit All (0)").clicked() {
                        self.zoom = 1.0;
                        self.pan = Vec2::ZERO;
                    }
                    ui.label(format!("Zoom: {:.0}%", self.zoom * 100.0));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.window).inner_margin(12.0))
            .show(ctx, |ui| {
                let n = self.items.len().max(1);
                ui.columns(n, |cols| {
                    for i in 0..n {
                        let item = &self.items[i];
                        let id = item.id;
                        let is_fav = item.is_favorite;
                        let col = &mut cols[i];
                        col.horizontal(|ui| {
                            ui.strong(&item.original_filename);
                            ui.label(format!("Q={:.1}", item.quality_score));
                            if ui.button(if is_fav { "♥" } else { "♡" }).clicked() {
                                action = CompareAction::ToggleFavorite(id, !is_fav);
                            }
                            if ui.button("Trash").clicked() {
                                action = CompareAction::Trash(id);
                            }
                        });
                        let avail = col.available_rect_before_wrap();
                        let resp = col.allocate_rect(avail, Sense::drag());
                        col.painter().rect(avail, Rounding::same(8.0), pal.surface_alt, Stroke::new(1.0_f32, pal.separator));

                        if resp.dragged() {
                            self.pan += resp.drag_delta();
                        }
                        if resp.hovered() {
                            let sy = ctx.input(|inp| inp.raw_scroll_delta.y);
                            if sy.abs() > 0.1 {
                                self.zoom = (self.zoom * if sy > 0.0 { 1.15 } else { 1.0 / 1.15 }).clamp(1.0, 8.0);
                                if self.zoom <= 1.02 {
                                    self.pan = Vec2::ZERO;
                                }
                            }
                        }

                        if let Some(Some(tex)) = self.textures.get(i) {
                            let ts = tex.size_vec2();
                            let scale = (avail.width() / ts.x).min(avail.height() / ts.y) * self.zoom;
                            let draw_rect = Rect::from_center_size(avail.center() + self.pan, ts * scale);
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                            col.painter().with_clip_rect(avail).image(tex.id(), draw_rect, uv, Color32::WHITE);
                        } else {
                            col.centered_and_justified(|ui| ui.spinner());
                        }
                    }
                });
            });

        action
    }
}