use crate::error::{LuminaError, Result};
use std::path::Path;

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} B", bytes)
    } else {
        format!("{:.1} {}", val, UNITS[idx])
    }
}

#[cfg(windows)]
pub fn reveal_in_explorer(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(LuminaError::InvalidInput(format!("Missing path: {}", path.display())));
    }
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_in_explorer(_path: &Path) -> Result<()> {
    Err(LuminaError::Platform("Explorer reveal is Windows-only".into()))
}

#[cfg(windows)]
pub fn set_as_desktop_wallpaper(path: &Path) -> Result<()> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    if !path.exists() {
        return Err(LuminaError::InvalidInput(format!("Missing wallpaper: {}", path.display())));
    }
    let mut wide: Vec<u16> = OsStr::new(path.as_os_str()).encode_wide().collect();
    wide.push(0);
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            wide.as_mut_ptr() as *mut core::ffi::c_void,
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok == 0 {
        return Err(LuminaError::Platform("SystemParametersInfoW failed".into()));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set_as_desktop_wallpaper(_path: &Path) -> Result<()> {
    Err(LuminaError::Platform("Wallpaper API is Windows-only".into()))
}