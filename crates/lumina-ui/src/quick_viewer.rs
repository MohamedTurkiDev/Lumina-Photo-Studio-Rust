use crate::i18n::{tr, Lang};
use crate::icons::{cover_uv, IconAtlas};
use crate::tokens::{apply_palette, load_native_windows_font, primary_button, Palette, DARK, LIGHT};
use crate::video_player::{format_mmss, InlineVideoPlayer};
use eframe::egui::{self, Align, Color32, ColorImage, Key, Layout, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Vec2, ViewportCommand};
use lumina_core::{open_external_url, reveal_in_explorer, set_as_desktop_wallpaper, ConfigManager};
use lumina_media::apply_exif_orientation;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

pub fn is_video_ext(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v")
    )
}

pub fn is_supported_media_ext(path: &Path) -> bool {
    is_video_ext(path) || matches!(
        path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif" | "tif" | "tiff")
    )
}

/// Minimal zero-dependency JPEG EXIF orientation reader (returns 1..=8).
pub fn read_jpeg_exif_orientation(path: &Path) -> i32 {
    let Ok(data) = std::fs::read(path) else { return 1; };
    if data.len() < 12 || data[0] != 0xFF || data[1] != 0xD8 {
        return 1;
    }
    let mut pos = 2usize;
    while pos + 4 < data.len() {
        if data[pos] != 0xFF { break; }
        let marker = data[pos + 1];
        let seg_len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
        if seg_len < 2 || pos + 2 + seg_len > data.len() { break; }
        if marker == 0xE1 && seg_len > 14 && &data[pos + 4..pos + 10] == b"Exif\0\0" {
            let tiff = pos + 10;
            if tiff + 8 >= data.len() { break; }
            let le = &data[tiff..tiff + 2] == b"II";
            let u16_at = |o: usize| -> u16 {
                if le { u16::from_le_bytes([data[o], data[o + 1]]) } else { u16::from_be_bytes([data[o], data[o + 1]]) }
            };
            let u32_at = |o: usize| -> u32 {
                if le {
                    u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
                } else {
                    u32::from_be_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]])
                }
            };
            let ifd0 = tiff + (u32_at(tiff + 4) as usize);
            if ifd0 + 2 <= data.len() {
                let entries = u16_at(ifd0) as usize;
                for i in 0..entries {
                    let e = ifd0 + 2 + i * 12;
                    if e + 12 > data.len() { break; }
                    if u16_at(e) == 0x0112 {
                        return u16_at(e + 8) as i32;
                    }
                }
            }
            break;
        }
        pos += 2 + seg_len;
    }
    1
}

struct LoadReq {
    index: usize,
    path: PathBuf,
    max_dim: u32,
}

struct LoadRes {
    index: usize,
    is_thumb: bool,
    image: ColorImage,
}

pub struct QuickViewerApp {
    cfg: Option<ConfigManager>,
    icons: IconAtlas,
    dark_mode: bool,
    lang: Lang,
    files: Vec<PathBuf>,
    index: usize,
    fullscreen: bool,
    fill_mode: bool,
    diaporama: bool,
    interval_sec: u32,
    last_tick: Instant,
    last_move: Instant,
    last_pointer: Option<Pos2>,
    zoom: f32,
    pan: Vec2,
    last_pill_w: f32,
    tx: Sender<LoadReq>,
    rx: Receiver<LoadRes>,
    full_tex: Option<(usize, TextureHandle)>,
    full_in_flight: Option<usize>,
    thumbs: HashMap<usize, TextureHandle>,
    thumbs_in_flight: HashSet<usize>,
    video: InlineVideoPlayer,
    toast: Option<(String, Instant)>,
}

impl QuickViewerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_file: PathBuf) -> Self {
        load_native_windows_font(&cc.egui_ctx);
        let cfg = ConfigManager::new(None).ok();
        let dark_mode = cfg.as_ref().map(|c| c.config.theme != "light").unwrap_or(true);
        let lang = cfg.as_ref().map(|c| Lang::from_code(&c.config.language)).unwrap_or(Lang::En);
        lang.activate();
        let interval_sec = cfg.as_ref().map(|c| c.config.slideshow_interval_sec).unwrap_or(5);
        apply_palette(&cc.egui_ctx, if dark_mode { DARK } else { LIGHT });

