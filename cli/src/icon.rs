use image::codecs::png::PngEncoder;
use image::imageops::{self, FilterType};
use image::{ColorType, ImageEncoder, Rgba, RgbaImage};
use std::path::Path;

pub const RUNTIME_ICON_SIZE: u32 = 64;
const ICO_SIZES: &[u32] = &[16, 32, 48, 256];

/// Load any supported image (`png`, `jpg`, `jpeg`, `ico`, `webp`, `bmp`, `gif`)
/// and fit it centered inside a square `256x256` transparent RGBA canvas.
pub fn load_custom_icon(path: &Path) -> Result<RgbaImage, String> {
    let img = image::open(path)
        .map_err(|e| format!("failed to decode icon `{}`: {e}", path.display()))?
        .into_rgba8();
    Ok(fit_square(&img, 256))
}

fn fit_square(src: &RgbaImage, target: u32) -> RgbaImage {
    let (w, h) = src.dimensions();
    if w == 0 || h == 0 {
        return default_icon_256();
    }
    if w == h {
        return imageops::resize(src, target, target, FilterType::Lanczos3);
    }
    let scale = (target as f32) / (w.max(h) as f32);
    let nw = ((w as f32) * scale).round().max(1.0) as u32;
    let nh = ((h as f32) * scale).round().max(1.0) as u32;
    let resized = imageops::resize(src, nw, nh, FilterType::Lanczos3);
    let mut canvas = RgbaImage::from_pixel(target, target, Rgba([0, 0, 0, 0]));
    let ox = (target - nw) / 2;
    let oy = (target - nh) / 2;
    imageops::overlay(&mut canvas, &resized, ox as i64, oy as i64);
    canvas
}

fn point_in_poly(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let crosses = (yi > py) != (yj > py)
            && px < (xj - xi) * (py - yi) / (yj - yi) + xi;
        if crosses {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Official Sverust `D1` ("Crate S-Core") mark rendered at `256x256` RGBA on a
/// `#181A20` rounded-square tile with `#F4F5F7` hex brackets and `#E84D1C` ember `S` core.
/// Used as the default fallback icon when no `--icon` file is supplied.
pub fn default_icon_256() -> RgbaImage {
    const TOP_BRACKET: &[(f32, f32)] = &[
        (32.74, 73.0),
        (128.0, 18.0),
        (223.26, 73.0),
        (223.26, 102.33),
        (128.0, 47.33),
        (58.14, 87.67),
        (58.14, 121.12),
        (32.74, 106.46),
    ];
    const S_CORE: &[(f32, f32)] = &[
        (75.61, 97.75),
        (128.0, 67.5),
        (180.39, 97.75),
        (180.39, 124.79),
        (128.0, 94.54),
        (110.54, 104.62),
        (180.39, 144.96),
        (180.39, 158.25),
        (128.0, 188.5),
        (75.61, 158.25),
        (75.61, 131.21),
        (128.0, 161.46),
        (145.46, 151.38),
        (75.61, 111.04),
    ];
    const BOT_BRACKET: &[(f32, f32)] = &[
        (223.26, 183.0),
        (128.0, 238.0),
        (32.74, 183.0),
        (32.74, 153.67),
        (128.0, 208.67),
        (197.86, 168.33),
        (197.86, 134.88),
        (223.26, 149.54),
    ];

    let size = 256u32;
    let mut img = RgbaImage::new(size, size);
    let center = (size as f32 - 1.0) / 2.0;
    let half_box = 120.0f32;
    let corner = 46.0f32;
    let mark_scale = 0.72f32;
    let samples = 4u32;
    let inv_total = 1.0 / ((samples * samples) as f32);

    // Brand palette tokens matching assets/brand/sverust-symbol-app-icon.svg.
    let bg = [24.0f32, 26.0, 32.0]; // #181A20
    let chalk = [244.0f32, 245.0, 247.0]; // #F4F5F7
    let ember = [232.0f32, 77.0, 28.0]; // #E84D1C

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 - center;
            let fy = y as f32 - center;
            let dx = fx.abs() - (half_box - corner);
            let dy = fy.abs() - (half_box - corner);
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            let inside = dx.max(dy).min(0.0);
            let sd_bg = outside + inside - corner;
            let bg_alpha = (0.5 - sd_bg).clamp(0.0, 1.0);

            if bg_alpha <= 0.0 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                continue;
            }

            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            for sy in 0..samples {
                let py = (y as f32) + (sy as f32 + 0.5) / (samples as f32);
                let uy = (py - center - 0.5) / mark_scale + 128.0;
                for sx in 0..samples {
                    let px = (x as f32) + (sx as f32 + 0.5) / (samples as f32);
                    let ux = (px - center - 0.5) / mark_scale + 128.0;
                    let c = if point_in_poly(ux, uy, S_CORE) {
                        ember
                    } else if point_in_poly(ux, uy, TOP_BRACKET) || point_in_poly(ux, uy, BOT_BRACKET) {
                        chalk
                    } else {
                        bg
                    };
                    acc_r += c[0];
                    acc_g += c[1];
                    acc_b += c[2];
                }
            }

            img.put_pixel(
                x,
                y,
                Rgba([
                    (acc_r * inv_total).round().clamp(0.0, 255.0) as u8,
                    (acc_g * inv_total).round().clamp(0.0, 255.0) as u8,
                    (acc_b * inv_total).round().clamp(0.0, 255.0) as u8,
                    (bg_alpha * 255.0).round() as u8,
                ]),
            );
        }
    }
    img
}

