use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    Photo,
    Video,
}

pub fn classify_extension(path: &Path) -> Option<MediaKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "tif" | "tiff" | "gif" | "heic" | "heif" => Some(MediaKind::Photo),
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "3gp" => Some(MediaKind::Video),
        _ => None,
    }
}

pub fn find_local_tool(tool_name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) && !tool_name.ends_with(".exe") {
        format!("{tool_name}.exe")
    } else {
        tool_name.to_string()
    };

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [dir.join("bin").join(&exe_name), dir.join(&exe_name)] {
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    let py_bin = PathBuf::from(r"C:\Users\Kastich\Desktop\Lumina_Photos_Project\bin").join(&exe_name);
    if py_bin.is_file() {
        return Some(py_bin);
    }
    None
}
pub fn apply_exif_orientation(img: image::DynamicImage, orientation: i32) -> image::DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}
