use crate::error::MediaResult;
use image::{codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ThumbnailEngine {
    cache_dir: PathBuf,
    max_dim: u32,
}

impl ThumbnailEngine {
    pub fn new(cache_dir: impl AsRef<Path>, max_dim: u32) -> MediaResult<Self> {
        let cache_dir = cache_dir.as_ref().to_path_buf();
        fs::create_dir_all(&cache_dir)?;
        Ok(Self {
            cache_dir,
            max_dim: max_dim.clamp(128, 640),
        })
    }

    pub fn relpath_for(&self, sha256: &str) -> String {
        let prefix = if sha256.len() >= 2 { &sha256[..2] } else { "00" };
        format!("{prefix}/{sha256}.jpg")
    }

    pub fn resolve_path(&self, relpath: &str) -> PathBuf {
        self.cache_dir.join(relpath)
    }

    pub fn generate_from_image(&self, img: &DynamicImage, sha256: &str) -> MediaResult<String> {
        let rel = self.relpath_for(sha256);
        let dest = self.resolve_path(&rel);
        if dest.exists() {
            return Ok(rel);
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let thumb = img.resize(self.max_dim, self.max_dim, FilterType::Triangle);
        let rgb = thumb.to_rgb8();
        let file = File::create(&dest)?;
        let mut writer = BufWriter::new(file);
        let mut encoder = JpegEncoder::new_with_quality(&mut writer, 82);
        encoder.encode_image(&rgb)?;
        Ok(rel)
    }
}
