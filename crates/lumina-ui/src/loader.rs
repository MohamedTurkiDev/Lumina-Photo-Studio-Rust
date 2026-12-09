use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use image::imageops::FilterType;
use lumina_media::{apply_exif_orientation, render_edited_image, EditRecipe};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub struct ThumbRequest {
    pub media_id: i64,
    pub path: PathBuf,
    pub max_dim: u32,
}

pub struct ThumbResult {
    pub media_id: i64,
    pub image: ColorImage,
}

pub struct FullRequest {
    pub media_id: i64,
    pub path: PathBuf,
    pub edit_json: Option<String>,
    pub orientation: i32,
}

pub struct FullResult {
    pub media_id: i64,
    pub image: ColorImage,
}

pub struct ImageLoader {
    thumb_tx: Sender<ThumbRequest>,
    thumb_rx: Receiver<ThumbResult>,
    full_tx: Sender<FullRequest>,
    full_rx: Receiver<FullResult>,
    textures: HashMap<i64, TextureHandle>,
    lru: VecDeque<i64>,
    in_flight: HashSet<i64>,
    max_cached: usize,
    pub full_texture: Option<(i64, TextureHandle)>,
    full_in_flight: Option<i64>,
}

impl ImageLoader {
    pub fn new(ctx: Context, max_cached: usize) -> Self {
        let (thumb_tx, t_rx) = mpsc::channel::<ThumbRequest>();
        let (t_res_tx, thumb_rx) = mpsc::channel::<ThumbResult>();
        let ctx_thumb = ctx.clone();

        thread::Builder::new()
            .name("lumina-thumb-loader".into())
            .spawn(move || {
                while let Ok(req) = t_rx.recv() {
                    if let Ok(img) = image::open(&req.path) {
                        let resized = if img.width().max(img.height()) > req.max_dim {
                            img.resize(req.max_dim, req.max_dim, FilterType::Triangle)
                        } else {
                            img
                        };
                        let rgb = resized.to_rgb8();
                        let size = [rgb.width() as usize, rgb.height() as usize];
                        let ci = ColorImage::from_rgb(size, rgb.as_raw());
                        let _ = t_res_tx.send(ThumbResult { media_id: req.media_id, image: ci });
                        ctx_thumb.request_repaint();
                    }
                }
            })
            .expect("spawn thumb loader");

        let (full_tx, f_rx) = mpsc::channel::<FullRequest>();
        let (f_res_tx, full_rx) = mpsc::channel::<FullResult>();
        let ctx_full = ctx;

        thread::Builder::new()
            .name("lumina-full-loader".into())
            .spawn(move || {
                while let Ok(mut req) = f_rx.recv() {
                    // Drain stale viewer requests so rapid arrow-key flipping stays instant
                    while let Ok(newer) = f_rx.try_recv() {
                        req = newer;
                    }
                    let img_res = if let Some(ref json) = req.edit_json {
                        let recipe: EditRecipe = serde_json::from_str(json).unwrap_or_default();
                        render_edited_image(&req.path, &recipe, Some(3840))
                    } else {
                        image::open(&req.path).map(|im| apply_exif_orientation(im, req.orientation)).map_err(Into::into)
                    };
                    if let Ok(img) = img_res {
                        let rgb = img.to_rgb8();
                        let size = [rgb.width() as usize, rgb.height() as usize];
                        let ci = ColorImage::from_rgb(size, rgb.as_raw());
                        let _ = f_res_tx.send(FullResult { media_id: req.media_id, image: ci });
                        ctx_full.request_repaint();
                    }
                }
            })
            .expect("spawn full loader");

        Self {
            thumb_tx,
            thumb_rx,
            full_tx,
            full_rx,
            textures: HashMap::new(),
            lru: VecDeque::new(),
            in_flight: HashSet::new(),
            max_cached: max_cached.max(64),
            full_texture: None,
            full_in_flight: None,
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        let mut uploaded = 0;
        while uploaded < 12 {
            let Ok(res) = self.thumb_rx.try_recv() else { break };
            self.in_flight.remove(&res.media_id);
            let tex = ctx.load_texture(
                format!("thumb_{}", res.media_id),
                res.image,
                TextureOptions::LINEAR,
            );
            self.textures.insert(res.media_id, tex);
            self.lru.push_back(res.media_id);
            while self.textures.len() > self.max_cached {
                if let Some(old_id) = self.lru.pop_front() {
                    self.textures.remove(&old_id);
                }
            }
            uploaded += 1;
        }
        while let Ok(res) = self.full_rx.try_recv() {
            if self.full_in_flight == Some(res.media_id) {
                self.full_in_flight = None;
            }
            let tex = ctx.load_texture(
                format!("full_{}", res.media_id),
                res.image,
                TextureOptions::LINEAR,
            );
            self.full_texture = Some((res.media_id, tex));
        }
    }

    pub fn get_or_request_thumb(&mut self, media_id: i64, path: PathBuf) -> Option<&TextureHandle> {
        if self.textures.contains_key(&media_id) {
            return self.textures.get(&media_id);
        }
        if !self.in_flight.contains(&media_id) && path.exists() {
            self.in_flight.insert(media_id);
            let _ = self.thumb_tx.send(ThumbRequest { media_id, path, max_dim: 360 });
        }
        None
    }

    pub fn request_full(&mut self, media_id: i64, path: PathBuf, edit_json: Option<String>, orientation: i32) {
        if self.full_texture.as_ref().map(|(id, _)| *id) == Some(media_id) {
            return;
        }
        if self.full_in_flight == Some(media_id) {
            return;
        }
        self.full_in_flight = Some(media_id);
        let _ = self.full_tx.send(FullRequest { media_id, path, edit_json, orientation });
    }
    pub fn get_cached_thumb(&self, media_id: i64) -> Option<&TextureHandle> {
        self.textures.get(&media_id)
    }

    pub fn get_or_request_sized(&mut self, key: i64, path: PathBuf, max_dim: u32) -> Option<&TextureHandle> {
        if self.textures.contains_key(&key) {
            return self.textures.get(&key);
        }
        if !self.in_flight.contains(&key) && path.exists() {
            self.in_flight.insert(key);
            let _ = self.thumb_tx.send(ThumbRequest { media_id: key, path, max_dim });
        }
        None
    }
}