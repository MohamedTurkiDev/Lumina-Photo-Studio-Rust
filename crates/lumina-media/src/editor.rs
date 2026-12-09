use crate::error::MediaResult;
use image::{imageops::FilterType, DynamicImage, RgbImage};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const COLOR_PRESETS: &[&str] = &[
    "None",
    "Vivid",
    "Warm Vintage",
    "Cool Cinema",
    "Matte Film",
    "Dramatic B&W",
];

/// 1:1 JSON parity with Python lumina/editing/photo_editor.py::EditRecipe.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct EditRecipe {
    pub rotate_90: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub straighten_deg: f32,
    pub aspect_preset: String,
    pub crop_box: Option<[f32; 4]>,
    pub resize_max_dim: u32,

    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub exposure: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub temperature: f32,
    pub tint: f32,
    pub sharpness: f32,
    pub vignette: f32,

    pub preset: String,
    pub black_and_white: bool,

    pub denoise: f32,
    pub restore: bool,
    pub portrait_blur: f32,
    pub remove_background: bool,
    pub face_enhance: bool,
    pub upscale_2x: bool,
    pub inpaint_rects: Vec<[f32; 4]>,
}

impl Default for EditRecipe {
    fn default() -> Self {
        Self {
            rotate_90: 0,
            flip_h: false,
            flip_v: false,
            straighten_deg: 0.0,
            aspect_preset: "Original / Free".into(),
            crop_box: None,
            resize_max_dim: 0,
            brightness: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            exposure: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            temperature: 0.0,
            tint: 0.0,
            sharpness: 0.0,
            vignette: 0.0,
            preset: "None".into(),
            black_and_white: false,
            denoise: 0.0,
            restore: false,
            portrait_blur: 0.0,
            remove_background: false,
            face_enhance: false,
            upscale_2x: false,
            inpaint_rects: Vec::new(),
        }
    }
}

impl EditRecipe {
    pub fn is_identity(&self) -> bool {
        *self == Self::default()
    }
}

pub fn render_edited_image(
    source_path: &Path,
    recipe: &EditRecipe,
    preview_max_dim: Option<u32>,
) -> MediaResult<DynamicImage> {
    let mut img = image::open(source_path)?;
    if let Some(max_d) = preview_max_dim {
        if img.width().max(img.height()) > max_d {
            img = img.resize(max_d, max_d, FilterType::Triangle);
        }
    }

    // 1. Geometry
    match recipe.rotate_90.rem_euclid(360) {
        90 => img = img.rotate90(),
        180 => img = img.rotate180(),
        270 => img = img.rotate270(),
        _ => {}
    }
    if recipe.flip_h {
        img = img.fliph();
    }
    if recipe.flip_v {
        img = img.flipv();
    }
    if let Some([x1, y1, x2, y2]) = recipe.crop_box {
        let (w, h) = (img.width() as f32, img.height() as f32);
        let cx = (x1.clamp(0.0, 1.0) * w) as u32;
        let cy = (y1.clamp(0.0, 1.0) * h) as u32;
        let cw = ((x2.clamp(0.0, 1.0) - x1.clamp(0.0, 1.0)).max(0.01) * w) as u32;
        let ch = ((y2.clamp(0.0, 1.0) - y1.clamp(0.0, 1.0)).max(0.01) * h) as u32;
        img = img.crop_imm(cx, cy, cw.min(img.width() - cx), ch.min(img.height() - cy));
    }

    // 2. Tone, Color & Presets in single pass over RGB pixels (fast, zero extra allocations)
    let mut rgb: RgbImage = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    let exp_mul = 2.0f32.powf(recipe.exposure);
    let bright_off = (recipe.brightness / 100.0) * 80.0;
    let contrast_mul = 1.0 + (recipe.contrast / 100.0);
    let mut sat_mul = 1.0 + (recipe.saturation / 100.0);
    let mut temp_shift = recipe.temperature * 0.6;
    let tint_shift = recipe.tint * 0.5;
    let mut bw = recipe.black_and_white;

    match recipe.preset.as_str() {
        "Vivid" => sat_mul *= 1.32,
        "Warm Vintage" => { temp_shift += 18.0; sat_mul *= 0.92; }
        "Cool Cinema" => { temp_shift -= 18.0; }
        "Matte Film" => { sat_mul *= 0.85; }
        "Dramatic B&W" => { bw = true; }
        _ => {}
    }

    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let max_r2 = (cx * cx + cy * cy).max(1.0);
    let vig_strength = (recipe.vignette / 100.0).clamp(0.0, 1.0) * 0.75;

    for (x, y, px) in rgb.enumerate_pixels_mut() {
        let mut r = (px[0] as f32) * exp_mul + bright_off + temp_shift;
        let mut g = (px[1] as f32) * exp_mul + bright_off + tint_shift;
        let mut b = (px[2] as f32) * exp_mul + bright_off - temp_shift;

        // Contrast around mid-gray
        r = (r - 128.0) * contrast_mul + 128.0;
        g = (g - 128.0) * contrast_mul + 128.0;
        b = (b - 128.0) * contrast_mul + 128.0;

        let luma = 0.299 * r + 0.587 * g + 0.114 * b;
        if bw {
            r = luma;
            g = luma;
            b = luma;
        } else if (sat_mul - 1.0).abs() > 1e-3 {
            r = luma + (r - luma) * sat_mul;
            g = luma + (g - luma) * sat_mul;
            b = luma + (b - luma) * sat_mul;
        }

        if vig_strength > 1e-3 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let falloff = 1.0 - vig_strength * ((dx * dx + dy * dy) / max_r2);
            r *= falloff;
            g *= falloff;
            b *= falloff;
        }

        px[0] = r.clamp(0.0, 255.0) as u8;
        px[1] = g.clamp(0.0, 255.0) as u8;
        px[2] = b.clamp(0.0, 255.0) as u8;
    }

    let mut out = DynamicImage::ImageRgb8(rgb);
    if recipe.sharpness > 1.0 {
        out = out.unsharpen(1.0 + recipe.sharpness / 50.0, 2);
    }
    if recipe.upscale_2x {
        out = out.resize_exact(out.width() * 2, out.height() * 2, FilterType::Lanczos3);
    } else if recipe.resize_max_dim > 0 && out.width().max(out.height()) > recipe.resize_max_dim {
        out = out.resize(recipe.resize_max_dim, recipe.resize_max_dim, FilterType::Lanczos3);
    }
    Ok(out)
}