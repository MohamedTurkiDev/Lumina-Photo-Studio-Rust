use crate::icons::{cover_uv, IconAtlas};
use crate::tokens::{apple_card, primary_button, Palette};
use eframe::egui::{self, Align, Color32, ColorImage, Context, Key, Layout, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use lumina_ai::DuplicateGroup;
use lumina_core::format_bytes;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub enum DuplicatesAction {
    None,
    Close,
    TrashIds(Vec<i64>),
}

struct DupImgReq {
    media_id: i64,
    path: PathBuf,
}

struct DupImgRes {
    media_id: i64,
    image: ColorImage,
}

pub struct DuplicatesCleanerState {
    pub open: bool,
    pub groups: Vec<DuplicateGroup>,
    pub group_idx: usize,
    pub candidate_idx: usize,
    pub drag_offset_x: f32,
    pub kept_ids: HashSet<i64>,
    pub trashed_count: usize,
    tx: Sender<DupImgReq>,
    rx: Receiver<DupImgRes>,
    textures: HashMap<i64, TextureHandle>,
    in_flight: HashSet<i64>,
}

impl DuplicatesCleanerState {
    pub fn new(ctx: Context) -> Self {
        let (tx, req_rx) = mpsc::channel::<DupImgReq>();
        let (res_tx, rx) = mpsc::channel::<DupImgRes>();
        let ctx_bg = ctx;

        thread::Builder::new()
            .name("lumina-dup-preview".into())
            .spawn(move || {
                while let Ok(req) = req_rx.recv() {
                    if let Ok(img) = image::open(&req.path) {
                        let resized = if img.width().max(img.height()) > 1200 {
                            img.resize(1200, 1200, image::imageops::FilterType::Triangle)
                        } else {
                            img
                        };
                        let rgb = resized.to_rgb8();
                        let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
                        let _ = res_tx.send(DupImgRes { media_id: req.media_id, image: ci });
                        ctx_bg.request_repaint();
                    }
                }
            })
            .expect("spawn duplicate previewer");

        Self {
            open: false,
            groups: Vec::new(),
            group_idx: 0,
            candidate_idx: 1,
            drag_offset_x: 0.0,
            kept_ids: HashSet::new(),
            trashed_count: 0,
            tx,
            rx,
            textures: HashMap::new(),
            in_flight: HashSet::new(),
        }
    }

    pub fn open_with(&mut self, groups: Vec<DuplicateGroup>) {
        self.groups = groups;
        self.group_idx = 0;
        self.candidate_idx = 1;
        self.drag_offset_x = 0.0;
        self.kept_ids.clear();
        self.trashed_count = 0;
        self.open = true;
    }

    fn get_or_load(&mut self, media_id: i64, path: &str) -> Option<&TextureHandle> {
        if self.textures.contains_key(&media_id) {
            return self.textures.get(&media_id);
        }
        let pb = PathBuf::from(path);
        if !self.in_flight.contains(&media_id) && pb.exists() {
            self.in_flight.insert(media_id);
            let _ = self.tx.send(DupImgReq { media_id, path: pb });
        }
        None
    }

    fn advance_candidate(&mut self) {
        self.drag_offset_x = 0.0;
        if let Some(grp) = self.groups.get(self.group_idx) {
            if self.candidate_idx + 1 < grp.items.len() {
                self.candidate_idx += 1;
                return;
            }
        }
        if self.group_idx + 1 < self.groups.len() {
            self.group_idx += 1;
            self.candidate_idx = 1;
        }
    }

    pub fn show(&mut self, ctx: &Context, icons: &IconAtlas, pal: Palette) -> DuplicatesAction {
        if !self.open {
            return DuplicatesAction::None;
        }

        while let Ok(res) = self.rx.try_recv() {
            self.in_flight.remove(&res.media_id);
            let tex = ctx.load_texture(format!("dup_{}", res.media_id), res.image, TextureOptions::LINEAR);
            self.textures.insert(res.media_id, tex);
        }

        let mut action = DuplicatesAction::None;
        let mut swipe_keep = false;
        let mut swipe_trash = false;

        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                self.open = false;
                action = DuplicatesAction::Close;
            } else if i.key_pressed(Key::ArrowRight) {
                swipe_keep = true;
            } else if i.key_pressed(Key::ArrowLeft) {
                swipe_trash = true;
            }
        });

        // Top Bar
        egui::TopBottomPanel::top("dup_cleaner_top")
            .exact_height(54.0)
            .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if icons.icon_text_btn(ui, "chevron_left", "Done", pal.text).clicked() {
                        self.open = false;
                        action = DuplicatesAction::Close;
                    }
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Duplicate Cleaner Studio").size(16.0).strong());
                    if !self.groups.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "Group {} of {}  |  {} cleaned",
                                self.group_idx + 1,
                                self.groups.len(),
                                self.trashed_count
                            ))
                            .color(pal.text_secondary),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !self.groups.is_empty() {
                            if ui.add_enabled(self.group_idx + 1 < self.groups.len(), egui::Button::new("Next Group >")).clicked() {
                                self.group_idx += 1;
                                self.candidate_idx = 1;
                                self.drag_offset_x = 0.0;
                            }
                            if ui.add_enabled(self.group_idx > 0, egui::Button::new("< Prev Group")).clicked() {
                                self.group_idx -= 1;
                                self.candidate_idx = 1;
                                self.drag_offset_x = 0.0;
                            }
                        }
                    });
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.window).inner_margin(20.0))
            .show(ctx, |ui| {
                if self.groups.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new("Your library is clean — no exact or similar duplicates remaining!")
                                    .size(16.0)
                                    .color(pal.text_secondary),
                            )
                            .selectable(false),
                        );
                    });
                    return;
                }

                if self.group_idx >= self.groups.len() {
                    self.group_idx = self.groups.len() - 1;
                }
                let grp = self.groups[self.group_idx].clone();
                if grp.items.len() < 2 {
                    self.groups.remove(self.group_idx);
                    return;
                }
                if self.candidate_idx >= grp.items.len() || self.candidate_idx == 0 {
                    self.candidate_idx = 1;
                }

                let best = &grp.items[0];
                let cand = &grp.items[self.candidate_idx];

                // Preload both textures
                let _ = self.get_or_load(best.id, &best.file_path);
                let _ = self.get_or_load(cand.id, &cand.file_path);

                // Top instruction & quick-clean bar
                ui.horizontal(|ui| {
                    let kind_badge = if grp.kind == "exact" { "EXACT DUPLICATE" } else { "LOOK-ALIKE" };
                    ui.label(egui::RichText::new(kind_badge).strong().color(pal.accent));
                    ui.label(
                        egui::RichText::new("Drag the right photo LEFT to Trash, RIGHT to Keep — or use Left / Right arrow keys")
                            .color(pal.text_secondary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if primary_button(ui, "Keep Best, Trash All Extras", pal).clicked() {
                            let extras: Vec<i64> = grp.items.iter().skip(1).map(|m| m.id).collect();
                            self.trashed_count += extras.len();
                            self.groups.remove(self.group_idx);
                            self.candidate_idx = 1;
                            action = DuplicatesAction::TrashIds(extras);
                        }
                    });
                });
                ui.add_space(12.0);

                // Side-by-Side Comparison: Left = Best Reference, Right = Swipeable Candidate
                let card_h = (ui.available_height() - 125.0).max(260.0);
                ui.columns(2, |cols| {
                    // LEFT: Best Quality Reference
                    apple_card(pal).show(&mut cols[0], |ui| {
                        ui.horizontal(|ui| {
                            egui::Frame::none()
                                .fill(pal.success)
                                .rounding(Rounding::same(6.0))
                                .inner_margin(egui::Margin::symmetric(8.0, 2.0))
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("BEST QUALITY").small().strong().color(Color32::WHITE));
                                });
                            ui.strong(&best.original_filename);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}  |  Q={:.1}", format_bytes(best.file_size.max(0) as u64), best.quality_score))
                                        .small()
                                        .color(pal.text_secondary),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h - 46.0), Sense::hover());
                        ui.painter().rect_filled(rect, Rounding::same(10.0), pal.surface_alt);
                        if let Some(tex) = self.textures.get(&best.id) {
                            let ts = tex.size_vec2();
                            let scale = (rect.width() / ts.x).min(rect.height() / ts.y);
                            let draw = Rect::from_center_size(rect.center(), ts * scale);
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            egui::Image::new((tex.id(), draw.size())).uv(uv).rounding(Rounding::same(8.0)).paint_at(ui, draw);
                        } else {
                            ui.put(rect, egui::Spinner::new());
                        }
                    });

                    // RIGHT: Swipeable Candidate Photo
                    apple_card(pal).show(&mut cols[1], |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("CANDIDATE {} / {}", self.candidate_idx, grp.items.len() - 1))
                                    .small()
                                    .strong()
                                    .color(pal.accent),
                            );
                            ui.strong(&cand.original_filename);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(format!("{}  |  Q={:.1}", format_bytes(cand.file_size.max(0) as u64), cand.quality_score))
                                        .small()
                                        .color(pal.text_secondary),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), card_h - 46.0), Sense::drag());
                        ui.painter().rect_filled(rect, Rounding::same(10.0), pal.surface_alt);

                        if resp.dragged() {
                            self.drag_offset_x += resp.drag_delta().x;
                        }
                        if resp.drag_stopped() {
                            if self.drag_offset_x > 90.0 {
                                swipe_keep = true;
                            } else if self.drag_offset_x < -90.0 {
                                swipe_trash = true;
                            }
                            self.drag_offset_x = 0.0;
                        }

                        if let Some(tex) = self.textures.get(&cand.id) {
                            let ts = tex.size_vec2();
                            let scale = (rect.width() / ts.x).min(rect.height() / ts.y);
                            let center = rect.center() + Vec2::new(self.drag_offset_x.clamp(-180.0, 180.0), 0.0);
                            let draw = Rect::from_center_size(center, ts * scale);
                            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                            ui.painter().with_clip_rect(rect).image(tex.id(), draw, uv, Color32::WHITE);
                        } else {
                            ui.put(rect, egui::Spinner::new());
                        }

                        // Live Swipe Stamp Overlay
                        if self.drag_offset_x > 25.0 {
                            let stamp = Rect::from_center_size(rect.center(), Vec2::new(150.0, 48.0));
                            ui.painter().rect(stamp, Rounding::same(10.0), Color32::from_rgba_unmultiplied(40, 167, 69, 220), Stroke::new(2.0_f32, Color32::WHITE));
                            ui.painter().text(stamp.center(), egui::Align2::CENTER_CENTER, "KEEP ->", egui::FontId::proportional(20.0), Color32::WHITE);
                        } else if self.drag_offset_x < -25.0 {
                            let stamp = Rect::from_center_size(rect.center(), Vec2::new(150.0, 48.0));
                            ui.painter().rect(stamp, Rounding::same(10.0), Color32::from_rgba_unmultiplied(229, 52, 43, 220), Stroke::new(2.0_f32, Color32::WHITE));
                            ui.painter().text(stamp.center(), egui::Align2::CENTER_CENTER, "<- TRASH", egui::FontId::proportional(20.0), Color32::WHITE);
                        }
                    });
                });

                ui.add_space(12.0);

                // Bottom Swipe Action Buttons + Group Strip
                ui.horizontal(|ui| {
                    let btn_w = 340.0_f32.min(ui.available_width());
                    ui.add_space(((ui.available_width() - btn_w) * 0.5).max(0.0));
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("<- Swipe Left: Trash").color(Color32::WHITE).strong())
                                .fill(pal.danger)
                                .rounding(Rounding::same(10.0)),
                        )
                        .clicked()
                    {
                        swipe_trash = true;
                    }
                    ui.add_space(16.0);
                    if ui
                        .add(
                            egui::Button::new(egui::RichText::new("Swipe Right: Keep ->").color(Color32::WHITE).strong())
                                .fill(pal.success)
                                .rounding(Rounding::same(10.0)),
                        )
                        .clicked()
                    {
                        swipe_keep = true;
                    }
                });

                ui.add_space(8.0);
                // Visual mini-strip of all photos in this duplicate group
                ui.horizontal(|ui| {
                    let strip_w = (grp.items.len() as f32) * 56.0;
                    ui.add_space(((ui.available_width() - strip_w) * 0.5).max(0.0));
                    for (idx, it) in grp.items.iter().enumerate() {
                        let (r, bresp) = ui.allocate_exact_size(Vec2::new(48.0, 40.0), Sense::click());
                        ui.painter().rect_filled(r, Rounding::same(6.0), pal.surface_alt);
                        if let Some(tex) = self.textures.get(&it.id) {
                            let uv = cover_uv(tex.size_vec2(), r.size(), 0.5);
                            egui::Image::new((tex.id(), r.shrink(1.0).size())).uv(uv).rounding(Rounding::same(5.0)).paint_at(ui, r.shrink(1.0));
                        }
                        if idx == 0 {
                            ui.painter().rect_stroke(r, Rounding::same(6.0), Stroke::new(2.0_f32, pal.success));
                        } else if idx == self.candidate_idx {
                            ui.painter().rect_stroke(r, Rounding::same(6.0), Stroke::new(2.0_f32, pal.accent));
                        }
                        if bresp.clicked() && idx > 0 {
                            self.candidate_idx = idx;
                            self.drag_offset_x = 0.0;
                        }
                    }
                });

                if swipe_keep {
                    self.kept_ids.insert(cand.id);
                    self.advance_candidate();
                } else if swipe_trash {
                    let trash_id = cand.id;
                    self.trashed_count += 1;
                    self.groups[self.group_idx].items.remove(self.candidate_idx);
                    if self.groups[self.group_idx].items.len() < 2 {
                        self.groups.remove(self.group_idx);
                        self.candidate_idx = 1;
                    } else if self.candidate_idx >= self.groups[self.group_idx].items.len() {
                        self.candidate_idx = self.groups[self.group_idx].items.len() - 1;
                    }
                    self.drag_offset_x = 0.0;
                    action = DuplicatesAction::TrashIds(vec![trash_id]);
                }
            });

        action
    }
}