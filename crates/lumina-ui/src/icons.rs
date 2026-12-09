use crate::tokens::Palette;
use eframe::egui::{self, Color32, ColorImage, Context, Image, Pos2, Rect, Rounding, Stroke, TextureHandle, TextureOptions, Ui, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct IconAtlas {
    textures: HashMap<String, TextureHandle>,
    pub app_logo: Option<TextureHandle>,
}

impl IconAtlas {
    pub fn load(ctx: &Context) -> Self {
        let mut textures = HashMap::new();
        let mut base_dirs = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe.parent() {
                base_dirs.push(p.join("assets"));
            }
        }
        base_dirs.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photo_Studio_Rust\assets"));

        let mut app_logo = None;
        for base in &base_dirs {
            let logo_p = base.join("lumina_icon.png");
            if logo_p.is_file() {
                if let Ok(img) = image::open(&logo_p) {
                    let rgba = img.resize_exact(64, 64, image::imageops::FilterType::Triangle).to_rgba8();
                    let ci = ColorImage::from_rgba_unmultiplied(
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                    );
                    app_logo = Some(ctx.load_texture("lumina_app_logo", ci, TextureOptions::LINEAR));
                    break;
                }
            }
        }

        if let Some(dir) = base_dirs.into_iter().map(|b| b.join("icons")).find(|d| d.is_dir()) {
            if let Ok(entries) = std::fs::read_dir(dir) {
                for ent in entries.flatten() {
                    let path = ent.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("png") {
                        continue;
                    }
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
                    if let Ok(img) = image::open(&path) {
                        let rgba = img.to_rgba8();
                        let ci = ColorImage::from_rgba_unmultiplied(
                            [rgba.width() as usize, rgba.height() as usize],
                            rgba.as_raw(),
                        );
                        let tex = ctx.load_texture(format!("ico_{stem}"), ci, TextureOptions::LINEAR);
                        textures.insert(stem.to_string(), tex);
                    }
                }
            }
        }
        Self { textures, app_logo }
    }

    pub fn paint(&self, ui: &Ui, name: &str, rect: Rect, tint: Color32) -> bool {
        if let Some(tex) = self.textures.get(name) {
            Image::new((tex.id(), rect.size())).tint(tint).paint_at(ui, rect);
            true
        } else {
            false
        }
    }

    pub fn icon_btn(&self, ui: &mut Ui, icon_name: &str, fallback: &str, tint: Color32) -> egui::Response {
        if let Some(tex) = self.textures.get(icon_name) {
            let img = Image::new((tex.id(), Vec2::splat(15.0))).tint(tint);
            ui.add(egui::Button::image(img).rounding(Rounding::same(8.0)))
        } else {
            ui.add(egui::Button::new(egui::RichText::new(fallback).color(tint)).rounding(Rounding::same(8.0)))
        }
    }

    pub fn icon_text_btn(&self, ui: &mut Ui, icon_name: &str, label: &str, tint: Color32) -> egui::Response {
        let txt = egui::RichText::new(label).color(tint);
        if let Some(tex) = self.textures.get(icon_name) {
            let img = Image::new((tex.id(), Vec2::splat(15.0))).tint(tint);
            ui.add(egui::Button::image_and_text(img, txt).rounding(Rounding::same(9.0)))
        } else {
            ui.add(egui::Button::new(txt).rounding(Rounding::same(9.0)))
        }
    }

    pub fn primary_icon_btn(&self, ui: &mut Ui, icon_name: &str, label: &str, pal: Palette) -> egui::Response {
        let rich = egui::RichText::new(label).color(Color32::WHITE).strong();
        if let Some(tex) = self.textures.get(icon_name) {
            let img = Image::new((tex.id(), Vec2::splat(15.0))).tint(Color32::WHITE);
            ui.add(
                egui::Button::image_and_text(img, rich)
                    .fill(pal.accent)
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(9.0)),
            )
        } else {
            ui.add(
                egui::Button::new(rich)
                    .fill(pal.accent)
                    .stroke(Stroke::NONE)
                    .rounding(Rounding::same(9.0)),
            )
        }
    }
}

pub fn cover_uv(tex_size: Vec2, target_size: Vec2, bias_y: f32) -> Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || target_size.x <= 0.0 || target_size.y <= 0.0 {
        return Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    }
    let tex_aspect = tex_size.x / tex_size.y;
    let dst_aspect = target_size.x / target_size.y;
    if tex_aspect > dst_aspect {
        let visible_w = dst_aspect / tex_aspect;
        let pad = (1.0 - visible_w) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let visible_h = tex_aspect / dst_aspect;
        let rem = 1.0 - visible_h;
        let top = (rem * bias_y.clamp(0.0, 1.0)).clamp(0.0, rem);
        Rect::from_min_max(Pos2::new(0.0, top), Pos2::new(1.0, top + visible_h))
    }
}