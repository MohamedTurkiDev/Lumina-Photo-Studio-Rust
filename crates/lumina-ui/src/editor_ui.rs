use crate::tokens::Palette;
use eframe::egui::{self, Align, Color32, ColorImage, Context, Key, Layout, Pos2, Rect, TextureHandle, TextureOptions};
use lumina_db::MediaItem;
use lumina_media::{render_edited_image, EditRecipe, COLOR_PRESETS};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorTab {
    Adjust,
    Crop,
    Filters,
    Enhance,
}

pub enum EditorAction {
    None,
    Close,
    Saved { media_id: i64, recipe_json: Option<String> },
    Exported(String),
}

struct RenderJob {
    gen: u64,
    path: PathBuf,
    recipe: EditRecipe,
}

struct RenderOut {
    gen: u64,
    image: ColorImage,
}

pub struct PhotoEditorState {
    pub open: bool,
    pub media_id: i64,
    pub filename: String,
    pub source_path: PathBuf,
    pub recipe: EditRecipe,
    undo_stack: Vec<EditRecipe>,
    redo_stack: Vec<EditRecipe>,
    tab: EditorTab,
    show_original: bool,
    gen: u64,
    tx: Sender<RenderJob>,
    rx: Receiver<RenderOut>,
    preview_tex: Option<TextureHandle>,
    orig_tex: Option<TextureHandle>,
}

impl PhotoEditorState {
    pub fn new(ctx: Context) -> Self {
        let (tx, job_rx) = mpsc::channel::<RenderJob>();
        let (out_tx, rx) = mpsc::channel::<RenderOut>();
        let ctx_bg = ctx;

        thread::Builder::new()
            .name("lumina-editor-render".into())
            .spawn(move || {
                while let Ok(mut job) = job_rx.recv() {
                    while let Ok(newer) = job_rx.try_recv() {
                        job = newer;
                    }
                    if let Ok(img) = render_edited_image(&job.path, &job.recipe, Some(1400)) {
                        let rgb = img.to_rgb8();
                        let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
                        let _ = out_tx.send(RenderOut { gen: job.gen, image: ci });
                        ctx_bg.request_repaint();
                    }
                }
            })
            .expect("spawn editor renderer");

        Self {
            open: false,
            media_id: -1,
            filename: String::new(),
            source_path: PathBuf::new(),
            recipe: EditRecipe::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            tab: EditorTab::Adjust,
            show_original: false,
            gen: 0,
            tx,
            rx,
            preview_tex: None,
            orig_tex: None,
        }
    }

    pub fn open_for(&mut self, item: &MediaItem, existing_json: Option<String>, ctx: &Context) {
        self.open = true;
        self.media_id = item.id;
        self.filename = item.original_filename.clone();
        self.source_path = PathBuf::from(&item.file_path);
        self.recipe = existing_json
            .as_deref()
            .and_then(|j| serde_json::from_str::<EditRecipe>(j).ok())
            .unwrap_or_default();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.tab = EditorTab::Adjust;
        self.show_original = false;
        self.preview_tex = None;
        self.orig_tex = None;

        if let Ok(orig) = render_edited_image(&self.source_path, &EditRecipe::default(), Some(1400)) {
            let rgb = orig.to_rgb8();
            let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
            self.orig_tex = Some(ctx.load_texture("editor_orig", ci, TextureOptions::LINEAR));
        }
        self.queue_render();
    }

    fn queue_render(&mut self) {
        self.gen += 1;
        let _ = self.tx.send(RenderJob {
            gen: self.gen,
            path: self.source_path.clone(),
            recipe: self.recipe.clone(),
        });
    }

    fn push_undo(&mut self, prev: EditRecipe) {
        if self.undo_stack.len() >= 40 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(prev);
        self.redo_stack.clear();
    }

    pub fn poll(&mut self, ctx: &Context) {
        while let Ok(out) = self.rx.try_recv() {
            if out.gen == self.gen {
                self.preview_tex = Some(ctx.load_texture("editor_preview", out.image, TextureOptions::LINEAR));
            }
        }
    }

