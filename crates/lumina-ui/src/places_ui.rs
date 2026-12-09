use crate::tokens::{apple_card, primary_button, Palette};
use eframe::egui::{self, Color32, ColorImage, Context, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle, TextureOptions, Vec2};
use lumina_core::https_get_bytes;
use lumina_db::PlaceCluster;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct TileKey {
    dark: bool,
    z: i32,
    x: i32,
    y: i32,
}

struct TileResult {
    key: TileKey,
    image: ColorImage,
}

pub struct PlacesMapState {
    center_lat: f64,
    center_lon: f64,
    zoom: i32,
    fitted_once: bool,
    tx: Sender<TileKey>,
    rx: Receiver<TileResult>,
    textures: HashMap<TileKey, TextureHandle>,
    in_flight: HashSet<TileKey>,
}

impl PlacesMapState {
    pub fn new(ctx: Context, cache_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&cache_dir);
        let (tx, req_rx) = mpsc::channel::<TileKey>();
        let (res_tx, rx) = mpsc::channel::<TileResult>();
        let ctx_bg = ctx;

        thread::Builder::new()
            .name("lumina-map-tiles".into())
            .spawn(move || {
                while let Ok(key) = req_rx.recv() {
                    let cache_name = format!("v2_{}_{}_{}_{}.tile", if key.dark { "d" } else { "l" }, key.z, key.x, key.y);
                    let cache_file = cache_dir.join(cache_name);

                    let bytes_opt = if cache_file.is_file() {
                        std::fs::read(&cache_file).ok()
                    } else {
                        // Esri ArcGIS uses /{z}/{y}/{x} and requires zero API key
                        let esri_path = if key.dark {
                            format!("/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/{}/{}/{}", key.z, key.y, key.x)
                        } else {
                            format!("/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{}/{}/{}", key.z, key.y, key.x)
                        };
                        let fetched = https_get_bytes("server.arcgisonline.com", &esri_path, "LuminaPhotoStudio/1.5.1")
                            .ok()
                            .filter(|b| b.len() > 200)
                            .or_else(|| {
                                let osm_path = format!("/{}/{}/{}.png", key.z, key.x, key.y);
                                https_get_bytes("tile.openstreetmap.org", &osm_path, "LuminaPhotoStudio/1.5.1")
                                    .ok()
                                    .filter(|b| b.len() > 200)
                            });
                        if let Some(ref b) = fetched {
                            let _ = std::fs::write(&cache_file, b);
                        }
                        fetched
                    };

                    if let Some(bytes) = bytes_opt {
                        if let Ok(img) = image::load_from_memory(&bytes) {
                            let rgba = img.to_rgba8();
                            let ci = ColorImage::from_rgba_unmultiplied(
                                [rgba.width() as usize, rgba.height() as usize],
                                rgba.as_raw(),
                            );
                            let _ = res_tx.send(TileResult { key, image: ci });
                            ctx_bg.request_repaint();
                        }
                    }
                }
            })
            .expect("spawn map tile fetcher");