        let mut files = Vec::new();
        if let Some(parent) = initial_file.parent() {
            if let Ok(rd) = std::fs::read_dir(parent) {
                for ent in rd.flatten() {
                    let p = ent.path();
                    if p.is_file() && is_supported_media_ext(&p) {
                        files.push(p);
                    }
                }
            }
        }
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        let index = files
            .iter()
            .position(|p| p == &initial_file)
            .unwrap_or_else(|| {
                files.insert(0, initial_file.clone());
                0
            });

        let (tx, req_rx) = mpsc::channel::<LoadReq>();
        let (res_tx, rx) = mpsc::channel::<LoadRes>();
        let ctx_bg = cc.egui_ctx.clone();
        thread::Builder::new()
            .name("lumina-quick-loader".into())
            .spawn(move || {
                while let Ok(req) = req_rx.recv() {
                    if is_video_ext(&req.path) {
                        continue;
                    }
                    if let Ok(img) = image::open(&req.path) {
                        let ori = read_jpeg_exif_orientation(&req.path);
                        let img = apply_exif_orientation(img, ori);
                        let scaled = if img.width().max(img.height()) > req.max_dim {
                            img.resize(req.max_dim, req.max_dim, image::imageops::FilterType::Triangle)
                        } else {
                            img
                        };
                        let rgb = scaled.to_rgb8();
                        let ci = ColorImage::from_rgb([rgb.width() as usize, rgb.height() as usize], rgb.as_raw());
                        let _ = res_tx.send(LoadRes {
                            index: req.index,
                            is_thumb: req.max_dim <= 200,
                            image: ci,
                        });
                        ctx_bg.request_repaint();
                    }
                }
            })
            .ok();

        let now = Instant::now();
        Self {
            cfg,
            icons: IconAtlas::load(&cc.egui_ctx),
            dark_mode,
            lang,
            files,
            index,
            fullscreen: false,
            fill_mode: false,
            diaporama: false,
            interval_sec: if matches!(interval_sec, 3 | 5 | 8) { interval_sec } else { 5 },
            last_tick: now,
            last_move: now,
            last_pointer: None,
            zoom: 1.0,
            pan: Vec2::ZERO,
            last_pill_w: 440.0,
            tx,
            rx,
            full_tex: None,
            full_in_flight: None,
            thumbs: HashMap::new(),
            thumbs_in_flight: HashSet::new(),
            video: InlineVideoPlayer::default(),
            toast: None,
        }
    }

    fn set_fullscreen(&mut self, on: bool, ctx: &egui::Context) {
        if self.fullscreen != on {
            self.fullscreen = on;
            self.zoom = 1.0;
            self.pan = Vec2::ZERO;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
        }
    }

    fn open_full_library(&mut self, ctx: &egui::Context) {
        self.video.stop();
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn request_active(&mut self, ctx: &egui::Context) {
        let Some(p) = self.files.get(self.index).cloned() else { return; };
        if is_video_ext(&p) {
            self.video.ensure_loaded(&p, ctx);
            return;
        }
        self.video.stop();
        let already = self.full_tex.as_ref().map(|(i, _)| *i == self.index).unwrap_or(false);
        if !already && self.full_in_flight != Some(self.index) {
            self.full_in_flight = Some(self.index);
            let _ = self.tx.send(LoadReq { index: self.index, path: p, max_dim: 2560 });
        }
    }
}