    pub fn show(&mut self, ctx: &Context, pal: Palette) -> EditorAction {
        if !self.open {
            return EditorAction::None;
        }
        self.poll(ctx);
        let mut action = EditorAction::None;

        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                self.open = false;
                action = EditorAction::Close;
            }
        });

        // Top Toolbar
        egui::TopBottomPanel::top("editor_top")
            .exact_height(52.0)
            .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(14.0, 8.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    if ui.button("Cancel (Esc)").clicked() {
                        self.open = false;
                        action = EditorAction::Close;
                    }
                    ui.add_space(8.0);
                    ui.strong(format!("Edit: {}", self.filename));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Save Edits").clicked() {
                            let json = if self.recipe.is_identity() {
                                None
                            } else {
                                serde_json::to_string(&self.recipe).ok()
                            };
                            self.open = false;
                            action = EditorAction::Saved {
                                media_id: self.media_id,
                                recipe_json: json,
                            };
                        }
                        if ui.button("Export Copy...").clicked() {
                            let default_name = format!("edited_{}", self.filename);
                            if let Some(dest) = rfd::FileDialog::new().set_file_name(&default_name).save_file() {
                                if let Ok(img) = render_edited_image(&self.source_path, &self.recipe, None) {
                                    if img.to_rgb8().save(&dest).is_ok() {
                                        action = EditorAction::Exported(dest.display().to_string());
                                    }
                                }
                            }
                        }
                        ui.separator();
                        if ui.selectable_label(self.show_original, "Before (Original)").clicked() {
                            self.show_original = !self.show_original;
                        }
                        if ui.add_enabled(!self.redo_stack.is_empty(), egui::Button::new("Redo")).clicked() {
                            if let Some(next) = self.redo_stack.pop() {
                                self.undo_stack.push(self.recipe.clone());
                                self.recipe = next;
                                self.queue_render();
                            }
                        }
                        if ui.add_enabled(!self.undo_stack.is_empty(), egui::Button::new("Undo")).clicked() {
                            if let Some(prev) = self.undo_stack.pop() {
                                self.redo_stack.push(self.recipe.clone());
                                self.recipe = prev;
                                self.queue_render();
                            }
                        }
                    });
                });
            });

        // Right Tool Panel
        egui::SidePanel::right("editor_tools")
            .exact_width(310.0)
            .frame(egui::Frame::none().fill(pal.surface).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (t, lbl) in [
                        (EditorTab::Adjust, "Adjust"),
                        (EditorTab::Crop, "Crop"),
                        (EditorTab::Filters, "Filters"),
                        (EditorTab::Enhance, "Enhance"),
                    ] {
                        if ui.selectable_label(self.tab == t, lbl).clicked() {
                            self.tab = t;
                        }
                    }
                });
                ui.separator();

                let before = self.recipe.clone();
                let mut changed = false;

                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    EditorTab::Adjust => {
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.exposure, -2.0..=2.0).text("Exposure")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.brightness, -100.0..=100.0).text("Brightness")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.contrast, -100.0..=100.0).text("Contrast")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.saturation, -100.0..=100.0).text("Saturation")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.temperature, -100.0..=100.0).text("Temperature")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.tint, -100.0..=100.0).text("Tint")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.sharpness, 0.0..=100.0).text("Sharpness")).changed();
                        changed |= ui.add(egui::Slider::new(&mut self.recipe.vignette, 0.0..=100.0).text("Vignette")).changed();
                    }
                    EditorTab::Crop => {
                        ui.horizontal(|ui| {
                            if ui.button("Rotate -90°").clicked() {
                                self.recipe.rotate_90 = (self.recipe.rotate_90 - 90).rem_euclid(360);
                                changed = true;
                            }
                            if ui.button("Rotate +90°").clicked() {
                                self.recipe.rotate_90 = (self.recipe.rotate_90 + 90).rem_euclid(360);
                                changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut self.recipe.flip_h, "Flip Horizontal").changed() {
                                changed = true;
                            }
                            if ui.checkbox(&mut self.recipe.flip_v, "Flip Vertical").changed() {
                                changed = true;
                            }
                        });
                        ui.add_space(8.0);
                        ui.label("Quick Center Crop:");
                        for (lbl, box_opt) in [
                            ("Original / Full", None),
                            ("Center 80%", Some([0.10, 0.10, 0.90, 0.90])),
                            ("Center 60%", Some([0.20, 0.20, 0.80, 0.80])),
                            ("Widescreen Crop", Some([0.0, 0.15, 1.0, 0.85])),
                        ] {
                            if ui.selectable_label(self.recipe.crop_box == box_opt, lbl).clicked() {
                                self.recipe.crop_box = box_opt;
                                changed = true;
                            }
                        }
                    }
                    EditorTab::Filters => {
                        for &preset in COLOR_PRESETS {
                            if ui.selectable_label(self.recipe.preset == preset, preset).clicked() {
                                self.recipe.preset = preset.to_string();
                                changed = true;
                            }
                        }
                        ui.add_space(8.0);
                        if ui.checkbox(&mut self.recipe.black_and_white, "Black & White").changed() {
                            changed = true;
                        }
                    }
                    EditorTab::Enhance => {
                        if ui.checkbox(&mut self.recipe.upscale_2x, "2x Lanczos Upscale").changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut self.recipe.restore, "Auto Contrast Restore").changed() {
                            changed = true;
                        }
                    }
                });

                ui.add_space(12.0);
                ui.separator();
                if ui.button("Reset All Adjustments").clicked() && !self.recipe.is_identity() {
                    self.recipe = EditRecipe::default();
                    changed = true;
                }

                if changed {
                    self.push_undo(before);
                    self.queue_render();
                }
            });

        // Center Live Canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.window).inner_margin(16.0))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let tex_opt = if self.show_original {
                    self.orig_tex.as_ref()
                } else {
                    self.preview_tex.as_ref().or(self.orig_tex.as_ref())
                };
                if let Some(tex) = tex_opt {
                    let ts = tex.size_vec2();
                    let scale = (rect.width() / ts.x).min(rect.height() / ts.y);
                    let draw_rect = Rect::from_center_size(rect.center(), ts * scale);
                    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                    ui.painter().image(tex.id(), draw_rect, uv, Color32::WHITE);
                } else {
                    ui.centered_and_justified(|ui| ui.spinner());
                }
            });

        action
    }
}