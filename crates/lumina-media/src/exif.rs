use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct ExifMetadata {
    pub date_taken: Option<String>,
    pub camera_make: Option<String>,
    pub camera_model: Option<String>,
    pub gps_lat: Option<f64>,
    pub gps_lon: Option<f64>,
    pub orientation: i32,
}

fn read_u16(data: &[u8], off: usize, le: bool) -> Option<u16> {
    if off + 2 > data.len() { return None; }
    Some(if le { u16::from_le_bytes([data[off], data[off + 1]]) } else { u16::from_be_bytes([data[off], data[off + 1]]) })
}

fn read_u32(data: &[u8], off: usize, le: bool) -> Option<u32> {
    if off + 4 > data.len() { return None; }
    Some(if le {
        u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
    } else {
        u32::from_be_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
    })
}

fn read_ascii(data: &[u8], tiff: usize, entry: usize, count: usize, le: bool) -> Option<String> {
    if count == 0 || count > 256 { return None; }
    let start = if count <= 4 {
        entry + 8
    } else {
        tiff.checked_add(read_u32(data, entry + 8, le)? as usize)?
    };
    if start + count > data.len() { return None; }
    let raw = &data[start..start + count];
    let trimmed = raw.split(|&b| b == 0).next().unwrap_or(raw);
    let s = String::from_utf8_lossy(trimmed).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn read_rational_dms(data: &[u8], tiff: usize, entry: usize, le: bool) -> Option<f64> {
    let off = tiff.checked_add(read_u32(data, entry + 8, le)? as usize)?;
    if off + 24 > data.len() { return None; }
    let mut vals = [0.0_f64; 3];
    for i in 0..3 {
        let num = read_u32(data, off + i * 8, le)? as f64;
        let den = read_u32(data, off + i * 8 + 4, le)? as f64;
        if den == 0.0 { return None; }
        vals[i] = num / den;
    }
    let deg = vals[0] + vals[1] / 60.0 + vals[2] / 3600.0;
    if deg.is_finite() { Some(deg) } else { None }
}

fn normalize_exif_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() < 10 { return None; }
    let bytes = s.as_bytes();
    if bytes.len() >= 19 && bytes[4] == b':' && bytes[7] == b':' {
        let y = &s[0..4];
        let m = &s[5..7];
        let d = &s[8..10];
        let t = &s[11..19];
        if y != "0000" {
            return Some(format!("{y}-{m}-{d} {t}"));
        }
    }
    None
}

