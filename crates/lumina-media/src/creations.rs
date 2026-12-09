use crate::error::{MediaError, MediaResult};
use crate::video_editor::ffmpeg_available;
use image::codecs::gif::{GifEncoder, Repeat};
use image::{imageops::FilterType, Delay, DynamicImage, Frame, GenericImage, Rgb, RgbImage};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

fn fit_cover(img: &DynamicImage, tw: u32, th: u32) -> RgbImage {
    let (w, h) = (img.width().max(1) as f32, img.height().max(1) as f32);
    let scale = (tw as f32 / w).max(th as f32 / h);
    let nw = ((w * scale).round() as u32).max(tw);
    let nh = ((h * scale).round() as u32).max(th);
    let resized = img.resize_exact(nw, nh, FilterType::Triangle);
    let x = (nw - tw) / 2;
    let y = (nh - th) / 2;
    resized.crop_imm(x, y, tw, th).to_rgb8()
}

pub fn create_collage(paths: &[PathBuf], output: &Path, cols: u32, cell_px: u32, gap: u32) -> MediaResult<()> {
    if paths.is_empty() {
        return Err(MediaError::Unsupported("Select at least 1 photo for a collage".into()));
    }
    let cols = cols.clamp(1, 4);
    let rows = ((paths.len() as u32) + cols - 1) / cols;
    let canvas_w = cols * cell_px + (cols + 1) * gap;
    let canvas_h = rows * cell_px + (rows + 1) * gap;

    let mut canvas = RgbImage::from_pixel(canvas_w, canvas_h, Rgb([20, 20, 24]));
    for (i, p) in paths.iter().enumerate() {
        let Ok(img) = image::open(p) else { continue };
        let tile = fit_cover(&img, cell_px, cell_px);
        let r = (i as u32) / cols;
        let c = (i as u32) % cols;
        let ox = gap + c * (cell_px + gap);
        let oy = gap + r * (cell_px + gap);
        let _ = canvas.copy_from(&tile, ox, oy);
    }
    canvas.save(output)?;
    Ok(())
}

pub fn create_animated_gif(paths: &[PathBuf], output: &Path, max_dim: u32, delay_ms: u32) -> MediaResult<()> {
    if paths.is_empty() {
        return Err(MediaError::Unsupported("Select at least 1 photo for a GIF".into()));
    }
    let file = File::create(output)?;
    let mut enc = GifEncoder::new(file);
    enc.set_repeat(Repeat::Infinite)?;
    let delay = Delay::from_numer_denom_ms(delay_ms.max(80), 1);

    for p in paths {
        let Ok(img) = image::open(p) else { continue };
        let tile = fit_cover(&img, max_dim, max_dim);
        let rgba = DynamicImage::ImageRgb8(tile).to_rgba8();
        enc.encode_frame(Frame::from_parts(rgba, 0, 0, delay))?;
    }
    Ok(())
}

pub fn create_highlight_video(paths: &[PathBuf], output_mp4: &Path, sec_per_photo: f32) -> MediaResult<()> {
    if paths.is_empty() {
        return Err(MediaError::Unsupported("Select at least 1 photo for a highlight video".into()));
    }
    let ffmpeg = ffmpeg_available().ok_or_else(|| MediaError::Unsupported("ffmpeg.exe not found".into()))?;
    let list_path = std::env::temp_dir().join("lumina_highlight_concat.txt");
    let mut body = String::new();
    let dur = sec_per_photo.clamp(1.0, 10.0);
    for p in paths {
        let escaped = p.display().to_string().replace('\\', "/").replace('\'', "'\\''");
        body.push_str(&format!("file '{escaped}'\nduration {dur:.2}\n"));
    }
    if let Some(last) = paths.last() {
        let escaped = last.display().to_string().replace('\\', "/").replace('\'', "'\\''");
        body.push_str(&format!("file '{escaped}'\n"));
    }
    std::fs::write(&list_path, body)?;

    let mut cmd = Command::new(&ffmpeg);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    let status = cmd
        .args([
            "-y", "-f", "concat", "-safe", "0", "-i",
        ])
        .arg(&list_path)
        .args([
            "-vf", "scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2,format=yuv420p",
            "-c:v", "libx264", "-preset", "veryfast", "-r", "30",
        ])
        .arg(output_mp4)
        .status()?;
    let _ = std::fs::remove_file(&list_path);
    if !status.success() {
        return Err(MediaError::Unsupported("FFmpeg highlight export failed".into()));
    }
    Ok(())
}