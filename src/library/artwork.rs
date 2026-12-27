use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use image::GenericImageView;
use lru::LruCache;
use sha2::{Digest, Sha256};

use crate::config::AppConfig;

/// 4 dominant colors extracted from album artwork in normalized RGB [0.0, 1.0].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmbientPalette {
    pub primary: [f32; 3],
    pub secondary: [f32; 3],
    pub tertiary: [f32; 3],
    pub deep: [f32; 3],
}

impl AmbientPalette {
    /// Warm-to-dark neutral charcoal/midnight fallback palette.
    pub fn neutral_dark() -> Self {
        Self {
            primary: [0.16, 0.17, 0.21],
            secondary: [0.10, 0.12, 0.15],
            tertiary: [0.13, 0.11, 0.12],
            deep: [0.05, 0.06, 0.07],
        }
    }

    pub fn lerp(self, target: Self, t: f32) -> Self {
        let k = t.clamp(0.0, 1.0);
        Self {
            primary: lerp3(self.primary, target.primary, k),
            secondary: lerp3(self.secondary, target.secondary, k),
            tertiary: lerp3(self.tertiary, target.tertiary, k),
            deep: lerp3(self.deep, target.deep, k),
        }
    }
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[derive(Clone)]
pub struct CachedArtwork {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub palette: AmbientPalette,
}

pub struct ArtworkCache {
    lru: LruCache<PathBuf, CachedArtwork>,
    cache_dir: PathBuf,
}

impl ArtworkCache {
    pub fn new(capacity: usize) -> Self {
        let cap = NonZeroUsize::new(capacity.max(16)).unwrap();
        let cache_dir = AppConfig::cache_dir();
        let _ = fs::create_dir_all(&cache_dir);
        Self {
            lru: LruCache::new(cap),
            cache_dir,
        }
    }

    pub fn get_or_extract(&mut self, track_path: &Path, raw_art: Option<&[u8]>) -> Option<CachedArtwork> {
        if let Some(hit) = self.lru.get(track_path) {
            return Some(hit.clone());
        }

        let disk_path = self.thumbnail_path(track_path);
        if disk_path.exists() {
            if let Ok(bytes) = fs::read(&disk_path) {
                if let Some(img) = image::load_from_memory(&bytes).ok() {
                    let palette = extract_palette_from_image(&img);
                    let (rgba, width, height) = build_rounded_square_rgba(&img, 512, 0.052);
                    let item = CachedArtwork {
                        rgba,
                        width,
                        height,
                        palette,
                    };
                    self.lru.put(track_path.to_path_buf(), item.clone());
                    return Some(item);
                }
            }
        }

        let art_bytes = raw_art.map(|b| b.to_vec()).or_else(|| find_sidecar_cover(track_path))?;
        let (thumb_bytes, item) = process_artwork(&art_bytes)?;
        let _ = fs::write(&disk_path, &thumb_bytes);

        self.lru.put(track_path.to_path_buf(), item.clone());
        Some(item)
    }

    fn thumbnail_path(&self, track_path: &Path) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(track_path.to_string_lossy().as_bytes());
        let hash = hex::encode(hasher.finalize());
        self.cache_dir.join(format!("{}.jpg", &hash[..24]))
    }
}

fn find_sidecar_cover(track_path: &Path) -> Option<Vec<u8>> {
    let dir = track_path.parent()?;
    for name in ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "front.png"] {
        let candidate = dir.join(name);
        if candidate.exists() {
            if let Ok(bytes) = fs::read(candidate) {
                return Some(bytes);
            }
        }
    }
    None
}

fn process_artwork(raw: &[u8]) -> Option<(Vec<u8>, CachedArtwork)> {
    let img = image::load_from_memory(raw).ok()?;
    let palette = extract_palette_from_image(&img);

    // Resize large covers to keep RAM and GPU texture uploads lean.
    let resized = if img.width() > 900 || img.height() > 900 {
        img.thumbnail(900, 900)
    } else {
        img
    };

    let mut out = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut out);
    resized
        .to_rgb8()
        .write_to(&mut cursor, image::ImageFormat::Jpeg)
        .ok()?;

    let (rgba, width, height) = build_rounded_square_rgba(&resized, 512, 0.052);
    Some((
        out,
        CachedArtwork {
            rgba,
            width,
            height,
            palette,
        },
    ))
}

