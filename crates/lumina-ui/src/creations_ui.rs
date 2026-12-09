use crate::tokens::Palette;
use eframe::egui;
use lumina_db::MediaItem;
use lumina_media::{create_animated_gif, create_collage, create_highlight_video, ffmpeg_available};
use std::path::PathBuf;

pub struct CreationsState {
    pub cols: u32,
    pub gif_delay_ms: u32,
    pub highlight_sec: f32,
    pub status: String,
}

impl Default for CreationsState {
    fn default() -> Self {
        Self {
            cols: 2,
            gif_delay_ms: 450,
            highlight_sec: 2.5,
            status: String::new(),
        }
    }
}

impl CreationsState {
    pub fn show(&mut self, ui: &mut egui::Ui, photos: &[MediaItem], pal: Palette) {
        let available_photos: Vec<&MediaItem> = photos.iter().filter(|m| m.media_type == "photo").take(12).collect();
        ui.label(format!(
            "Using up to {} recent photos from your active view (FFmpeg bundled: {}).",
            available_photos.len(),
            if ffmpeg_available().is_some() { "Ready" } else { "Not Found" }
        ));
        ui.add_space(10.0);

        ui.group(|ui| {
            ui.strong("1. Photo Collage");
            ui.add(egui::Slider::new(&mut self.cols, 2..=4).text("Columns"));
            if ui.button("Export Collage (.jpg)...").clicked() {
                if let Some(dest) = rfd::FileDialog::new().set_file_name("lumina_collage.jpg").save_file() {
                    let paths: Vec<PathBuf> = available_photos.iter().take((self.cols * self.cols) as usize).map(|m| PathBuf::from(&m.file_path)).collect();
                    match create_collage(&paths, &dest, self.cols, 420, 12) {
                        Ok(_) => self.status = format!("Collage saved to {}", dest.display()),
                        Err(e) => self.status = format!("Collage error: {e}"),
                    }
                }
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.strong("2. Animated GIF");
            ui.add(egui::Slider::new(&mut self.gif_delay_ms, 150..=1500).text("Frame Delay (ms)"));
            if ui.button("Export Animated GIF (.gif)...").clicked() {
                if let Some(dest) = rfd::FileDialog::new().set_file_name("lumina_animation.gif").save_file() {
                    let paths: Vec<PathBuf> = available_photos.iter().take(8).map(|m| PathBuf::from(&m.file_path)).collect();
                    match create_animated_gif(&paths, &dest, 480, self.gif_delay_ms) {
                        Ok(_) => self.status = format!("Animated GIF saved to {}", dest.display()),
                        Err(e) => self.status = format!("GIF error: {e}"),
                    }
                }
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.strong("3. Highlight Video (FFmpeg MP4)");
            ui.add(egui::Slider::new(&mut self.highlight_sec, 1.0..=6.0).text("Seconds / Photo"));
            if ui.button("Export Highlight Video (.mp4)...").clicked() {
                if let Some(dest) = rfd::FileDialog::new().set_file_name("lumina_highlight.mp4").save_file() {
                    let paths: Vec<PathBuf> = available_photos.iter().take(12).map(|m| PathBuf::from(&m.file_path)).collect();
                    match create_highlight_video(&paths, &dest, self.highlight_sec) {
                        Ok(_) => self.status = format!("Highlight video saved to {}", dest.display()),
                        Err(e) => self.status = format!("Video error: {e}"),
                    }
                }
            }
        });

        if !self.status.is_empty() {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(&self.status).color(pal.accent));
        }
    }
}