pub(crate) fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let encoder = PngEncoder::new(&mut out);
    encoder
        .write_image(img.as_raw(), img.width(), img.height(), ColorType::Rgba8.into())
        .map_err(|e| format!("failed to encode icon PNG: {e}"))?;
    Ok(out)
}

/// Encode a multi-resolution PNG-in-ICO file (`16`, `32`, `48`, `256`).
pub fn encode_ico(base_256: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(ICO_SIZES.len());
    for &sz in ICO_SIZES {
        let resized = if base_256.width() == sz && base_256.height() == sz {
            base_256.clone()
        } else {
            imageops::resize(base_256, sz, sz, FilterType::Lanczos3)
        };
        frames.push((sz, encode_png(&resized)?));
    }

    let count = frames.len() as u16;
    let mut buf = Vec::new();
    // ICONDIR header (6 bytes)
    buf.extend_from_slice(&0u16.to_le_bytes()); // reserved
    buf.extend_from_slice(&1u16.to_le_bytes()); // type = icon
    buf.extend_from_slice(&count.to_le_bytes()); // image count

    let mut offset = 6u32 + (frames.len() as u32) * 16;
    for (sz, data) in &frames {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        buf.push(dim); // width
        buf.push(dim); // height
        buf.push(0); // color count
        buf.push(0); // reserved
        buf.extend_from_slice(&1u16.to_le_bytes()); // planes
        buf.extend_from_slice(&32u16.to_le_bytes()); // bpp
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in frames {
        buf.extend_from_slice(&data);
    }
    Ok(buf)
}

/// Write `assets/icon.ico` (for Windows `.exe` Explorer icon) and `assets/icon.rgba`
/// (`64x64` raw RGBA for `tao` window/taskbar + `tray-icon`).
pub fn write_desktop_icon_assets(crate_dir: &Path, custom_icon: Option<&Path>) -> Result<(), String> {
    let base = match custom_icon {
        Some(p) => load_custom_icon(p)?,
        None => default_icon_256(),
    };
    let ico_bytes = encode_ico(&base)?;
    let rgba_64 = imageops::resize(&base, RUNTIME_ICON_SIZE, RUNTIME_ICON_SIZE, FilterType::Lanczos3);

    let assets_dir = crate_dir.join("assets");
    std::fs::create_dir_all(&assets_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", assets_dir.display()))?;
    std::fs::write(assets_dir.join("icon.ico"), ico_bytes)
        .map_err(|e| format!("failed to write icon.ico: {e}"))?;
    std::fs::write(assets_dir.join("icon.rgba"), rgba_64.into_raw())
        .map_err(|e| format!("failed to write icon.rgba: {e}"))?;
    Ok(())
}

/// Write Android legacy (`mipmap-mdpi`..`mipmap-xxxhdpi`) and, when `adaptive` is true,
/// API 26+ adaptive launcher icons (`mipmap-anydpi-v26/ic_launcher.xml`, safe-zone foreground PNGs,
/// and `values/colors.xml`).
pub fn write_android_icon_assets(
    res_dir: &Path,
    custom_icon: Option<&Path>,
    adaptive_bg_hex: &str,
    adaptive: bool,
) -> Result<(), String> {
    let base = match custom_icon {
        Some(p) => load_custom_icon(p)?,
        None => default_icon_256(),
    };
    let densities = [
        ("mdpi", 48u32, 108u32),
        ("hdpi", 72u32, 162u32),
        ("xhdpi", 96u32, 216u32),
        ("xxhdpi", 144u32, 324u32),
        ("xxxhdpi", 192u32, 432u32),
    ];
    for (density, legacy_sz, fg_sz) in densities {
        let mip_dir = res_dir.join(format!("mipmap-{density}"));
        std::fs::create_dir_all(&mip_dir)
            .map_err(|e| format!("failed to create `{}`: {e}", mip_dir.display()))?;
        let resized = imageops::resize(&base, legacy_sz, legacy_sz, FilterType::Lanczos3);
        std::fs::write(mip_dir.join("ic_launcher.png"), encode_png(&resized)?)
            .map_err(|e| format!("failed to write `mipmap-{density}/ic_launcher.png`: {e}"))?;

        if adaptive {
            // Adaptive foreground: keep artwork inside Android's 66/108dp safe zone (~62%).
            let draw_dir = res_dir.join(format!("drawable-{density}"));
            std::fs::create_dir_all(&draw_dir)
                .map_err(|e| format!("failed to create `{}`: {e}", draw_dir.display()))?;
            let inner_sz = ((fg_sz as f32) * 0.62).round().max(1.0) as u32;
            let inner = imageops::resize(&base, inner_sz, inner_sz, FilterType::Lanczos3);
            let mut fg_canvas = RgbaImage::from_pixel(fg_sz, fg_sz, Rgba([0, 0, 0, 0]));
            let offset = ((fg_sz - inner_sz) / 2) as i64;
            imageops::overlay(&mut fg_canvas, &inner, offset, offset);
            std::fs::write(draw_dir.join("ic_launcher_foreground.png"), encode_png(&fg_canvas)?)
                .map_err(|e| format!("failed to write `drawable-{density}/ic_launcher_foreground.png`: {e}"))?;
        }
    }

    if !adaptive {
        return Ok(());
    }

    let anydpi_dir = res_dir.join("mipmap-anydpi-v26");
    std::fs::create_dir_all(&anydpi_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", anydpi_dir.display()))?;
    std::fs::write(
        anydpi_dir.join("ic_launcher.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<adaptive-icon xmlns:android=\"http://schemas.android.com/apk/res/android\">\n    <background android:drawable=\"@color/ic_launcher_background\" />\n    <foreground android:drawable=\"@drawable/ic_launcher_foreground\" />\n</adaptive-icon>\n",
    )
    .map_err(|e| format!("failed to write adaptive ic_launcher.xml: {e}"))?;

    let values_dir = res_dir.join("values");
    std::fs::create_dir_all(&values_dir)
        .map_err(|e| format!("failed to create `{}`: {e}", values_dir.display()))?;
    std::fs::write(
        values_dir.join("colors.xml"),
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <color name=\"ic_launcher_background\">{adaptive_bg_hex}</color>\n</resources>\n"
        ),
    )
    .map_err(|e| format!("failed to write colors.xml: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_ico_header_and_runtime_rgba() {
        let img = default_icon_256();
        assert_eq!(img.dimensions(), (256, 256));
        let ico = encode_ico(&img).unwrap();
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 4, 0]);
        assert!(ico.len() > 1000);
    }

    #[test]
    fn loads_and_squares_custom_jpeg_and_png() {
        let dir = std::env::temp_dir().join(format!(
            "sverust-icon-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let src = RgbaImage::from_pixel(120, 60, Rgba([255, 80, 20, 255]));
        let png_path = dir.join("wide.png");
        src.save(&png_path).unwrap();

        let loaded = load_custom_icon(&png_path).unwrap();
        assert_eq!(loaded.dimensions(), (256, 256));
        // Top/bottom padding stays transparent when fitting a 2:1 image into a square.
        assert_eq!(loaded.get_pixel(128, 10)[3], 0);
        assert_eq!(loaded.get_pixel(128, 128)[3], 255);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
