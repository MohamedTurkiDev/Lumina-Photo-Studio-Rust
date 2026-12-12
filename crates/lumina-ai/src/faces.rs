use image::imageops::FilterType;
use image::DynamicImage;
use lumina_db::{LibraryScope, MediaRepository, PeopleRepository};
use lumina_media::{apply_exif_orientation, extract_exif_metadata, reverse_geocode_offline};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use tract_onnx::prelude::*;

pub const FACE_MODEL_FILENAME: &str = "version-RFB-320.onnx";
pub const FACE_REC_FILENAME: &str = "w600k_mbf.onnx";
const DET_W: usize = 320;
const DET_H: usize = 240;
const REC_SIZE: usize = 112;
const MAX_EXEMPLARS: usize = 12;

#[derive(Debug, Clone)]
pub struct DetectedFace {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub score: f32,
}

#[derive(Debug, Default, Clone)]
pub struct SmartScanSummary {
    pub gps_updated: usize,
    pub photos_scanned: usize,
    pub faces_found: usize,
    pub people_created: usize,
    pub model_found: bool,
    pub arcface_active: bool,
}

type RunnableModel = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

pub struct FaceDetector {
    model: RunnableModel,
}

pub struct FaceRecognizer {
    model: RunnableModel,
}

fn worker_count() -> usize {
    thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .saturating_sub(1)
        .clamp(2, 6)
}

fn fast_downscale_for_faces(img: DynamicImage) -> DynamicImage {
    let (w, h) = (img.width(), img.height());
    let max_dim = w.max(h);
    if max_dim <= 1280 {
        return img;
    }
    let mid = if max_dim > 2560 {
        let s = 1920.0 / max_dim as f32;
        img.resize_exact(((w as f32 * s) as u32).max(1), ((h as f32 * s) as u32).max(1), FilterType::Nearest)
    } else {
        img
    };
    let (mw, mh) = (mid.width(), mid.height());
    let s = 1280.0 / mw.max(mh) as f32;
    mid.resize_exact(((mw as f32 * s) as u32).max(1), ((mh as f32 * s) as u32).max(1), FilterType::Triangle)
}

fn find_model_file(filename: &str, extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets").join("models").join(filename));
            candidates.push(dir.join("models").join(filename));
        }
    }
    for d in extra_dirs {
        candidates.push(d.join(filename));
    }
    candidates.push(PathBuf::from("assets").join("models").join(filename));
    candidates.push(PathBuf::from(r"D:\Lumina_Photo_Studio_Rust\assets\models").join(filename));
    candidates.into_iter().find(|p| p.is_file())
}

pub fn find_face_model(extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    find_model_file(FACE_MODEL_FILENAME, extra_dirs)
}

pub fn find_face_recognizer(extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    find_model_file(FACE_REC_FILENAME, extra_dirs)
}

fn iou(a: &DetectedFace, b: &DetectedFace) -> f32 {
    let x1 = a.x.max(b.x);
    let y1 = a.y.max(b.y);
    let x2 = (a.x + a.w).min(b.x + b.w);
    let y2 = (a.y + a.h).min(b.y + b.h);
    let inter = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let area_a = a.w.max(0.0) * a.h.max(0.0);
    let area_b = b.w.max(0.0) * b.h.max(0.0);
    let union = area_a + area_b - inter;
    if union <= 1e-6 { 0.0 } else { inter / union }
}

fn l2_normalize(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    for x in v.iter_mut() {
        *x /= norm;
    }
}