/// Center-crop to a crisp square and apply an anti-aliased SDF rounded-rectangle alpha mask
/// so `iced::widget::image` renders true smooth rounded corners (since container clipping
/// in `iced 0.13` only clips to sharp rectangles).
fn build_rounded_square_rgba(
    img: &image::DynamicImage,
    target_size: u32,
    radius_ratio: f32,
) -> (Vec<u8>, u32, u32) {
    let (w, h) = img.dimensions();
    let side = w.min(h).max(1);
    let x0 = (w - side) / 2;
    let y0 = (h - side) / 2;
    let cropped = img.crop_imm(x0, y0, side, side);
    let square = if side != target_size {
        cropped.resize_exact(target_size, target_size, image::imageops::FilterType::Triangle)
    } else {
        cropped
    };

    let mut rgba_img = square.to_rgba8();
    let size = target_size as f32;
    let half = size * 0.5;
    let radius = (size * radius_ratio).clamp(2.0, half);
    let inner = half - radius;

    for y in 0..target_size {
        let py = y as f32 + 0.5 - half;
        for x in 0..target_size {
            let px = x as f32 + 0.5 - half;
            let dx = px.abs() - inner;
            let dy = py.abs() - inner;
            if dx > 0.0 && dy > 0.0 {
                let dist = (dx * dx + dy * dy).sqrt() - radius;
                if dist > 0.5 {
                    rgba_img.get_pixel_mut(x, y)[3] = 0;
                } else if dist > -0.5 {
                    let coverage = (0.5 - dist).clamp(0.0, 1.0);
                    let pixel = rgba_img.get_pixel_mut(x, y);
                    pixel[3] = ((pixel[3] as f32) * coverage).round() as u8;
                }
            }
        }
    }

    (rgba_img.into_raw(), target_size, target_size)
}

#[allow(dead_code)]
pub fn extract_palette_from_bytes(bytes: &[u8]) -> AmbientPalette {
    image::load_from_memory(bytes)
        .map(|img| extract_palette_from_image(&img))
        .unwrap_or_else(|_| AmbientPalette::neutral_dark())
}

/// Fast quantized dominant color extraction with cinematic luminance clamping
/// so white foreground text always stays crisp and readable.
fn extract_palette_from_image(img: &image::DynamicImage) -> AmbientPalette {
    let small = img.thumbnail(48, 48);
    let mut buckets: std::collections::HashMap<(u8, u8, u8), (u64, u64, u64, u64)> =
        std::collections::HashMap::new();

    for (_, _, px) in small.pixels() {
        let [r, g, b, a] = px.0;
        if a < 128 {
            continue;
        }
        // Quantize to 16-step buckets.
        let key = (r >> 4, g >> 4, b >> 4);
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += r as u64;
        entry.2 += g as u64;
        entry.3 += b as u64;
    }

    if buckets.is_empty() {
        return AmbientPalette::neutral_dark();
    }

    let mut ranked: Vec<(u64, [f32; 3])> = buckets
        .into_values()
        .map(|(count, sr, sg, sb)| {
            let c = count.max(1) as f32;
            (
                count,
                [
                    (sr as f32 / c) / 255.0,
                    (sg as f32 / c) / 255.0,
                    (sb as f32 / c) / 255.0,
                ],
            )
        })
        .collect();

    ranked.sort_by(|a, b| b.0.cmp(&a.0));

    let c1 = clamp_cinematic(ranked[0].1, 0.42, 0.16);
    let c2 = clamp_cinematic(
        ranked.get(1).map(|x| x.1).unwrap_or(c1),
        0.34,
        0.12,
    );
    let c3 = clamp_cinematic(
        ranked.get(2).map(|x| x.1).unwrap_or(c2),
        0.26,
        0.09,
    );
    let deep = [c1[0] * 0.22, c1[1] * 0.24, c1[2] * 0.26];

    AmbientPalette {
        primary: c1,
        secondary: c2,
        tertiary: c3,
        deep,
    }
}

fn clamp_cinematic(rgb: [f32; 3], max_lum: f32, min_lum: f32) -> [f32; 3] {
    let lum = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let scale = if lum > max_lum && lum > 0.001 {
        max_lum / lum
    } else if lum < min_lum && lum > 0.001 {
        min_lum / lum
    } else {
        1.0
    };
    [
        (rgb[0] * scale).clamp(0.04, 0.65),
        (rgb[1] * scale).clamp(0.04, 0.65),
        (rgb[2] * scale).clamp(0.04, 0.65),
    ]
}
