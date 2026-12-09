use crate::error::MediaResult;
use image::{imageops::FilterType, DynamicImage};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

/// Streams file in 64 KB chunks so even 4K videos use minimal RAM.
pub fn compute_sha256(path: &Path) -> MediaResult<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{:02x}", b);
    }
    Ok(hex)
}

/// 64-bit difference hash (9x8 grayscale gradient), hex-encoded (16 chars).
pub fn compute_dhash(img: &DynamicImage) -> String {
    let gray = img.resize_exact(9, 8, FilterType::Triangle).into_luma8();
    let mut bits: u64 = 0;
    let mut bit_idx = 0u32;
    for y in 0..8 {
        for x in 0..8 {
            let left = gray.get_pixel(x, y)[0];
            let right = gray.get_pixel(x + 1, y)[0];
            if left > right {
                bits |= 1u64 << bit_idx;
            }
            bit_idx += 1;
        }
    }
    format!("{:016x}", bits)
}

pub fn hamming_distance(hex_a: &str, hex_b: &str) -> Option<u32> {
    let a = u64::from_str_radix(hex_a.trim(), 16).ok()?;
    let b = u64::from_str_radix(hex_b.trim(), 16).ok()?;
    Some((a ^ b).count_ones())
}

/// Fast Laplacian-variance sharpness estimate (0..100+ scale) on a 256px proxy.
pub fn compute_quality_score(img: &DynamicImage) -> f64 {
    let proxy = img.thumbnail(256, 256).into_luma8();
    let (w, h) = proxy.dimensions();
    if w < 3 || h < 3 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut count = 0.0f64;
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let c = proxy.get_pixel(x, y)[0] as f64;
            let lap = proxy.get_pixel(x - 1, y)[0] as f64
                + proxy.get_pixel(x + 1, y)[0] as f64
                + proxy.get_pixel(x, y - 1)[0] as f64
                + proxy.get_pixel(x, y + 1)[0] as f64
                - 4.0 * c;
            sum += lap;
            sum_sq += lap * lap;
            count += 1.0;
        }
    }
    let mean = sum / count;
    let var = (sum_sq / count) - mean * mean;
    (var.max(0.0).sqrt() * 2.0).min(150.0)
}