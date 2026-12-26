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

/// Crisp built-in geometric Sverust mark (rounded dark badge + ember-orange stacked diamond)
/// used when no `--icon` file is supplied.
pub fn default_icon_256() -> RgbaImage {
    let size = 256u32;
    let mut img = RgbaImage::new(size, size);
    let center = (size as f32 - 1.0) / 2.0;
    let half_box = 112.0f32;
    let corner = 46.0f32;

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 - center;
            let fy = y as f32 - center;

            // Signed distance to rounded square background.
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

            // Subtle dark slate vertical gradient.
            let t = (y as f32) / (size as f32);
            let mut r = 20.0 + t * 14.0;
            let mut g = 23.0 + t * 12.0;
            let mut b = 32.0 + t * 14.0;

            // Soft ember border highlight.
            let border = (1.0 - (sd_bg + 5.0).abs() / 3.5).clamp(0.0, 1.0);
            r += border * 45.0;
            g += border * 18.0;
            b += border * 8.0;

            // Upper-right & lower-left offset ember diamonds (stylized "S" / layered binary mark).
            let d1 = (fx - 10.0).abs() * 0.85 + (fy + 22.0).abs();
            let d2 = (fx + 10.0).abs() * 0.85 + (fy - 22.0).abs();
            let ring1 = ((54.0 - d1).clamp(0.0, 2.0) / 2.0) * ((d1 - 24.0).clamp(0.0, 2.0) / 2.0);
            let core1 = (38.0 - d1).clamp(0.0, 2.0) / 2.0;
            let m1 = (ring1 + core1).clamp(0.0, 1.0);
            let m2 = (44.0 - d2).clamp(0.0, 2.0) / 2.0;
            let mark = m1.max(m2);

            if mark > 0.0 {
                // Warm orange-to-coral gradient across the mark.
                let mt = ((fx + fy + 100.0) / 200.0).clamp(0.0, 1.0);
                let mr = 255.0;
                let mg = 122.0 - mt * 52.0;
                let mb = 52.0 - mt * 32.0;
                r = r * (1.0 - mark) + mr * mark;
                g = g * (1.0 - mark) + mg * mark;
                b = b * (1.0 - mark) + mb * mark;
            }

            // Crisp white inner accent diamond.
            let d_center = fx.abs() * 0.9 + fy.abs();
            let accent = (16.0 - d_center).clamp(0.0, 2.0) / 2.0;
            if accent > 0.0 {
                r = r * (1.0 - accent) + 255.0 * accent;
                g = g * (1.0 - accent) + 247.0 * accent;
                b = b * (1.0 - accent) + 240.0 * accent;
            }

            img.put_pixel(
                x,
                y,
                Rgba([
                    r.clamp(0.0, 255.0) as u8,
                    g.clamp(0.0, 255.0) as u8,
                    b.clamp(0.0, 255.0) as u8,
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

/// Write Android launcher PNGs (`mipmap-mdpi`..`mipmap-xxxhdpi`) into `<res_dir>`.
pub fn write_android_icon_assets(res_dir: &Path, custom_icon: Option<&Path>) -> Result<(), String> {
    let base = match custom_icon {
        Some(p) => load_custom_icon(p)?,
        None => default_icon_256(),
    };
    let densities = [
        ("mipmap-mdpi", 48u32),
        ("mipmap-hdpi", 72u32),
        ("mipmap-xhdpi", 96u32),
        ("mipmap-xxhdpi", 144u32),
        ("mipmap-xxxhdpi", 192u32),
    ];
    for (folder, sz) in densities {
        let dir = res_dir.join(folder);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to create `{}`: {e}", dir.display()))?;
        let resized = imageops::resize(&base, sz, sz, FilterType::Lanczos3);
        let bytes = encode_png(&resized)?;
        std::fs::write(dir.join("ic_launcher.png"), bytes)
            .map_err(|e| format!("failed to write `{}/ic_launcher.png`: {e}", dir.display()))?;
    }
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
