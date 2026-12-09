use crate::tokens::{apple_card, primary_button, Palette};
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
    pub fn show(&mut self, ui: &mut egui::Ui, photos: &[MediaItem], from_selection: bool, pal: Palette) {
        let available_photos: Vec<&MediaItem> = photos.iter().filter(|m| m.media_type == "photo").take(12).collect();
        let src_desc = if from_selection {
            format!("Using {} selected photo(s)", available_photos.len())
        } else {
            format!("Using {} recent photos (tip: select specific photos in Photos first)", available_photos.len())
        };
        ui.label(egui::RichText::new(format!("{src_desc}  |  FFmpeg: {}", if ffmpeg_available().is_some() { "Ready" } else { "Not Found" })).color(pal.text_secondary));
        ui.add_space(14.0);

        ui.columns(3, |cols| {
            // Card 1: Photo Collage
            apple_card(pal).show(&mut cols[0], |ui| {
                ui.label(egui::RichText::new("Photo Collage").size(17.0).strong());
                ui.label(egui::RichText::new("Arrange photos into a crisp, evenly-spaced Apple grid.").small().color(pal.text_secondary));
                ui.add_space(12.0);
                ui.add(egui::Slider::new(&mut self.cols, 2..=4).text("Columns"));
                ui.add_space(14.0);
                if primary_button(ui, "Export Collage (.jpg)...", pal).clicked() {
                    if let Some(dest) = rfd::FileDialog::new().set_file_name("lumina_collage.jpg").save_file() {
                        let paths: Vec<PathBuf> = available_photos.iter().take((self.cols * self.cols) as usize).map(|m| PathBuf::from(&m.file_path)).collect();
                        match create_collage(&paths, &dest, self.cols, 420, 12) {
                            Ok(_) => self.status = format!("Collage saved to {}", dest.display()),
                            Err(e) => self.status = format!("Collage error: {e}"),
                        }
                    }
                }
            });

            // Card 2: Animated GIF
            apple_card(pal).show(&mut cols[1], |ui| {
                ui.label(egui::RichText::new("Animated GIF").size(17.0).strong());
                ui.label(egui::RichText::new("Turn a burst or favorite sequence into a looping GIF.").small().color(pal.text_secondary));
                ui.add_space(12.0);
                ui.add(egui::Slider::new(&mut self.gif_delay_ms, 150..=1500).text("Delay (ms)"));
                ui.add_space(14.0);
                if primary_button(ui, "Export Animated GIF...", pal).clicked() {
                    if let Some(dest) = rfd::FileDialog::new().set_file_name("lumina_animation.gif").save_file() {
                        let paths: Vec<PathBuf> = available_photos.iter().take(8).map(|m| PathBuf::from(&m.file_path)).collect();
                        match create_animated_gif(&paths, &dest, 480, self.gif_delay_ms) {
                            Ok(_) => self.status = format!("Animated GIF saved to {}", dest.display()),
                            Err(e) => self.status = format!("GIF error: {e}"),
                        }
                    }
                }
            });

            // Card 3: Highlight Video
            apple_card(pal).show(&mut cols[2], |ui| {
                ui.label(egui::RichText::new("Highlight Video").size(17.0).strong());
                ui.label(egui::RichText::new("Render a 720p H.264 slideshow movie using FFmpeg.").small().color(pal.text_secondary));
                ui.add_space(12.0);
                ui.add(egui::Slider::new(&mut self.highlight_sec, 1.0..=6.0).text("Sec / Photo"));
                ui.add_space(14.0);
                if primary_button(ui, "Export Highlight (.mp4)...", pal).clicked() {
                    if let Some(dest) = rfd::FileDialog::new().set_file_name("lumina_highlight.mp4").save_file() {
                        let paths: Vec<PathBuf> = available_photos.iter().take(12).map(|m| PathBuf::from(&m.file_path)).collect();
                        match create_highlight_video(&paths, &dest, self.highlight_sec) {
                            Ok(_) => self.status = format!("Highlight video saved to {}", dest.display()),
                            Err(e) => self.status = format!("Video error: {e}"),
                        }
                    }
                }
            });
        });

        if !self.status.is_empty() {
            ui.add_space(14.0);
            ui.label(egui::RichText::new(&self.status).color(pal.accent));
        }
    }
}