fn parse_tiff_exif(data: &[u8], tiff: usize) -> ExifMetadata {
    let mut out = ExifMetadata { orientation: 1, ..Default::default() };
    if tiff + 8 > data.len() { return out; }
    let le = if &data[tiff..tiff + 2] == b"II" {
        true
    } else if &data[tiff..tiff + 2] == b"MM" {
        false
    } else {
        return out;
    };
    let Some(ifd0_rel) = read_u32(data, tiff + 4, le) else { return out; };
    let ifd0 = tiff.saturating_add(ifd0_rel as usize);
    let Some(n0) = read_u16(data, ifd0, le) else { return out; };

    let mut exif_ifd_off: Option<usize> = None;
    let mut gps_ifd_off: Option<usize> = None;
    let mut fallback_dt: Option<String> = None;

    for i in 0..(n0 as usize).min(128) {
        let e = ifd0 + 2 + i * 12;
        if e + 12 > data.len() { break; }
        let Some(tag) = read_u16(data, e, le) else { break; };
        let count = read_u32(data, e + 4, le).unwrap_or(0) as usize;
        match tag {
            0x010F => out.camera_make = read_ascii(data, tiff, e, count, le),
            0x0110 => out.camera_model = read_ascii(data, tiff, e, count, le),
            0x0112 => {
                if let Some(ori) = read_u16(data, e + 8, le) {
                    if (1..=8).contains(&ori) { out.orientation = ori as i32; }
                }
            }
            0x0132 => {
                if let Some(s) = read_ascii(data, tiff, e, count, le) {
                    fallback_dt = normalize_exif_date(&s);
                }
            }
            0x8769 => {
                if let Some(rel) = read_u32(data, e + 8, le) {
                    exif_ifd_off = tiff.checked_add(rel as usize);
                }
            }
            0x8825 => {
                if let Some(rel) = read_u32(data, e + 8, le) {
                    gps_ifd_off = tiff.checked_add(rel as usize);
                }
            }
            _ => {}
        }
    }

    if let Some(exif_ifd) = exif_ifd_off {
        if let Some(ne) = read_u16(data, exif_ifd, le) {
            for i in 0..(ne as usize).min(128) {
                let e = exif_ifd + 2 + i * 12;
                if e + 12 > data.len() { break; }
                let Some(tag) = read_u16(data, e, le) else { break; };
                let count = read_u32(data, e + 4, le).unwrap_or(0) as usize;
                if tag == 0x9003 || (tag == 0x9004 && out.date_taken.is_none()) {
                    if let Some(s) = read_ascii(data, tiff, e, count, le) {
                        if let Some(dt) = normalize_exif_date(&s) {
                            out.date_taken = Some(dt);
                        }
                    }
                }
            }
        }
    }
    if out.date_taken.is_none() {
        out.date_taken = fallback_dt;
    }

    if let Some(gps_ifd) = gps_ifd_off {
        if let Some(ng) = read_u16(data, gps_ifd, le) {
            let mut lat_ref = String::new();
            let mut lon_ref = String::new();
            let mut lat_val: Option<f64> = None;
            let mut lon_val: Option<f64> = None;
            for i in 0..(ng as usize).min(64) {
                let e = gps_ifd + 2 + i * 12;
                if e + 12 > data.len() { break; }
                let Some(tag) = read_u16(data, e, le) else { break; };
                let count = read_u32(data, e + 4, le).unwrap_or(0) as usize;
                match tag {
                    0x0001 => if let Some(s) = read_ascii(data, tiff, e, count, le) { lat_ref = s; },
                    0x0002 => lat_val = read_rational_dms(data, tiff, e, le),
                    0x0003 => if let Some(s) = read_ascii(data, tiff, e, count, le) { lon_ref = s; },
                    0x0004 => lon_val = read_rational_dms(data, tiff, e, le),
                    _ => {}
                }
            }
            if let (Some(mut lat), Some(mut lon)) = (lat_val, lon_val) {
                if lat_ref.eq_ignore_ascii_case("S") { lat = -lat.abs(); }
                if lon_ref.eq_ignore_ascii_case("W") { lon = -lon.abs(); }
                if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) && (lat.abs() > 0.0001 || lon.abs() > 0.0001) {
                    out.gps_lat = Some(lat);
                    out.gps_lon = Some(lon);
                }
            }
        }
    }

    out
}

pub fn extract_exif_metadata(path: &Path) -> ExifMetadata {
    let Ok(data) = std::fs::read(path) else {
        return ExifMetadata { orientation: 1, ..Default::default() };
    };
    if data.len() >= 12 && data[0] == 0xFF && data[1] == 0xD8 {
        let mut pos = 2usize;
        while pos + 4 < data.len() {
            if data[pos] != 0xFF { break; }
            let marker = data[pos + 1];
            if marker == 0xDA || marker == 0xD9 { break; }
            let seg_len = u16::from_be_bytes([data[pos + 2], data[pos + 3]]) as usize;
            if seg_len < 2 || pos + 2 + seg_len > data.len() { break; }
            if marker == 0xE1 && seg_len > 14 && &data[pos + 4..pos + 10] == b"Exif\0\0" {
                return parse_tiff_exif(&data, pos + 10);
            }
            pos += 2 + seg_len;
        }
    } else if data.len() >= 8 && (&data[0..2] == b"II" || &data[0..2] == b"MM") {
        return parse_tiff_exif(&data, 0);
    }
    ExifMetadata { orientation: 1, ..Default::default() }
}

pub fn format_unix_timestamp(secs: i64) -> String {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    // Howard Hinnant civil-from-days algorithm
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02}")
}
