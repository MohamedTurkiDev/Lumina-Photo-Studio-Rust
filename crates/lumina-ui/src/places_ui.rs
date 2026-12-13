use crate::i18n::tr;
use crate::tokens::{apple_card, primary_button, Palette};
use eframe::egui::{self, Color32, ColorImage, Context, Pos2, Rect, Rounding, Sense, Stroke, TextureHandle, TextureId, TextureOptions, Vec2};
use lumina_core::https_get_bytes;
use lumina_db::PlaceCluster;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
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

struct TileQueue {
    pending: Mutex<VecDeque<TileKey>>,
    cv: Condvar,
}

pub struct PlacesMapState {
    center_lat: f64,
    center_lon: f64,
    zoom: i32,
    fitted_once: bool,
    queue: Arc<TileQueue>,
    rx: Receiver<TileResult>,
    textures: HashMap<TileKey, TextureHandle>,
    in_flight: HashSet<TileKey>,
}

struct VisualPin {
    pos: Pos2,
    label: String,
    media_ids: Vec<i64>,
    cover_id: i64,
}

struct CityGroup {
    label: String,
    lat_sum: f64,
    lon_sum: f64,
    count_pts: usize,
    media_ids: Vec<i64>,
}

fn cover_uv(tex_size: Vec2, target_size: Vec2) -> Rect {
    let tex_aspect = (tex_size.x / tex_size.y.max(1.0)).max(0.01);
    let dst_aspect = (target_size.x / target_size.y.max(1.0)).max(0.01);
    if tex_aspect > dst_aspect {
        let ratio = dst_aspect / tex_aspect;
        let m = (1.0 - ratio) * 0.5;
        Rect::from_min_max(Pos2::new(m, 0.0), Pos2::new(1.0 - m, 1.0))
    } else {
        let ratio = tex_aspect / dst_aspect;
        let m = (1.0 - ratio) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, m), Pos2::new(1.0, 1.0 - m))
    }
}

impl PlacesMapState {
    pub fn new(ctx: Context, cache_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&cache_dir);
        let queue = Arc::new(TileQueue {
            pending: Mutex::new(VecDeque::new()),
            cv: Condvar::new(),
        });
        let (res_tx, rx) = mpsc::channel::<TileResult>();

        for worker_idx in 0..6 {
            let q = Arc::clone(&queue);
            let tx_res = res_tx.clone();
            let cdir = cache_dir.clone();
            let ctx_bg = ctx.clone();
            let _ = thread::Builder::new()
                .name(format!("lumina-map-{worker_idx}"))
                .spawn(move || loop {
                    let key = {
                        let mut guard = match q.pending.lock() {
                            Ok(g) => g,
                            Err(_) => break,
                        };
                        while guard.is_empty() {
                            guard = match q.cv.wait(guard) {
                                Ok(g) => g,
                                Err(_) => return,
                            };
                        }
                        guard.pop_back()
                    };
                    let Some(key) = key else { continue; };

                    let cache_name = format!("v2_{}_{}_{}_{}.tile", if key.dark { "d" } else { "l" }, key.z, key.x, key.y);
                    let cache_file = cdir.join(cache_name);

                    let bytes_opt = if cache_file.is_file() {
                        std::fs::read(&cache_file).ok()
                    } else {
                        let esri_path = if key.dark {
                            format!("/ArcGIS/rest/services/Canvas/World_Dark_Gray_Base/MapServer/tile/{}/{}/{}", key.z, key.y, key.x)
                        } else {
                            format!("/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{}/{}/{}", key.z, key.y, key.x)
                        };
                        let fetched = https_get_bytes("server.arcgisonline.com", &esri_path, "LuminaPhotoStudio/1.8.2")
                            .ok()
                            .filter(|b| b.len() > 200)
                            .or_else(|| {
                                let osm_path = format!("/{}/{}/{}.png", key.z, key.x, key.y);
                                https_get_bytes("tile.openstreetmap.org", &osm_path, "LuminaPhotoStudio/1.8.2")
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
                            let _ = tx_res.send(TileResult { key, image: ci });
                            ctx_bg.request_repaint();
                        }
                    }
                });
        }

        Self {
            center_lat: 34.8,
            center_lon: 10.75,
            zoom: 6,
            fitted_once: false,
            queue,
            rx,
            textures: HashMap::new(),
            in_flight: HashSet::new(),
        }
    }

