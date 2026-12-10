use image::imageops::FilterType;
use image::DynamicImage;
use lumina_db::{LibraryScope, MediaRepository, PeopleRepository};
use lumina_media::{apply_exif_orientation, extract_exif_metadata, reverse_geocode_offline};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tract_onnx::prelude::*;

pub const FACE_MODEL_FILENAME: &str = "version-RFB-320.onnx";
const INPUT_W: usize = 320;
const INPUT_H: usize = 240;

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
}

type RunnableModel = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

pub struct FaceDetector {
    model: RunnableModel,
}

pub fn find_face_model(extra_dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets").join("models").join(FACE_MODEL_FILENAME));
            candidates.push(dir.join("models").join(FACE_MODEL_FILENAME));
        }
    }
    for d in extra_dirs {
        candidates.push(d.join(FACE_MODEL_FILENAME));
    }
    candidates.push(PathBuf::from("assets").join("models").join(FACE_MODEL_FILENAME));
    candidates.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photo_Studio_Rust\assets\models").join(FACE_MODEL_FILENAME));
    candidates.into_iter().find(|p| p.is_file())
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

impl FaceDetector {
    pub fn load(model_path: &Path) -> Result<Self, String> {
        let model = tract_onnx::onnx()
            .model_for_path(model_path)
            .map_err(|e| format!("UltraFace load error: {e}"))?
            .with_input_fact(0, InferenceFact::dt_shape(f32::datum_type(), tvec!(1, 3, INPUT_H, INPUT_W)))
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
        let resized = img.resize_exact(INPUT_W as u32, INPUT_H as u32, FilterType::Triangle).to_rgb8();

        // UltraFace expects NCHW RGB normalized to (px - 127.0) / 128.0
        let plane = INPUT_W * INPUT_H;
        let mut data = vec![0.0_f32; 3 * plane];
        for y in 0..INPUT_H {
            for x in 0..INPUT_W {
                let px = resized.get_pixel(x as u32, y as u32).0;
                let idx = y * INPUT_W + x;
                data[idx] = (px[0] as f32 - 127.0) / 128.0;
                data[plane + idx] = (px[1] as f32 - 127.0) / 128.0;
                data[2 * plane + idx] = (px[2] as f32 - 127.0) / 128.0;
            }
        }

        let input = tract_ndarray::Array4::from_shape_vec((1, 3, INPUT_H, INPUT_W), data)
            .map_err(|e| format!("tensor shape: {e}"))?;
        let outputs = self
            .model
            .run(tvec!(input.into_tensor().into()))
            .map_err(|e| format!("UltraFace run error: {e}"))?;

        if outputs.len() < 2 {
            return Ok(Vec::new());
        }

        let scores_view = outputs[0].to_array_view::<f32>().map_err(|e| e.to_string())?;
        let boxes_view = outputs[1].to_array_view::<f32>().map_err(|e| e.to_string())?;
        let scores_sl: Vec<f32> = scores_view.iter().copied().collect();
        let boxes_sl: Vec<f32> = boxes_view.iter().copied().collect();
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
            if fw * orig_w >= 20.0 && fh * orig_h >= 20.0 {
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

pub fn compute_face_descriptor(crop: &DynamicImage) -> Vec<f32> {
    let gray = crop.resize_exact(16, 16, FilterType::Triangle).to_luma8();
    let mut vec = Vec::with_capacity(128);
    let mut luma_cells = [0.0_f32; 64];
    let mut mean = 0.0_f32;
    for by in 0..8 {
        for bx in 0..8 {
            let mut s = 0.0_f32;
            for dy in 0..2 {
                for dx in 0..2 {
                    s += gray.get_pixel((bx * 2 + dx) as u32, (by * 2 + dy) as u32).0[0] as f32;
                }
            }
            let v = s / 4.0;
            luma_cells[by * 8 + bx] = v;
            mean += v;
        }
    }
    mean /= 64.0;
    let var = luma_cells.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / 64.0;
    let std = var.sqrt().max(1.0);
    for v in luma_cells {
        vec.push((v - mean) / std);
    }
    for by in 0..8 {
        for bx in 0..8 {
            let cx = (bx * 2 + 1).min(14) as u32;
            let cy = (by * 2 + 1).min(14) as u32;
            let gx = gray.get_pixel(cx + 1, cy).0[0] as f32 - gray.get_pixel(cx - 1, cy).0[0] as f32;
            let gy = gray.get_pixel(cx, cy + 1).0[0] as f32 - gray.get_pixel(cx, cy - 1).0[0] as f32;
            vec.push((gx * gx + gy * gy).sqrt() / 255.0);
        }
    }
    let norm = vec.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    for x in &mut vec {
        *x /= norm;
    }
    vec
}

fn cosine_sim(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() { return 0.0; }
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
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

    let Some(model_path) = find_face_model(extra_model_dirs) else {
        return summary;
    };
    let Ok(detector) = FaceDetector::load(&model_path) else {
        return summary;
    };
    summary.model_found = true;

    let Ok(unscanned) = people_repo.list_unscanned_face_photos() else {
        return summary;
    };
    let mut known_clusters: Vec<(i64, Vec<f32>)> = people_repo.list_person_embeddings().unwrap_or_default();
    let total = unscanned.len();

    for (idx, item) in unscanned.iter().enumerate() {
        if cancel_flag.load(Ordering::Relaxed) { break; }
        on_progress(idx + 1, total.max(1), &item.original_filename);
        let p = PathBuf::from(&item.file_path);
        if let Ok(img) = image::open(&p) {
            let img = apply_exif_orientation(img, item.orientation);
            let iw = img.width();
            let ih = img.height();
            if let Ok(faces) = detector.detect(&img, 0.78) {
                for (f_i, f) in faces.iter().enumerate() {
                    let pad_x = f.w * 0.18;
                    let pad_y = f.h * 0.18;
                    let cx = ((f.x - pad_x).max(0.0) * iw as f32) as u32;
                    let cy = ((f.y - pad_y).max(0.0) * ih as f32) as u32;
                    let cw = (((f.w + pad_x * 2.0) * iw as f32) as u32).min(iw.saturating_sub(cx)).max(16);
                    let ch = (((f.h + pad_y * 2.0) * ih as f32) as u32).min(ih.saturating_sub(cy)).max(16);
                    let crop = img.crop_imm(cx, cy, cw, ch);
                    let desc = compute_face_descriptor(&crop);

                    let mut best_person: Option<(i64, f32)> = None;
                    for (pid, emb) in &known_clusters {
                        let sim = cosine_sim(&desc, emb);
                        if sim >= 0.80 && best_person.map(|(_, bs)| sim > bs).unwrap_or(true) {
                            best_person = Some((*pid, sim));
                        }
                    }
                    let person_id = if let Some((pid, _)) = best_person {
                        pid
                    } else if let Ok(new_pid) = people_repo.create_person(None, "person", None) {
                        summary.people_created += 1;
                        new_pid
                    } else {
                        continue;
                    };

                    let crop_name = format!("face_{}_{}.jpg", item.id, f_i);
                    let crop_path = face_cache_dir.join(&crop_name);
                    let thumb = crop.resize_exact(160, 160, FilterType::Triangle);
                    let _ = thumb.save(&crop_path);

                    if people_repo.insert_detected_face(
                        item.id,
                        (f.x, f.y, f.w, f.h),
                        f.score,
                        &desc,
                        "ultraface-rust-v1",
                        person_id,
                        &crop_name,
                    ).is_ok() {
                        known_clusters.push((person_id, desc));
                        summary.faces_found += 1;
                    }
                }
            }
        }
        let _ = people_repo.mark_faces_scanned(item.id, "ultraface-rust-v1");
        summary.photos_scanned += 1;
    }

    summary
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    #[test]
    fn ultraface_model_loads_and_runs_in_pure_rust() {
        let model_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("models")
            .join(FACE_MODEL_FILENAME);
        if !model_path.is_file() {
            return;
        }
        let det = FaceDetector::load(&model_path).expect("UltraFace should load with tract-onnx");
        let dummy = DynamicImage::ImageRgb8(RgbImage::from_pixel(320, 240, Rgb([128, 128, 128])));
        let faces = det.detect(&dummy, 0.78).expect("UltraFace inference should succeed");
        assert!(faces.is_empty());
    }
}
