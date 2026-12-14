//! Programmatic app icon renderer (1024 px PNG converted to `.icns` during packaging).

use image::{Rgba, RgbaImage};

fn rounded_rect(x: f32, y: f32, l: f32, t: f32, r: f32, b: f32, radius: f32) -> f32 {
    let cx = x.clamp(l + radius, r - radius);
    let cy = y.clamp(t + radius, b - radius);
    let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() - radius;
    (0.5 - d).clamp(0.0, 1.0)
}

fn blend(dst: &mut Rgba<u8>, color: [f32; 3], alpha: f32) {
    let a0 = dst[3] as f32 / 255.0;
    let a = alpha + a0 * (1.0 - alpha);
    if a <= 0.0 {
        return;
    }
    for i in 0..3 {
        let c = (color[i] * alpha + dst[i] as f32 * a0 * (1.0 - alpha)) / a;
        dst[i] = c.round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (a * 255.0).round() as u8;
}

/// Renders the blue rounded-square zipper icon at `size x size` pixels.
pub fn draw(size: u32) -> RgbaImage {
    let mut img = RgbaImage::new(size, size);
    let s = size as f32 / 1024.0;
    let (l, t, r, b) = (100.0 * s, 100.0 * s, 924.0 * s, 924.0 * s);
    let top = [0x4F as f32, 0xA8 as f32, 0xFF as f32];
    let bottom = [0x0A as f32, 0x5C as f32, 0xE0 as f32];
    let teeth: Vec<(f32, f32, f32, f32)> = (0..6)
        .map(|i| {
            let y = 230.0 + i as f32 * 80.0;
            let (x0, x1) = if i % 2 == 0 { (402.0, 512.0) } else { (512.0, 622.0) };
            (x0 * s, y * s, x1 * s, (y + 48.0) * s)
        })
        .collect();
    let pull = (432.0 * s, 700.0 * s, 592.0 * s, 840.0 * s);
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let px_ref = img.get_pixel_mut(x, y);
            let shadow = rounded_rect(px, py - 12.0 * s, l, t, r, b, 185.0 * s) * 0.25;
            blend(px_ref, [0.0, 0.0, 0.0], shadow);
            let body = rounded_rect(px, py, l, t, r, b, 185.0 * s);
            if body > 0.0 {
                let k = ((py - t) / (b - t)).clamp(0.0, 1.0);
                let c = [0, 1, 2].map(|i| top[i] + (bottom[i] - top[i]) * k);
                blend(px_ref, c, body);
            }
            for &(x0, y0, x1, y1) in &teeth {
                let a = rounded_rect(px, py, x0, y0, x1, y1, 12.0 * s);
                if a > 0.0 {
                    blend(px_ref, [255.0; 3], a);
                }
            }
            let a = rounded_rect(px, py, pull.0, pull.1, pull.2, pull.3, 36.0 * s);
            if a > 0.0 {
                blend(px_ref, [255.0; 3], a);
            }
        }
    }
    img
}
