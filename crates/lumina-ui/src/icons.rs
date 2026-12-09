use eframe::egui::{Color32, ColorImage, Context, Image, Rect, TextureHandle, TextureOptions, Ui, Vec2};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct IconAtlas {
    textures: HashMap<String, TextureHandle>,
}

impl IconAtlas {
    pub fn load(ctx: &Context) -> Self {
        let mut textures = HashMap::new();
        let mut dirs = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe.parent() {
                dirs.push(p.join("assets").join("icons"));
            }
        }
        dirs.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photo_Studio_Rust\assets\icons"));

        let Some(dir) = dirs.into_iter().find(|d| d.is_dir()) else {
            return Self { textures };
        };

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
        Self { textures }
    }

    pub fn get(&self, name: &str) -> Option<&TextureHandle> {
        self.textures.get(name)
    }

    pub fn paint(&self, ui: &Ui, name: &str, rect: Rect, tint: Color32) -> bool {
        if let Some(tex) = self.textures.get(name) {
            Image::new((tex.id(), rect.size())).tint(tint).paint_at(ui, rect);
            true
        } else {
            false
        }
    }

    pub fn inline_button(&self, ui: &mut Ui, icon_name: &str, label: &str, tint: Color32) -> eframe::egui::Response {
        if let Some(tex) = self.textures.get(icon_name) {
            let img = Image::new((tex.id(), Vec2::splat(15.0))).tint(tint);
            ui.add(eframe::egui::Button::image_and_text(img, label))
        } else {
            ui.button(label)
        }
    }
}

/// Computes aspect-fill ("object-fit: cover") UVs so NO photo or face is ever stretched!
/// `bias_y` = 0.5 centers vertically; 0.35 biases slightly upward for portrait face crops.
pub fn cover_uv(tex_size: Vec2, target_size: Vec2, bias_y: f32) -> Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || target_size.x <= 0.0 || target_size.y <= 0.0 {
        return Rect::from_min_max(eframe::egui::Pos2::ZERO, eframe::egui::Pos2::new(1.0, 1.0));
    }
    let tex_aspect = tex_size.x / tex_size.y;
    let dst_aspect = target_size.x / target_size.y;
    if tex_aspect > dst_aspect {
        let visible_w = dst_aspect / tex_aspect;
        let pad = (1.0 - visible_w) * 0.5;
        Rect::from_min_max(
            eframe::egui::Pos2::new(pad, 0.0),
            eframe::egui::Pos2::new(1.0 - pad, 1.0),
        )
    } else {
        let visible_h = tex_aspect / dst_aspect;
        let rem = 1.0 - visible_h;
        let top = (rem * bias_y.clamp(0.0, 1.0)).clamp(0.0, rem);
        Rect::from_min_max(
            eframe::egui::Pos2::new(0.0, top),
            eframe::egui::Pos2::new(1.0, top + visible_h),
        )
    }
}