fn cosine_sim(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() { return 0.0; }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

impl FaceDetector {
    pub fn load(model_path: &Path) -> Result<Self, String> {
        let model = tract_onnx::onnx()
            .model_for_path(model_path)
            .map_err(|e| format!("UltraFace load error: {e}"))?
            .with_input_fact(0, InferenceFact::dt_shape(f32::datum_type(), tvec!(1, 3, DET_H, DET_W)))
            .map_err(|e| format!("UltraFace shape error: {e}"))?
            .into_optimized()
            .map_err(|e| format!("UltraFace optimize error: {e}"))?
            .into_runnable()
            .map_err(|e| format!("UltraFace runnable error: {e}"))?;
        Ok(Self { model })
    }

    pub fn detect(&self, img: &DynamicImage, score_thresh: f32) -> Result<Vec<DetectedFace>, String> {
        let orig_w = img.width().max(1) as f32;
        let orig_h = img.height().max(1) as f32;
        let resized = img.resize_exact(DET_W as u32, DET_H as u32, FilterType::Triangle).to_rgb8();

        let plane = DET_W * DET_H;
        let mut data = vec![0.0_f32; 3 * plane];
        for y in 0..DET_H {
            for x in 0..DET_W {
                let px = resized.get_pixel(x as u32, y as u32).0;
                let idx = y * DET_W + x;
                data[idx] = (px[0] as f32 - 127.0) / 128.0;
                data[plane + idx] = (px[1] as f32 - 127.0) / 128.0;
                data[2 * plane + idx] = (px[2] as f32 - 127.0) / 128.0;
            }
        }

        let input = tract_ndarray::Array4::from_shape_vec((1, 3, DET_H, DET_W), data)
            .map_err(|e| format!("tensor shape: {e}"))?;
        let outputs = self
            .model
            .run(tvec!(input.into_tensor().into()))
            .map_err(|e| format!("UltraFace run error: {e}"))?;

        if outputs.len() < 2 {
            return Ok(Vec::new());
        }

        let scores_sl: Vec<f32> = outputs[0].to_array_view::<f32>().map_err(|e| e.to_string())?.iter().copied().collect();
        let boxes_sl: Vec<f32> = outputs[1].to_array_view::<f32>().map_err(|e| e.to_string())?.iter().copied().collect();
        let n = (scores_sl.len() / 2).min(boxes_sl.len() / 4);

        let mut raw_faces = Vec::new();
        for i in 0..n {
            let score = scores_sl[i * 2 + 1];
            if score < score_thresh {
                continue;
            }
            let x1 = boxes_sl[i * 4].clamp(0.0, 1.0);
            let y1 = boxes_sl[i * 4 + 1].clamp(0.0, 1.0);
            let x2 = boxes_sl[i * 4 + 2].clamp(0.0, 1.0);
            let y2 = boxes_sl[i * 4 + 3].clamp(0.0, 1.0);
            let fw = x2 - x1;
            let fh = y2 - y1;
            if fw * orig_w >= 24.0 && fh * orig_h >= 24.0 {
                raw_faces.push(DetectedFace { x: x1, y: y1, w: fw, h: fh, score });
            }
        }

        raw_faces.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        let mut kept: Vec<DetectedFace> = Vec::new();
        for cand in raw_faces {
            if !kept.iter().any(|k| iou(k, &cand) > 0.35) {
                kept.push(cand);
                if kept.len() >= 12 { break; }
            }
        }
        Ok(kept)
    }
}

impl FaceRecognizer {
    pub fn load(model_path: &Path) -> Result<Self, String> {
        let model = tract_onnx::onnx()
            .model_for_path(model_path)
            .map_err(|e| format!("ArcFace load error: {e}"))?
            .with_input_fact(0, InferenceFact::dt_shape(f32::datum_type(), tvec!(1, 3, REC_SIZE, REC_SIZE)))
            .map_err(|e| format!("ArcFace shape error: {e}"))?
            .into_optimized()
            .map_err(|e| format!("ArcFace optimize error: {e}"))?
            .into_runnable()
            .map_err(|e| format!("ArcFace runnable error: {e}"))?;
        Ok(Self { model })
    }

    pub fn embed(&self, face_crop: &DynamicImage) -> Result<Vec<f32>, String> {
        let resized = face_crop.resize_exact(REC_SIZE as u32, REC_SIZE as u32, FilterType::Triangle).to_rgb8();
        let plane = REC_SIZE * REC_SIZE;
        let mut data = vec![0.0_f32; 3 * plane];
        for y in 0..REC_SIZE {
            for x in 0..REC_SIZE {
                let px = resized.get_pixel(x as u32, y as u32).0;
                let idx = y * REC_SIZE + x;
                data[idx] = (px[0] as f32 - 127.5) / 127.5;
                data[plane + idx] = (px[1] as f32 - 127.5) / 127.5;
                data[2 * plane + idx] = (px[2] as f32 - 127.5) / 127.5;
            }
        }
        let input = tract_ndarray::Array4::from_shape_vec((1, 3, REC_SIZE, REC_SIZE), data)
            .map_err(|e| format!("rec tensor shape: {e}"))?;
        let outputs = self
            .model
            .run(tvec!(input.into_tensor().into()))
            .map_err(|e| format!("ArcFace run error: {e}"))?;
        let mut emb: Vec<f32> = outputs[0]
            .to_array_view::<f32>()
            .map_err(|e| e.to_string())?
            .iter()
            .copied()
            .collect();
        l2_normalize(&mut emb);
        Ok(emb)
    }
}

struct PersonCluster {
    person_id: i64,
    centroid: Vec<f32>,
    emb_sum: Vec<f32>,
    total_count: usize,
    exemplars: Vec<Vec<f32>>,
}

impl PersonCluster {
    fn from_existing(person_id: i64, samples: Vec<Vec<f32>>) -> Self {
        let mut c = Self {
            person_id,
            centroid: Vec::new(),
            emb_sum: Vec::new(),
            total_count: 0,
            exemplars: Vec::new(),
        };
        for s in samples {
            c.add_sample(s);
        }
        c
    }

    fn add_sample(&mut self, emb: Vec<f32>) {
        if emb.is_empty() { return; }
        if self.emb_sum.len() != emb.len() {
            self.emb_sum = vec![0.0_f32; emb.len()];
        }
        for (acc, &v) in self.emb_sum.iter_mut().zip(emb.iter()) {
            *acc += v;
        }
        self.total_count += 1;
        let mut norm_c = self.emb_sum.clone();
        l2_normalize(&mut norm_c);
        self.centroid = norm_c;

        if self.exemplars.len() < MAX_EXEMPLARS {
            self.exemplars.push(emb);
        } else if cosine_sim(&self.centroid, &emb) < 0.78 {
            let slot = self.total_count % MAX_EXEMPLARS;
            self.exemplars[slot] = emb;
        }
    }

    fn merge_from(&mut self, other: &mut PersonCluster) {
        if other.emb_sum.len() == self.emb_sum.len() {
            for (acc, &v) in self.emb_sum.iter_mut().zip(other.emb_sum.iter()) {
                *acc += v;
            }
            self.total_count += other.total_count;
            let mut norm_c = self.emb_sum.clone();
            l2_normalize(&mut norm_c);
            self.centroid = norm_c;
        }
        for ex in other.exemplars.drain(..) {
            if self.exemplars.len() < MAX_EXEMPLARS {
                self.exemplars.push(ex);
            }
        }
    }

    fn similarity(&self, emb: &[f32]) -> f32 {
        let c_sim = cosine_sim(&self.centroid, emb);
        let best_ex = self.exemplars.iter().map(|s| cosine_sim(s, emb)).fold(0.0_f32, f32::max);
        c_sim.max(best_ex * 0.96)
    }
}

struct WorkerFaceHit {
    face: DetectedFace,
    emb: Vec<f32>,
    crop_name: String,
}

struct WorkerPhotoResult {
    item_id: i64,
    filename: String,
    hits: Vec<WorkerFaceHit>,
}

pub fn run_smart_gps_and_faces_scan<F>(
    media_repo: &MediaRepository,
    people_repo: &PeopleRepository,
    face_cache_dir: &Path,
    extra_model_dirs: &[PathBuf],
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> SmartScanSummary
where
    F: FnMut(usize, usize, &str),
{
    let mut summary = SmartScanSummary::default();
    let _ = std::fs::create_dir_all(face_cache_dir);
    let n_workers = worker_count();

    // Phase 1: Parallel EXIF GPS & offline city labels
    if let Ok(all_photos) = media_repo.list_scope(LibraryScope::Photos, "newest") {
        let need_gps: Vec<_> = all_photos
            .into_iter()
            .filter(|m| m.gps_lat.is_none() || m.location_label.is_none())
            .collect();
        let tot = need_gps.len();
        if tot > 0 {
            let cursor = AtomicUsize::new(0);
            thread::scope(|s| {
                let (tx, rx) = mpsc::sync_channel(64);
                for _ in 0..n_workers.min(tot) {
                    let tx_w = tx.clone();
                    let cur = &cursor;
                    let items_ref = &need_gps;
                    s.spawn(move || loop {
                        if cancel_flag.load(Ordering::Relaxed) { break; }
                        let i = cur.fetch_add(1, Ordering::Relaxed);
                        if i >= items_ref.len() { break; }
                        let m = &items_ref[i];
                        let update = if let (Some(lat), Some(lon)) = (m.gps_lat, m.gps_lon) {
                            if m.location_label.is_none() {
                                let lbl = reverse_geocode_offline(lat, lon);
                                Some((m.id, None, None, None, lat, lon, m.orientation, lbl))
                            } else {
                                None
                            }
                        } else {
                            let p = Path::new(&m.file_path);
                            if p.is_file() {
                                let exif = extract_exif_metadata(p);
                                if let (Some(lat), Some(lon)) = (exif.gps_lat, exif.gps_lon) {
                                    let lbl = reverse_geocode_offline(lat, lon);
                                    let ori = if exif.orientation > 0 { exif.orientation } else { m.orientation };
                                    Some((m.id, exif.date_taken, exif.camera_make, exif.camera_model, lat, lon, ori, lbl))
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        };
                        if tx_w.send(update).is_err() { break; }
                    });
                }
                drop(tx);
                let mut done = 0usize;
                for upd in rx {
                    done += 1;
                    if done % 10 == 0 || done == tot {
                        on_progress(done, tot, &format!("GPS ({done}/{tot})"));
                    }
                    if let Some((id, dt, mk, md, lat, lon, ori, lbl)) = upd {
                        if media_repo.update_media_exif(
                            id,
                            dt.as_deref(),
                            mk.as_deref(),
                            md.as_deref(),
                            Some(lat),
                            Some(lon),
                            ori,
                            Some(&lbl),
                        ).is_ok() {
                            summary.gps_updated += 1;
                        }
                    }
                }
            });
        }
    }
    if cancel_flag.load(Ordering::Relaxed) { return summary; }

    // Phase 2: Parallel UltraFace Detection + ArcFace MobileFaceNet 512-d Recognition
    let Some(det_path) = find_face_model(extra_model_dirs) else {
        return summary;
    };
    summary.model_found = true;

    let Some(rec_path) = find_face_recognizer(extra_model_dirs) else {
        return summary;
    };
    summary.arcface_active = true;

    let Ok(unscanned) = people_repo.list_unscanned_face_photos() else {
        return summary;
    };
    if unscanned.is_empty() {
        return summary;
    }

    let mut by_pid: HashMap<i64, Vec<Vec<f32>>> = HashMap::new();
    for (pid, emb) in people_repo.list_person_embeddings().unwrap_or_default() {
        if emb.len() == 512 {
            by_pid.entry(pid).or_default().push(emb);
        }
    }
    let mut clusters: Vec<PersonCluster> = by_pid
        .into_iter()
        .map(|(person_id, samples)| PersonCluster::from_existing(person_id, samples))
        .collect();

    let total = unscanned.len();
    const MATCH_THRESHOLD: f32 = 0.36;
    let cursor = AtomicUsize::new(0);

    thread::scope(|s| {
        let (tx, rx) = mpsc::sync_channel::<WorkerPhotoResult>(32);
        for _ in 0..n_workers.min(total) {
            let tx_w = tx.clone();
            let cur = &cursor;
            let items_ref = &unscanned;
            let det_p = &det_path;
            let rec_p = &rec_path;
            s.spawn(move || {
                let Ok(detector) = FaceDetector::load(det_p) else { return; };
                let Ok(recognizer) = FaceRecognizer::load(rec_p) else { return; };
                loop {
                    if cancel_flag.load(Ordering::Relaxed) { break; }
                    let i = cur.fetch_add(1, Ordering::Relaxed);
                    if i >= items_ref.len() { break; }
                    let item = &items_ref[i];
                    let mut hits = Vec::new();
                    let p = Path::new(&item.file_path);
                    if let Ok(raw_img) = image::open(p) {
                        let small = fast_downscale_for_faces(raw_img);
                        let img = apply_exif_orientation(small, item.orientation);
                        let iw = img.width();
                        let ih = img.height();
                        if let Ok(faces) = detector.detect(&img, 0.82) {
                            for (f_i, f) in faces.into_iter().enumerate() {
                                let fw_px = f.w * iw as f32;
                                let fh_px = f.h * ih as f32;
                                let side = fw_px.max(fh_px) * 1.15;
                                let mid_x = (f.x + f.w * 0.5) * iw as f32;
                                let mid_y = (f.y + f.h * 0.5) * ih as f32;
                                let rx = (mid_x - side * 0.5).max(0.0) as u32;
                                let ry = (mid_y - side * 0.5).max(0.0) as u32;
                                let rw = (side as u32).min(iw.saturating_sub(rx)).max(16);
                                let rh = (side as u32).min(ih.saturating_sub(ry)).max(16);
                                let rec_crop = img.crop_imm(rx, ry, rw, rh);
                                let Ok(emb) = recognizer.embed(&rec_crop) else { continue; };

                                let av_side = fw_px.max(fh_px) * 1.45;
                                let ax = (mid_x - av_side * 0.5).max(0.0) as u32;
                                let ay = (mid_y - av_side * 0.5).max(0.0) as u32;
                                let aw = (av_side as u32).min(iw.saturating_sub(ax)).max(16);
                                let ah = (av_side as u32).min(ih.saturating_sub(ay)).max(16);
                                let avatar_crop = img.crop_imm(ax, ay, aw, ah);
                                let crop_name = format!("face_{}_{}.jpg", item.id, f_i);
                                let crop_path = face_cache_dir.join(&crop_name);
                                let thumb = avatar_crop.resize_exact(160, 160, FilterType::Triangle);
                                let _ = thumb.save(&crop_path);

                                hits.push(WorkerFaceHit { face: f, emb, crop_name });
                            }
                        }
                    }
                    if tx_w.send(WorkerPhotoResult {
                        item_id: item.id,
                        filename: item.original_filename.clone(),
                        hits,
                    }).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);

        for res in rx {
            summary.photos_scanned += 1;
            on_progress(summary.photos_scanned, total, &res.filename);
            for hit in res.hits {
                let mut best_idx: Option<(usize, f32)> = None;
                for (ci, cl) in clusters.iter().enumerate() {
                    let sim = cl.similarity(&hit.emb);
                    if sim >= MATCH_THRESHOLD && best_idx.map(|(_, bs)| sim > bs).unwrap_or(true) {
                        best_idx = Some((ci, sim));
                    }
                }
                let (person_id, cluster_idx) = if let Some((ci, _)) = best_idx {
                    (clusters[ci].person_id, ci)
                } else if let Ok(new_pid) = people_repo.create_person(None, "person", None) {
                    summary.people_created += 1;
                    clusters.push(PersonCluster::from_existing(new_pid, Vec::new()));
                    (new_pid, clusters.len() - 1)
                } else {
                    continue;
                };

                if people_repo.insert_detected_face(
                    res.item_id,
                    (hit.face.x, hit.face.y, hit.face.w, hit.face.h),
                    hit.face.score,
                    &hit.emb,
                    "arcface-mbf-v1",
                    person_id,
                    &hit.crop_name,
                ).is_ok() {
                    clusters[cluster_idx].add_sample(hit.emb);
                    summary.faces_found += 1;
                }
            }
            let _ = people_repo.mark_faces_scanned(res.item_id, "arcface-mbf-v1");
        }
    });

    // Phase 3: Post-scan automatic centroid merge pass
    let mut merged_away: Vec<bool> = vec![false; clusters.len()];
    for i in 0..clusters.len() {
        if merged_away[i] { continue; }
        for j in (i + 1)..clusters.len() {
            if merged_away[j] { continue; }
            if cosine_sim(&clusters[i].centroid, &clusters[j].centroid) >= 0.42 {
                let target_pid = clusters[i].person_id;
                let source_pid = clusters[j].person_id;
                if people_repo.merge_people(source_pid, target_pid).is_ok() {
                    let (left, right) = clusters.split_at_mut(j);
                    left[i].merge_from(&mut right[0]);
                    merged_away[j] = true;
                }
            }
        }
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn ultraface_and_arcface_models_run_in_pure_rust() {
        let mod_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("assets").join("models");
        let det_p = mod_dir.join(FACE_MODEL_FILENAME);
        if det_p.is_file() {
            let det = FaceDetector::load(&det_p).expect("UltraFace should load");
            let dummy = DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 240, Rgb([128, 128, 128])));
            let faces = det.detect(&dummy, 0.80).expect("UltraFace inference should succeed");
            assert!(faces.is_empty());
        }
        let rec_p = mod_dir.join(FACE_REC_FILENAME);
        if rec_p.is_file() {
            let rec = FaceRecognizer::load(&rec_p).expect("ArcFace MobileFaceNet should load");
            let dummy = DynamicImage::ImageRgb8(RgbImage::from_pixel(112, 112, Rgb([120, 140, 160])));
            let emb = rec.embed(&dummy).expect("ArcFace embedding should succeed");
            assert_eq!(emb.len(), 512);
            let norm: f32 = emb.iter().map(|x| x * x).sum::<f32>().sqrt();
            assert!((norm - 1.0).abs() < 0.01);
        }
    }
}
