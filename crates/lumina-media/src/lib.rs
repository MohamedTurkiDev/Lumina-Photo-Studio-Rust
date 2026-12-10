pub mod creations;
pub mod editor;
pub mod error;
pub mod exif;
pub mod geocoder;
pub mod formats;
pub mod hashing;
pub mod importer;
pub mod thumbnails;
pub mod video_editor;

pub use creations::{create_animated_gif, create_collage, create_highlight_video};
pub use editor::{render_edited_image, EditRecipe, COLOR_PRESETS};
pub use video_editor::{extract_video_frame, ffmpeg_available, trim_video};
pub use error::{MediaError, MediaResult};
pub use exif::{extract_exif_metadata, format_unix_timestamp, ExifMetadata};
pub use geocoder::reverse_geocode_offline;
pub use formats::{apply_exif_orientation, classify_extension, find_local_tool, MediaKind};
pub use hashing::{compute_dhash, compute_quality_score, compute_sha256, hamming_distance};
pub use importer::{discover_media_files, ImportSummary, MediaImportEngine};
pub use thumbnails::ThumbnailEngine;

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgb, RgbImage};
    use lumina_db::{run_migrations, Database, LibraryScope, MediaRepository};
    use std::sync::atomic::AtomicBool;
    use tempfile::tempdir;

    fn make_test_photo(path: &std::path::Path, seed: u8) {
        let mut img = RgbImage::new(160, 120);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = Rgb([
                ((x as u8).wrapping_add(seed)),
                ((y as u8).wrapping_mul(2)),
                120,
            ]);
        }
        DynamicImage::ImageRgb8(img).save(path).unwrap();
    }

    #[test]
    fn hashing_thumbs_and_import_pipeline() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("sample.jpg");
        make_test_photo(&src, 10);

        let sha = compute_sha256(&src).unwrap();
        assert_eq!(sha.len(), 64);

        let img = image::open(&src).unwrap();
        let h1 = compute_dhash(&img);
        assert_eq!(hamming_distance(&h1, &h1), Some(0));
        assert!(compute_quality_score(&img) >= 0.0);

        let db = Database::new(dir.path().join("lumina.db")).unwrap();
        run_migrations(&db).unwrap();
        let repo = MediaRepository::new(db);
        let thumbs = ThumbnailEngine::new(dir.path().join("thumbs"), 256).unwrap();
        let importer = MediaImportEngine::new(repo.clone(), thumbs);

        let cancel = AtomicBool::new(false);
        let summary = importer
            .run_import(&[src.clone()], "index", None, &cancel, |_, _, _| {})
            .unwrap();
        assert_eq!(summary.imported, 1);
        assert_eq!(repo.list_scope(LibraryScope::Photos, "newest").unwrap().len(), 1);
    }

    #[test]
    fn edit_recipe_python_json_parity_and_render() {
        let dir = tempdir().unwrap();
        let src = dir.path().join("edit_me.jpg");
        make_test_photo(&src, 42);

        let py_json = r#"{"rotate_90": 90, "brightness": 15.0, "preset": "Vivid", "vignette": 20.0}"#;
        let recipe: EditRecipe = serde_json::from_str(py_json).unwrap();
        assert!(!recipe.is_identity());
        assert_eq!(recipe.rotate_90, 90);

        let rendered = render_edited_image(&src, &recipe, Some(200)).unwrap();
        // Original 160x120 rotated 90 degrees -> 120x160
        assert_eq!(rendered.width(), 120);
        assert_eq!(rendered.height(), 160);
    }

    #[test]
    fn creations_collage_and_gif_export() {
        let dir = tempdir().unwrap();
        let p1 = dir.path().join("a.jpg");
        let p2 = dir.path().join("b.jpg");
        make_test_photo(&p1, 1);
        make_test_photo(&p2, 99);
        let col_out = dir.path().join("collage.jpg");
        let gif_out = dir.path().join("anim.gif");
        create_collage(&[p1.clone(), p2.clone()], &col_out, 2, 120, 8).unwrap();
        create_animated_gif(&[p1, p2], &gif_out, 120, 250).unwrap();
        assert!(col_out.exists() && std::fs::metadata(&col_out).unwrap().len() > 100);
        assert!(gif_out.exists() && std::fs::metadata(&gif_out).unwrap().len() > 100);
    }
}