impl eframe::App for QuickViewerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let pal: Palette = if self.dark_mode { DARK } else { LIGHT };
        self.lang.activate();

        while let Ok(res) = self.rx.try_recv() {
            if res.is_thumb {
                self.thumbs_in_flight.remove(&res.index);
                let tex = ctx.load_texture(format!("qth_{}", res.index), res.image, TextureOptions::LINEAR);
                self.thumbs.insert(res.index, tex);
            } else {
                if self.full_in_flight == Some(res.index) {
                    self.full_in_flight = None;
                }
                let tex = ctx.load_texture(format!("qfull_{}", res.index), res.image, TextureOptions::LINEAR);
                self.full_tex = Some((res.index, tex));
            }
        }

        self.request_active(ctx);
        let cur_path = self.files.get(self.index).cloned().unwrap_or_default();
        let is_vid = is_video_ext(&cur_path);
        if is_vid {
            self.video.poll(ctx);
        }

        if self.diaporama && !is_vid && self.files.len() > 1 {
            if self.last_tick.elapsed() >= Duration::from_secs(u64::from(self.interval_sec)) {
                self.index = (self.index + 1) % self.files.len();
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.last_tick = Instant::now();
            }
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let pointer = ctx.input(|i| i.pointer.hover_pos());
        if pointer != self.last_pointer && pointer.is_some() {
            self.last_pointer = pointer;
            self.last_move = Instant::now();
        }

        let mut req_fs: Option<bool> = None;
        let mut req_close = false;
        let mut toggle_vid = false;
        ctx.input(|i| {
            if i.key_pressed(Key::ArrowRight) && self.files.len() > 1 {
                self.index = (self.index + 1) % self.files.len();
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.last_tick = Instant::now();
            } else if i.key_pressed(Key::ArrowLeft) && self.files.len() > 1 {
                self.index = (self.index + self.files.len() - 1) % self.files.len();
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.last_tick = Instant::now();
            } else if i.key_pressed(Key::Escape) {
                if self.diaporama { self.diaporama = false; }
                if self.fullscreen { req_fs = Some(false); } else { req_close = true; }
            } else if i.key_pressed(Key::F11) || (i.key_pressed(Key::F) && !i.modifiers.ctrl) {
                req_fs = Some(!self.fullscreen);
            } else if i.key_pressed(Key::Space) && is_vid {
                toggle_vid = true;
            } else if i.key_pressed(Key::F5) || (i.key_pressed(Key::Space) && !is_vid) {
                self.diaporama = !self.diaporama;
                self.last_tick = Instant::now();
                if self.diaporama && !self.fullscreen { req_fs = Some(true); }
            } else if i.key_pressed(Key::M) {
                self.fill_mode = !self.fill_mode;
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
            } else if i.key_pressed(Key::Num0) {
                self.zoom = 1.0;
                self.pan = Vec2::ZERO;
                self.fill_mode = false;
            }
        });
        if let Some(on) = req_fs { self.set_fullscreen(on, ctx); }
        if toggle_vid { self.video.toggle_play(ctx); }
        if req_close {
            self.video.stop();
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }

        let fname = cur_path.file_name().and_then(|s| s.to_str()).unwrap_or("Lumina");
        let total = self.files.len();

        if !self.fullscreen {
            egui::TopBottomPanel::top("qview_top")
                .exact_height(52.0)
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        if self.icons.primary_icon_btn(ui, "photos", tr("Open Library"), pal).clicked() {
                            self.open_full_library(ctx);
                        }
                        ui.add_space(10.0);
                        ui.strong(fname);
                        ui.label(egui::RichText::new(format!("{} / {}", self.index + 1, total)).color(pal.text_secondary));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if self.icons.icon_btn(ui, if self.dark_mode { "sun" } else { "moon" }, "T", pal.text).clicked() {
                                self.dark_mode = !self.dark_mode;
                                apply_palette(ctx, if self.dark_mode { DARK } else { LIGHT });
                            }
                            let ll = if self.lang == Lang::Fr { "FR" } else { "EN" };
                            if ui.button(egui::RichText::new(ll).strong()).clicked() {
                                self.lang = self.lang.toggle();
                                if let Some(cfg) = &mut self.cfg {
                                    cfg.config.language = self.lang.code().into();
                                    let _ = cfg.save();
                                }
                            }
                            if !is_vid && ui.button(tr("Set as Wallpaper")).clicked() {
                                let _ = set_as_desktop_wallpaper(&cur_path);
                                self.toast = Some(("Wallpaper updated".into(), Instant::now()));
                            }
                            if ui.button(tr("Reveal in Explorer")).clicked() {
                                let _ = reveal_in_explorer(&cur_path);
                            }
                        });
                    });
                });

            egui::TopBottomPanel::bottom("qview_bottom")
                .exact_height(if is_vid { 142.0 } else { 104.0 })
                .frame(egui::Frame::none().fill(pal.sidebar).inner_margin(egui::Margin::symmetric(16.0, 6.0)))
                .show(ctx, |ui| {
                    if is_vid {
                        ui.horizontal(|ui| {
                            let (ico, lbl) = if self.video.playing { ("pause", tr("Pause")) } else { ("play", tr("Play")) };
                            if self.icons.icon_text_btn(ui, ico, lbl, pal.text).clicked() {
                                self.video.toggle_play(ctx);
                            }
                            let dur = self.video.duration_sec.max(1.0);
                            let mut pos = self.video.position_sec.clamp(0.0, dur);
                            ui.label(egui::RichText::new(format_mmss(pos)).small().color(pal.text_secondary));
                            let sresp = ui.add(egui::Slider::new(&mut pos, 0.0..=dur).show_value(false));
                            if sresp.drag_stopped() || (sresp.changed() && !sresp.dragged()) {
                                self.video.seek_to(pos, ctx);
                            }
                            ui.label(egui::RichText::new(format_mmss(dur)).small().color(pal.text_secondary));
                            if ui.button(if self.video.muted { tr("Unmute") } else { tr("Mute") }).clicked() {
                                self.video.toggle_mute();
                            }
                            if ui.button(tr("External Player")).clicked() {
                                open_external_url(&cur_path.to_string_lossy());
                            }
                        });
                        ui.add_space(4.0);
                    }

                    let pill_w = self.last_pill_w.min(ui.available_width());
                    let pad = ((ui.available_width() - pill_w) * 0.5).max(0.0);
                    ui.horizontal(|ui| {
                        ui.add_space(pad);
                        let presp = egui::Frame::none()
                            .fill(pal.surface)
                            .stroke(Stroke::new(1.0_f32, pal.separator))
                            .rounding(Rounding::same(18.0))
                            .inner_margin(egui::Margin::symmetric(14.0, 5.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if self.icons.icon_btn(ui, "chevron_left", "<", pal.text).clicked() && total > 1 {
                                        self.index = (self.index + total - 1) % total;
                                    }
                                    if self.icons.icon_btn(ui, "chevron_right", ">", pal.text).clicked() && total > 1 {
                                        self.index = (self.index + 1) % total;
                                    }
                                    ui.separator();
                                    let (s_ico, s_txt) = if self.diaporama { ("pause", tr("Pause")) } else { ("play", tr("Diaporama")) };
                                    if self.icons.icon_text_btn(ui, s_ico, s_txt, pal.text).clicked() {
                                        self.diaporama = !self.diaporama;
                                        self.last_tick = Instant::now();
                                    }
                                    ui.separator();
                                    if self.icons.icon_btn(ui, "zoom_out", "-", pal.text).clicked() { self.zoom = (self.zoom / 1.25).max(1.0); }
                                    if self.icons.icon_btn(ui, "zoom_in", "+", pal.text).clicked() { self.zoom = (self.zoom * 1.25).min(8.0); }
                                    if ui.button(tr("Fit")).clicked() { self.zoom = 1.0; self.pan = Vec2::ZERO; self.fill_mode = false; }
                                    if self.icons.icon_text_btn(ui, "fullscreen", tr("Fullscreen"), pal.text).clicked() {
                                        self.set_fullscreen(true, ctx);
                                    }
                                });
                            });
                        let aw = presp.response.rect.width();
                        if aw > 100.0 && (aw - self.last_pill_w).abs() > 1.0 { self.last_pill_w = aw; }
                    });
                    ui.add_space(6.0);

                    // Centered folder filmstrip
                    let half = 7usize;
                    let start = self.index.saturating_sub(half);
                    let end = (self.index + half + 1).min(total);
                    let strip_w = (end.saturating_sub(start) as f32) * 54.0;
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - strip_w) * 0.5).max(0.0));
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for idx in start..end {
                            let active = idx == self.index;
                            let sz = if active { Vec2::new(56.0, 44.0) } else { Vec2::new(46.0, 38.0) };
                            let (r, resp) = ui.allocate_exact_size(sz, Sense::click());
                            ui.painter().rect_filled(r, Rounding::same(6.0), pal.surface_alt);
                            if is_video_ext(&self.files[idx]) {
                                let ir = Rect::from_center_size(r.center(), Vec2::splat(16.0));
                                self.icons.paint(ui, "videos", ir, pal.accent);
                            } else if let Some(tex) = self.thumbs.get(&idx) {
                                let uv = cover_uv(tex.size_vec2(), r.size(), 0.5);
                                egui::Image::new((tex.id(), r.shrink(1.0).size())).uv(uv).rounding(Rounding::same(5.0)).paint_at(ui, r.shrink(1.0));
                            } else if !self.thumbs_in_flight.contains(&idx) {
                                self.thumbs_in_flight.insert(idx);
                                let _ = self.tx.send(LoadReq { index: idx, path: self.files[idx].clone(), max_dim: 160 });
                            }
                            if active {
                                ui.painter().rect_stroke(r, Rounding::same(6.0), Stroke::new(2.0_f32, pal.accent));
                            }
                            if resp.clicked() {
                                self.index = idx;
                                self.zoom = 1.0;
                                self.pan = Vec2::ZERO;
                            }
                        }
                    });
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
                let sy = ctx.input(|i| i.raw_scroll_delta.y);
                if sy.abs() > 0.1 && resp.hovered() {
                    self.zoom = (self.zoom * if sy > 0.0 { 1.15 } else { 1.0 / 1.15 }).clamp(1.0, 8.0);
                    if self.zoom <= 1.02 { self.pan = Vec2::ZERO; }
                }

                if is_vid {
                    if let Some(tex) = &self.video.texture {
                        let ts = tex.size_vec2();
                        let scale = (rect.width() / ts.x).min(rect.height() / ts.y) * self.zoom;
                        let draw = Rect::from_center_size(rect.center() + self.pan, ts * scale);
                        ui.painter().image(tex.id(), draw, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    } else if !self.video.has_ffmpeg {
                        ui.centered_and_justified(|ui| {
                            ui.vertical_centered(|ui| {
                                ui.add_space(120.0);
                                ui.label(egui::RichText::new(tr("FFmpeg not found - click External Player to watch")).color(pal.text_secondary));
                                ui.add_space(10.0);
                                if primary_button(ui, tr("External Player"), pal).clicked() {
                                    open_external_url(&cur_path.to_string_lossy());
                                }
                            });
                        });
                    } else {
                        ui.centered_and_justified(|ui| ui.spinner());
                    }
                } else {
                    let tex_opt = self.full_tex.as_ref().and_then(|(i, t)| if *i == self.index { Some(t) } else { None }).or_else(|| self.thumbs.get(&self.index));
                    if let Some(tex) = tex_opt {
                        let ts = tex.size_vec2();
                        let scale = if self.fill_mode {
                            (rect.width() / ts.x).max(rect.height() / ts.y)
                        } else {
                            (rect.width() / ts.x).min(rect.height() / ts.y)
                        } * self.zoom;
                        let draw = Rect::from_center_size(rect.center() + self.pan, ts * scale);
                        ui.painter().image(tex.id(), draw, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
                    } else {
                        ui.centered_and_justified(|ui| ui.spinner());
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_extensions_are_detected() {
        assert!(is_supported_media_ext(Path::new("photo.JPG")));
        assert!(is_video_ext(Path::new("clip.mp4")));
        assert!(!is_supported_media_ext(Path::new("notes.txt")));
    }
}
