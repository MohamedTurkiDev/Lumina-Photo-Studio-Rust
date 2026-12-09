use crate::error::MediaResult;
use crate::formats::{classify_extension, MediaKind};
use crate::hashing::{compute_dhash, compute_quality_score, compute_sha256};
use crate::thumbnails::ThumbnailEngine;
use lumina_db::{MediaRepository, NewMediaItem};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Default, Clone)]
pub struct ImportSummary {
    pub total: usize,
    pub imported: usize,
    pub skipped: usize,
    pub errors: usize,
    pub cancelled: bool,
}

pub fn discover_media_files(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        if root.is_file() {
            if classify_extension(root).is_some() {
                out.push(root.clone());
            }
        } else if root.is_dir() {
            for entry in WalkDir::new(root).follow_links(false).into_iter().filter_map(|e| e.ok()) {
                if entry.file_type().is_file() && classify_extension(entry.path()).is_some() {
                    out.push(entry.into_path());
                }
            }
        }
    }
    out
}

fn safe_unique_dest(dest_dir: &Path, filename: &str) -> PathBuf {
    let base = dest_dir.join(filename);
    if !base.exists() {
        return base;
    }
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("");
    for i in 1..10_000 {
        let cand = if ext.is_empty() {
            dest_dir.join(format!("{stem}_{i}"))
        } else {
            dest_dir.join(format!("{stem}_{i}.{ext}"))
        };
        if !cand.exists() {
            return cand;
        }
    }
    dest_dir.join(format!("{stem}_copy"))
}

pub struct MediaImportEngine {
    repo: MediaRepository,
    thumbs: ThumbnailEngine,
}

impl MediaImportEngine {
    pub fn new(repo: MediaRepository, thumbs: ThumbnailEngine) -> Self {
        Self { repo, thumbs }
    }

    pub fn run_import<F>(
        &self,
        sources: &[PathBuf],
        import_mode: &str,
        managed_dir: Option<&Path>,
        cancel_flag: &AtomicBool,
        mut on_progress: F,
    ) -> MediaResult<ImportSummary>
    where
        F: FnMut(usize, usize, &str),
    {
        let files = discover_media_files(sources);
        let mut summary = ImportSummary {
            total: files.len(),
            ..Default::default()
        };

        for (idx, src) in files.iter().enumerate() {
            if cancel_flag.load(Ordering::Relaxed) {
                summary.cancelled = true;
                break;
            }
            let fname = src.file_name().and_then(|s| s.to_str()).unwrap_or("unknown");
            on_progress(idx + 1, summary.total, fname);

            let Some(kind) = classify_extension(src) else {
                summary.skipped += 1;
                continue;
            };

            let target_path = if import_mode == "copy" {
                let Some(dest_dir) = managed_dir else {
                    summary.errors += 1;
                    continue;
                };
                fs::create_dir_all(dest_dir)?;
                let dest = safe_unique_dest(dest_dir, fname);
                if fs::copy(src, &dest).is_err() {
                    summary.errors += 1;
                    continue;
                }
                dest
            } else {
                src.clone()
            };

            let target_str = target_path.to_string_lossy().into_owned();
            if self.repo.path_exists(&target_str)? {
                summary.skipped += 1;
                continue;
            }

            let Ok(meta) = fs::metadata(&target_path) else {
                summary.errors += 1;
                continue;
            };
            let file_size = meta.len() as i64;
            let file_mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);

            let Ok(sha256) = compute_sha256(&target_path) else {
                summary.errors += 1;
                continue;
            };

            let (width, height, phash, quality, thumb_rel) = if kind == MediaKind::Photo {
                match image::open(&target_path) {
                    Ok(img) => {
                        let (w, h) = (img.width() as i32, img.height() as i32);
                        let dh = compute_dhash(&img);
                        let q = compute_quality_score(&img);
                        let tr = self.thumbs.generate_from_image(&img, &sha256).ok();
                        (Some(w), Some(h), Some(dh), q, tr)
                    }
                    Err(_) => {
                        summary.errors += 1;
                        continue;
                    }
                }
            } else {
                (None, None, None, 0.0, None)
            };

            let item = NewMediaItem {
                file_path: target_str,
                original_filename: fname.to_string(),
                media_type: if kind == MediaKind::Photo { "photo" } else { "video" }.into(),
                mime_type: None,
                file_size,
                sha256,
                phash,
                width,
                height,
                duration_ms: None,
                date_taken: "2026-01-01 00:00:00".into(),
                file_mtime,
                camera_make: None,
                camera_model: None,
                gps_lat: None,
                gps_lon: None,
                orientation: 1,
                import_mode: if import_mode == "copy" { "copy" } else { "index" }.into(),
                thumb_relpath: thumb_rel,
                quality_score: quality,
            };

            if self.repo.insert_media(&item).is_ok() {
                summary.imported += 1;
            } else {
                summary.errors += 1;
            }
        }
        Ok(summary)
    }
}