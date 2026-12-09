use lumina_media::compute_sha256;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ModelInfo {
    pub filename: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

pub struct OfflineModelRegistry {
    search_dirs: Vec<PathBuf>,
}

impl OfflineModelRegistry {
    pub fn new(extra_dirs: Vec<PathBuf>) -> Self {
        let mut dirs = extra_dirs;
        if let Ok(exe) = std::env::current_exe() {
            if let Some(p) = exe.parent() {
                dirs.push(p.join("models"));
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Lumina Photo Studio").join("models"));
        }
        dirs.push(PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photos_Project\models"));
        Self { search_dirs: dirs }
    }

    pub fn resolve(&self, filename: &str) -> Option<PathBuf> {
        for dir in &self.search_dirs {
            let cand = dir.join(filename);
            if cand.is_file() {
                return Some(cand);
            }
        }
        None
    }

    pub fn verify_sha256(&self, path: &Path, expected_hex: &str) -> bool {
        compute_sha256(path)
            .map(|h| h.eq_ignore_ascii_case(expected_hex.trim()))
            .unwrap_or(false)
    }

    pub fn list_available(&self) -> Vec<ModelInfo> {
        const KNOWN: &[&str] = &[
            "clip_vision_int8.onnx",
            "clip_text_int8.onnx",
            "clip_vocab.json",
            "clip_merges.txt",
            "face_detection_yunet_2023mar.onnx",
            "face_recognition_sface_2021dec.onnx",
            "yolov8n.onnx",
            "ch_PP-OCRv4_det_infer.onnx",
            "ch_PP-OCRv4_rec_infer.onnx",
        ];
        let mut out = Vec::new();
        for &name in KNOWN {
            if let Some(p) = self.resolve(name) {
                let sz = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                out.push(ModelInfo { filename: name.into(), path: p, size_bytes: sz });
            }
        }
        out
    }
}