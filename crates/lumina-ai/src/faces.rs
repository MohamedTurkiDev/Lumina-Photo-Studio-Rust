use image::imageops::FilterType;
use image::DynamicImage;
use lumina_db::{LibraryScope, MediaRepository, PeopleRepository};
use lumina_media::{apply_exif_orientation, extract_exif_metadata, reverse_geocode_offline};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tract_onnx::prelude::*;

pub const FACE_MODEL_FILENAME: &str = "version-RFB-320.onnx";
pub const FACE_REC_FILENAME: &str = "w600k_mbf.onnx";
const DET_W: usize = 320;
const DET_H: usize = 240;
const REC_SIZE: usize = 112;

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
    candidates.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photo_Studio_Rust\assets\models").join(filename));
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
            if fw * orig_w >= 28.0 && fh * orig_h >= 28.0 {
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
    samples: Vec<Vec<f32>>,
}

impl PersonCluster {
    fn recompute_centroid(&mut self) {
        if self.samples.is_empty() { return; }
        let dim = self.samples[0].len();
        let mut sum = vec![0.0_f32; dim];
        for s in &self.samples {
            if s.len() == dim {
                for (acc, &v) in sum.iter_mut().zip(s.iter()) {
                    *acc += v;
                }
            }
        }
        l2_normalize(&mut sum);
        self.centroid = sum;
    }

    fn similarity(&self, emb: &[f32]) -> f32 {
        let c_sim = cosine_sim(&self.centroid, emb);
        let best_sample = self.samples.iter().map(|s| cosine_sim(s, emb)).fold(0.0_f32, f32::max);
        c_sim.max(best_sample * 0.96)
    }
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

    // Phase 1: EXIF GPS & offline city labels
    if let Ok(all_photos) = media_repo.list_scope(LibraryScope::Photos, "newest") {
        let need_gps: Vec<_> = all_photos
            .into_iter()
            .filter(|m| m.gps_lat.is_none() || m.location_label.is_none())
            .collect();
        let tot = need_gps.len();
        for (i, m) in need_gps.iter().enumerate() {
            if cancel_flag.load(Ordering::Relaxed) { return summary; }
            if i % 5 == 0 {
                on_progress(i + 1, tot.max(1), &format!("GPS ({}/{})", i + 1, tot));
            }
            if let (Some(lat), Some(lon)) = (m.gps_lat, m.gps_lon) {
                if m.location_label.is_none() {
                    let lbl = reverse_geocode_offline(lat, lon);
                    if media_repo.update_media_exif(m.id, None, None, None, Some(lat), Some(lon), m.orientation, Some(&lbl)).is_ok() {
                        summary.gps_updated += 1;
                    }
                }
                continue;
            }
            let p = PathBuf::from(&m.file_path);
            if !p.is_file() { continue; }
            let exif = extract_exif_metadata(&p);
            if let (Some(lat), Some(lon)) = (exif.gps_lat, exif.gps_lon) {
                let lbl = reverse_geocode_offline(lat, lon);
                if media_repo.update_media_exif(
                    m.id,
                    exif.date_taken.as_deref(),
                    exif.camera_make.as_deref(),
                    exif.camera_model.as_deref(),
                    Some(lat),
                    Some(lon),
                    if exif.orientation > 0 { exif.orientation } else { m.orientation },
                    Some(&lbl),
                ).is_ok() {
                    summary.gps_updated += 1;
                }
            }
        }
    }

    // Phase 2: UltraFace Detection + ArcFace MobileFaceNet 512-d Recognition
    let Some(det_path) = find_face_model(extra_model_dirs) else {
        return summary;
    };
    let Ok(detector) = FaceDetector::load(&det_path) else {
        return summary;
    };
    summary.model_found = true;

    let recognizer = find_face_recognizer(extra_model_dirs).and_then(|p| FaceRecognizer::load(&p).ok());
    let Some(recognizer) = recognizer else {
        return summary;
    };
    summary.arcface_active = true;

    let Ok(unscanned) = people_repo.list_unscanned_face_photos() else {
        return summary;
    };

    // Load existing ArcFace clusters grouped by person_id
    let mut by_pid: HashMap<i64, Vec<Vec<f32>>> = HashMap::new();
    for (pid, emb) in people_repo.list_person_embeddings().unwrap_or_default() {
        if emb.len() == 512 {
            by_pid.entry(pid).or_default().push(emb);
        }
    }
    let mut clusters: Vec<PersonCluster> = by_pid
        .into_iter()
        .map(|(person_id, samples)| {
            let mut c = PersonCluster { person_id, centroid: Vec::new(), samples };
            c.recompute_centroid();
            c
        })
        .collect();

    let total = unscanned.len();
    const MATCH_THRESHOLD: f32 = 0.36;

    for (idx, item) in unscanned.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) { break; }
        on_progress(idx + 1, total.max(1), &item.original_filename);
        let p = PathBuf::from(&item.file_path);
        if let Ok(img) = image::open(&p) {
            let img = apply_exif_orientation(img, item.orientation);
            let iw = img.width();
            let ih = img.height();
            if let Ok(faces) = detector.detect(&img, 0.82) {
                for (f_i, f) in faces.iter().enumerate() {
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

                    let mut best_idx: Option<(usize, f32)> = None;
                    for (ci, cl) in clusters.iter().enumerate() {
                        let sim = cl.similarity(&emb);
                        if sim >= MATCH_THRESHOLD && best_idx.map(|(_, bs)| sim > bs).unwrap_or(true) {
                            best_idx = Some((ci, sim));
                        }
                    }

                    let (person_id, cluster_idx) = if let Some((ci, _)) = best_idx {
                        (clusters[ci].person_id, ci)
                    } else if let Ok(new_pid) = people_repo.create_person(None, "person", None) {
                        summary.people_created += 1;
                        clusters.push(PersonCluster { person_id: new_pid, centroid: emb.clone(), samples: Vec::new() });
                        (new_pid, clusters.len() - 1)
                    } else {
                        continue;
                    };

                    let crop_name = format!("face_{}_{}.jpg", item.id, f_i);
                    let crop_path = face_cache_dir.join(&crop_name);
                    let thumb = avatar_crop.resize_exact(160, 160, FilterType::Triangle);
                    let _ = thumb.save(&crop_path);

                    if people_repo.insert_detected_face(
                        item.id,
                        (f.x, f.y, f.w, f.h),
                        f.score,
                        &emb,
                        "arcface-mbf-v1",
                        person_id,
                        &crop_name,
                    ).is_ok() {
                        clusters[cluster_idx].samples.push(emb);
                        clusters[cluster_idx].recompute_centroid();
                        summary.faces_found += 1;
                    }
                }
            }
        }
        let _ = people_repo.mark_faces_scanned(item.id, "arcface-mbf-v1");
        summary.photos_scanned += 1;
    }

    // Phase 3: Post-scan automatic centroid merge pass to collapse any split clusters
    let mut merged_away: Vec<bool> = vec![false; clusters.len()];
    for i in 0..clusters.len() {
        if merged_away[i] { continue; }
        for j in (i + 1)..clusters.len() {
            if merged_away[j] { continue; }
            if cosine_sim(&clusters[i].centroid, &clusters[j].centroid) >= 0.42 {
                let target_pid = clusters[i].person_id;
                let source_pid = clusters[j].person_id;
                if people_repo.merge_people(source_pid, target_pid).is_ok() {
                    let moved = std::mem::take(&mut clusters[j].samples);
                    clusters[i].samples.extend(moved);
                    clusters[i].recompute_centroid();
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