    fn enqueue_tile(&mut self, key: TileKey) {
        if self.in_flight.contains(&key) {
            return;
        }
        self.in_flight.insert(key);
        if let Ok(mut guard) = self.queue.pending.lock() {
            if guard.len() > 64 {
                if let Some(dropped) = guard.pop_front() {
                    self.in_flight.remove(&dropped);
                }
            }
            guard.push_back(key);
            self.queue.cv.notify_one();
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
        self.zoom = if span < 0.05 { 12 } else if span < 0.5 { 10 } else if span < 3.0 { 7 } else if span < 15.0 { 5 } else { 3 };
        self.fitted_once = true;
    }

    fn draw_parent_fallback(&self, painter: &egui::Painter, key: TileKey, trect: Rect) {
        for dz in 1..=3 {
            if key.z - dz < 1 { break; }
            let shift = dz as u32;
            let px = key.x >> shift;
            let py = key.y >> shift;
            let pkey = TileKey { dark: key.dark, z: key.z - dz, x: px, y: py };
            if let Some(ptex) = self.textures.get(&pkey) {
                let scale = (1 << shift) as f32;
                let ox = (key.x - (px << shift)) as f32 / scale;
                let oy = (key.y - (py << shift)) as f32 / scale;
                let uv = Rect::from_min_max(Pos2::new(ox, oy), Pos2::new(ox + 1.0 / scale, oy + 1.0 / scale));
                painter.image(ptex.id(), trect, uv, Color32::WHITE);
                return;
            }
        }
    }

    pub fn show<F>(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Context,
        clusters: &[PlaceCluster],
        mut get_thumb: F,
        pal: Palette,
    ) -> Option<(String, Vec<i64>)>
    where
        F: FnMut(i64) -> Option<(TextureId, Vec2)>,
    {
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
                ui.add(egui::Label::new(egui::RichText::new(tr("No geotagged photos with GPS coordinates found in your library.")).color(pal.text_secondary)).selectable(false));
            });
            return None;
        }

        if !self.fitted_once {
            self.fit_clusters(clusters);
        }

        // Group fine-grained clusters by city label for a clean right-hand list
        let mut city_map: HashMap<String, CityGroup> = HashMap::new();
        for c in clusters {
            let key = if c.label.trim().is_empty() { format!("{:.2}, {:.2}", c.lat, c.lon) } else { c.label.clone() };
            let entry = city_map.entry(key.clone()).or_insert_with(|| CityGroup {
                label: key,
                lat_sum: 0.0,
                lon_sum: 0.0,
                count_pts: 0,
                media_ids: Vec::new(),
            });
            let n = c.media_ids.len().max(1);
            entry.lat_sum += c.lat * n as f64;
            entry.lon_sum += c.lon * n as f64;
            entry.count_pts += n;
            entry.media_ids.extend_from_slice(&c.media_ids);
        }
        let mut city_groups: Vec<CityGroup> = city_map.into_values().collect();
        city_groups.sort_by(|a, b| b.media_ids.len().cmp(&a.media_ids.len()));

        let mut selected: Option<(String, Vec<i64>)> = None;

        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("{} {}", city_groups.len(), tr("location cluster(s)  |  Drag or Arrows to pan, scroll to zoom"))).color(pal.text_secondary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("Fit All")).clicked() {
                    self.fit_clusters(clusters);
                }
                if ui.button("+").clicked() {
                    self.zoom = (self.zoom + 1).min(17);
                }
                ui.label(format!("{} {}", tr("Zoom"), self.zoom));
                if ui.button("-").clicked() {
                    self.zoom = (self.zoom - 1).max(2);
                }
            });
        });
        ui.add_space(8.0);

        let total_w = ui.available_width();
        let total_h = ui.available_height().max(360.0);
        let gap = 12.0;
        let list_w = (total_w * 0.30).clamp(270.0, 360.0);
        let map_w = (total_w - list_w - gap).max(300.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;

            let (rect, resp) = ui.allocate_exact_size(Vec2::new(map_w, total_h), Sense::click_and_drag());
            let bg = if pal.dark { Color32::from_rgb(20, 25, 34) } else { Color32::from_rgb(218, 232, 242) };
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
                    self.zoom = (self.zoom + 1).min(17);
                } else if sy < -4.0 {
                    self.zoom = (self.zoom - 1).max(2);
                }
            }
            if !ctx.wants_keyboard_input() {
                let step = 16.0_f64;
                let (kl, kr, ku, kd) = ctx.input(|i| {
                    (
                        i.key_down(egui::Key::ArrowLeft),
                        i.key_down(egui::Key::ArrowRight),
                        i.key_down(egui::Key::ArrowUp),
                        i.key_down(egui::Key::ArrowDown),
                    )
                });
                let dx = (if kr { step } else { 0.0 }) - (if kl { step } else { 0.0 });
                let dy = (if kd { step } else { 0.0 }) - (if ku { step } else { 0.0 });
                if dx != 0.0 || dy != 0.0 {
                    let (cx, cy) = Self::latlon_to_world_px(self.center_lat, self.center_lon, self.zoom);
                    let (nlat, nlon) = Self::world_px_to_latlon(cx + dx, cy + dy, self.zoom);
                    self.center_lat = nlat;
                    self.center_lon = nlon;
                    ctx.request_repaint();
                }
            }

            let (center_px, center_py) = Self::latlon_to_world_px(self.center_lat, self.center_lon, self.zoom);
            let max_tile = 1i32 << self.zoom;
            let min_tx = ((center_px - rect.width() as f64 * 0.5) / 256.0).floor() as i32;
            let max_tx = ((center_px + rect.width() as f64 * 0.5) / 256.0).ceil() as i32;
            let min_ty = (((center_py - rect.height() as f64 * 0.5) / 256.0).floor() as i32).max(0);
            let max_ty = (((center_py + rect.height() as f64 * 0.5) / 256.0).ceil() as i32).min(max_tile - 1);

            let painter = ui.painter().with_clip_rect(rect.shrink(1.0));
            let mut missing_tiles: Vec<(f32, TileKey)> = Vec::new();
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
                    } else {
                        self.draw_parent_fallback(&painter, key, trect);
                        let dist = trect.center().distance(rect.center());
                        missing_tiles.push((dist, key));
                    }
                }
            }
            missing_tiles.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            for (_, key) in missing_tiles {
                self.enqueue_tile(key);
            }

            // Zoom-aware screen-space clustering: splits into street-level photo pins as you zoom in
            let merge_px = if self.zoom >= 15 { 34.0 } else if self.zoom >= 12 { 44.0 } else { 54.0 };
            let mut pins: Vec<VisualPin> = Vec::new();
            let safe_bounds = rect.shrink2(Vec2::new(26.0, 34.0));
            for c in clusters {
                let (px, py) = Self::latlon_to_world_px(c.lat, c.lon, self.zoom);
                let pos = Pos2::new(rect.center().x + (px - center_px) as f32, rect.center().y + (py - center_py) as f32);
                if !safe_bounds.contains(pos) {
                    continue;
                }
                let cover = c.media_ids.first().copied().unwrap_or(0);
                if let Some(existing) = pins.iter_mut().find(|p| p.pos.distance(pos) < merge_px) {
                    existing.media_ids.extend_from_slice(&c.media_ids);
                } else {
                    pins.push(VisualPin {
                        pos,
                        label: c.label.clone(),
                        media_ids: c.media_ids.clone(),
                        cover_id: cover,
                    });
                }
            }

            let badge_purple = Color32::from_rgb(168, 85, 247);
            for (idx, pin) in pins.iter().enumerate() {
                let card_size = Vec2::new(46.0, 58.0);
                let card_rect = Rect::from_center_size(pin.pos, card_size);
                let presp = ui.interact(card_rect.expand(4.0), ui.id().with(("photo_pin", idx, pin.cover_id)), Sense::click());
                let draw_rect = if presp.hovered() { card_rect.expand(3.0) } else { card_rect };

                painter.rect_filled(
                    draw_rect.translate(Vec2::new(0.0, 4.0)),
                    Rounding::same(11.0),
                    Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                );
                let frame_color = if presp.hovered() { Color32::WHITE } else { Color32::from_rgb(192, 132, 252) };
                painter.rect_filled(draw_rect, Rounding::same(10.0), pal.surface_alt);

                let inner = draw_rect.shrink(2.5);
                if let Some((tid, tsize)) = get_thumb(pin.cover_id) {
                    let uv = cover_uv(tsize, inner.size());
                    egui::Image::new((tid, inner.size()))
                        .uv(uv)
                        .rounding(Rounding::same(8.0))
                        .paint_at(ui, inner);
                }
                painter.rect_stroke(draw_rect, Rounding::same(10.0), Stroke::new(2.2_f32, frame_color));

                let count = pin.media_ids.len();
                let badge_center = Pos2::new(draw_rect.right() - 2.0, draw_rect.top() + 2.0);
                let badge_r = if count >= 100 { 13.0 } else { 10.5 };
                painter.circle_filled(badge_center, badge_r, badge_purple);
                painter.circle_stroke(badge_center, badge_r, Stroke::new(1.5_f32, Color32::WHITE));
                painter.text(
                    badge_center,
                    egui::Align2::CENTER_CENTER,
                    count.to_string(),
                    egui::FontId::proportional(if count >= 1000 { 8.5 } else if count >= 100 { 9.5 } else { 11.0 }),
                    Color32::WHITE,
                );

                if presp.clicked() {
                    selected = Some((pin.label.clone(), pin.media_ids.clone()));
                }
                presp.on_hover_text(format!("{} ({})", pin.label, count));
            }

            ui.add_space(gap);

            // Right: Clean city-grouped places list
            ui.allocate_ui_with_layout(Vec2::new(list_w, total_h), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.set_max_width(list_w);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for cg in &city_groups {
                        let avg_lat = cg.lat_sum / cg.count_pts.max(1) as f64;
                        let avg_lon = cg.lon_sum / cg.count_pts.max(1) as f64;
                        apple_card(pal).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (trect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                                ui.painter().rect_filled(trect, Rounding::same(8.0), pal.surface_alt);
                                if let Some(&mid) = cg.media_ids.first() {
                                    if let Some((tid, tsize)) = get_thumb(mid) {
                                        let uv = cover_uv(tsize, trect.size());
                                        egui::Image::new((tid, trect.size()))
                                            .uv(uv)
                                            .rounding(Rounding::same(8.0))
                                            .paint_at(ui, trect);
                                    }
                                }
                                ui.add_space(8.0);
                                ui.vertical(|ui| {
                                    ui.strong(&cg.label);
                                    ui.label(egui::RichText::new(format!("{} {}", cg.media_ids.len(), tr("items"))).small().color(pal.text_secondary));
                                    ui.label(egui::RichText::new(format!("{:.3}, {:.3}", avg_lat, avg_lon)).small().color(pal.text_tertiary));
                                });
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.button(tr("Center on Map")).clicked() {
                                    self.center_lat = avg_lat;
                                    self.center_lon = avg_lon;
                                    self.zoom = 13;
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if primary_button(ui, tr("Open Photos"), pal).clicked() {
                                        selected = Some((cg.label.clone(), cg.media_ids.clone()));
                                    }
                                });
                            });
                        });
                        ui.add_space(6.0);
                    }
                });
            });
        });

        selected
    }
}