        Self {
            center_lat: 34.8,
            center_lon: 10.75,
            zoom: 6,
            fitted_once: false,
            tx,
            rx,
            textures: HashMap::new(),
            in_flight: HashSet::new(),
        }
    }

    fn latlon_to_world_px(lat: f64, lon: f64, zoom: i32) -> (f64, f64) {
        let n = 2.0_f64.powi(zoom) * 256.0;
        let x = (lon + 180.0) / 360.0 * n;
        let lat_rad = lat.clamp(-85.0511, 85.0511).to_radians();
        let y = (1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n;
        (x, y)
    }

    fn world_px_to_latlon(px: f64, py: f64, zoom: i32) -> (f64, f64) {
        let n = 2.0_f64.powi(zoom) * 256.0;
        let lon = (px / n) * 360.0 - 180.0;
        let merc_y = std::f64::consts::PI * (1.0 - 2.0 * (py / n));
        let lat = merc_y.sinh().atan().to_degrees().clamp(-85.0, 85.0);
        (lat, lon.clamp(-180.0, 180.0))
    }

    pub fn fit_clusters(&mut self, clusters: &[PlaceCluster]) {
        if clusters.is_empty() {
            return;
        }
        let mut min_lat = 90.0_f64;
        let mut max_lat = -90.0_f64;
        let mut min_lon = 180.0_f64;
        let mut max_lon = -180.0_f64;
        for c in clusters {
            min_lat = min_lat.min(c.lat);
            max_lat = max_lat.max(c.lat);
            min_lon = min_lon.min(c.lon);
            max_lon = max_lon.max(c.lon);
        }
        self.center_lat = (min_lat + max_lat) * 0.5;
        self.center_lon = (min_lon + max_lon) * 0.5;
        let span = (max_lat - min_lat).abs().max((max_lon - min_lon).abs());
        self.zoom = if span < 0.05 {
            12
        } else if span < 0.5 {
            10
        } else if span < 3.0 {
            7
        } else if span < 15.0 {
            5
        } else {
            3
        };
        self.fitted_once = true;
    }

    pub fn show(&mut self, ui: &mut egui::Ui, ctx: &Context, clusters: &[PlaceCluster], pal: Palette) -> Option<(String, Vec<i64>)> {
        while let Ok(res) = self.rx.try_recv() {
            self.in_flight.remove(&res.key);
            let tex = ctx.load_texture(
                format!("tile_{}_{}_{}_{}", res.key.dark, res.key.z, res.key.x, res.key.y),
                res.image,
                TextureOptions::LINEAR,
            );
            self.textures.insert(res.key, tex);
        }

        if clusters.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("No geotagged photos with GPS coordinates found in your library.").color(pal.text_secondary));
            });
            return None;
        }

        if !self.fitted_once {
            self.fit_clusters(clusters);
        }

        let mut selected: Option<(String, Vec<i64>)> = None;

        // Top Map Toolbar
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{} location cluster(s)  ·  Drag to pan, scroll to zoom", clusters.len())).color(pal.text_secondary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Fit All").clicked() {
                    self.fit_clusters(clusters);
                }
                if ui.button("+").clicked() {
                    self.zoom = (self.zoom + 1).min(16);
                }
                ui.label(format!("Zoom {}", self.zoom));
                if ui.button("−").clicked() {
                    self.zoom = (self.zoom - 1).max(2);
                }
            });
        });
        ui.add_space(6.0);

        // Real Slippy Map Canvas
        let map_h = (ui.available_height() * 0.62).clamp(280.0, 520.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), map_h), Sense::click_and_drag());
        let bg = if pal.dark { Color32::from_rgb(18, 22, 28) } else { Color32::from_rgb(218, 232, 242) };
        ui.painter().rect(rect, Rounding::same(14.0), bg, Stroke::new(1.0_f32, pal.separator));

        if resp.dragged() {
            let d = resp.drag_delta();
            let (cx, cy) = Self::latlon_to_world_px(self.center_lat, self.center_lon, self.zoom);
            let (nlat, nlon) = Self::world_px_to_latlon(cx - d.x as f64, cy - d.y as f64, self.zoom);
            self.center_lat = nlat;
            self.center_lon = nlon;
        }
        if resp.hovered() {
            let sy = ctx.input(|i| i.raw_scroll_delta.y);
            if sy > 4.0 {
                self.zoom = (self.zoom + 1).min(16);
            } else if sy < -4.0 {
                self.zoom = (self.zoom - 1).max(2);
            }
        }

        let (center_px, center_py) = Self::latlon_to_world_px(self.center_lat, self.center_lon, self.zoom);
        let max_tile = 1i32 << self.zoom;
        let min_tx = ((center_px - rect.width() as f64 * 0.5) / 256.0).floor() as i32 - 1;
        let max_tx = ((center_px + rect.width() as f64 * 0.5) / 256.0).ceil() as i32 + 1;
        let min_ty = (((center_py - rect.height() as f64 * 0.5) / 256.0).floor() as i32 - 1).max(0);
        let max_ty = (((center_py + rect.height() as f64 * 0.5) / 256.0).ceil() as i32 + 1).min(max_tile - 1);

        let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
        for tx in min_tx..=max_tx {
            let wrap_x = tx.rem_euclid(max_tile);
            for ty in min_ty..=max_ty {
                let key = TileKey { dark: pal.dark, z: self.zoom, x: wrap_x, y: ty };
                let sx = rect.center().x + (tx as f64 * 256.0 - center_px) as f32;
                let sy = rect.center().y + (ty as f64 * 256.0 - center_py) as f32;
                let trect = Rect::from_min_size(Pos2::new(sx, sy), Vec2::splat(256.0));
                if let Some(tex) = self.textures.get(&key) {
                    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
                    painter.image(tex.id(), trect, uv, Color32::WHITE);
                } else if !self.in_flight.contains(&key) {
                    self.in_flight.insert(key);
                    let _ = self.tx.send(key);
                }
            }
        }

        // Draw glowing interactive cluster pins
        for c in clusters {
            let (px, py) = Self::latlon_to_world_px(c.lat, c.lon, self.zoom);
            let pos = Pos2::new(
                rect.center().x + (px - center_px) as f32,
                rect.center().y + (py - center_py) as f32,
            );
            if !rect.contains(pos) {
                continue;
            }
            let r = (14.0 + (c.media_ids.len() as f32).sqrt() * 2.5).min(24.0);
            painter.circle_filled(pos, r + 5.0, pal.accent_tint);
            painter.circle_filled(pos, r, pal.accent);
            painter.circle_stroke(pos, r, Stroke::new(2.0_f32, Color32::WHITE));
            painter.text(
                pos,
                egui::Align2::CENTER_CENTER,
                c.media_ids.len().to_string(),
                egui::FontId::proportional(12.5),
                Color32::WHITE,
            );

            let pin_rect = Rect::from_center_size(pos, Vec2::splat(r * 2.2));
            let presp = ui.interact(pin_rect, ui.id().with(("pin", &c.label)), Sense::click());
            if presp.clicked() {
                selected = Some((c.label.clone(), c.media_ids.clone()));
            }
            presp.on_hover_text(format!("{} ({} photos) — Click to open", c.label, c.media_ids.len()));
        }

        ui.add_space(12.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for c in clusters {
                apple_card(pal).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.strong(&c.label);
                            ui.label(egui::RichText::new(format!("{:.4}, {:.4}  ·  {} photo(s)", c.lat, c.lon, c.media_ids.len())).small().color(pal.text_secondary));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if primary_button(ui, "Open Photos", pal).clicked() {
                                selected = Some((c.label.clone(), c.media_ids.clone()));
                            }
                            if ui.button("Center on Map").clicked() {
                                self.center_lat = c.lat;
                                self.center_lon = c.lon;
                                self.zoom = 12;
                            }
                        });
                    });
                });
                ui.add_space(6.0);
            }
        });

        selected
    }
}