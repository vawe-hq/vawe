//! Resizes premultiplied RGBA8 in integer arithmetic, so the same picture at the same size gives the same bytes on every run.
//! The CPU compositor's own scaled image sampling gave different low bits depending on what it drew before.

use std::sync::Arc;

use crate::RasterImage;

const ONE: i32 = 1 << 14;
/// Beyond this many output pixels the picture is left for the compositor to scale.
const MAX_PIXELS: u64 = 16 << 20;

struct Taps {
    first: usize,
    weights: Vec<i32>,
}

/// One output index: bilinear when enlarging, the area under the output pixel when reducing. Weights sum to `ONE`.
fn taps(out: usize, src: usize, i: usize) -> Taps {
    let scale = src as f64 / out as f64;
    let (lo, hi) = if scale > 1.0 { (i as f64 * scale, (i + 1) as f64 * scale) } else { ((i as f64 + 0.5) * scale - 0.5, (i as f64 + 0.5) * scale + 0.5) };
    let last = src as i64 - 1;
    let mut raw: Vec<(usize, f64)> = Vec::new();
    if scale > 1.0 {
        let (a, b) = (lo.floor() as i64, (hi.ceil() as i64).min(src as i64));
        for s in a..b {
            let cover = (hi.min((s + 1) as f64) - lo.max(s as f64)).max(0.0);
            raw.push((s as usize, cover));
        }
    } else {
        let c = (i as f64 + 0.5) * scale - 0.5;
        let a = c.floor();
        let frac = c - a;
        raw.push((a.clamp(0.0, last as f64) as usize, 1.0 - frac));
        raw.push(((a + 1.0).clamp(0.0, last as f64) as usize, frac));
    }
    let first = raw.iter().map(|r| r.0).min().unwrap_or(0);
    let end = raw.iter().map(|r| r.0).max().unwrap_or(0);
    let mut weights = vec![0f64; end - first + 1];
    for (s, w) in raw {
        weights[s - first] += w;
    }
    let total: f64 = weights.iter().sum();
    let mut fixed: Vec<i32> = weights.iter().map(|w| (w / total * ONE as f64).round() as i32).collect();
    let drift = ONE - fixed.iter().sum::<i32>();
    if let Some(biggest) = (0..fixed.len()).max_by_key(|&k| fixed[k]) {
        fixed[biggest] += drift;
    }
    Taps { first, weights: fixed }
}

fn pass(src: &[u8], sw: usize, sh: usize, dw: usize, horizontal: bool) -> Vec<u8> {
    let out_len = dw;
    let (ow, oh) = if horizontal { (dw, sh) } else { (sw, dw) };
    let mut out = vec![0u8; ow * oh * 4];
    let all: Vec<Taps> = (0..out_len).map(|i| taps(out_len, if horizontal { sw } else { sh }, i)).collect();
    for y in 0..oh {
        for x in 0..ow {
            let t = &all[if horizontal { x } else { y }];
            let mut acc = [0i64; 4];
            for (k, w) in t.weights.iter().enumerate() {
                let (sx, sy) = if horizontal { (t.first + k, y) } else { (x, t.first + k) };
                let p = (sy * sw + sx) * 4;
                for c in 0..4 {
                    acc[c] += *w as i64 * src[p + c] as i64;
                }
            }
            let o = (y * ow + x) * 4;
            for c in 0..4 {
                out[o + c] = ((acc[c] + (ONE as i64 / 2)) >> 14).clamp(0, 255) as u8;
            }
        }
    }
    out
}

/// `image` at `width` x `height`; the same image when the size already matches or is too large to handle here.
pub fn resized(image: &Arc<RasterImage>, width: u32, height: u32) -> Arc<RasterImage> {
    let (sw, sh) = (image.width as usize, image.height as usize);
    if width == 0 || height == 0 || (width == image.width && height == image.height) || width as u64 * height as u64 > MAX_PIXELS || sw == 0 || sh == 0 {
        return image.clone();
    }
    let wide = pass(&image.rgba, sw, sh, width as usize, true);
    let rgba = pass(&wide, width as usize, sh, height as usize, false);
    let mut serial = 0xcbf29ce484222325u64;
    for v in [image.serial, width as u64, height as u64] {
        serial = (serial ^ v).wrapping_mul(0x100000001b3);
    }
    Arc::new(RasterImage { width, height, serial, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: u32, h: u32, v: u8) -> Arc<RasterImage> {
        Arc::new(RasterImage { width: w, height: h, serial: 1, rgba: vec![v; (w * h * 4) as usize] })
    }

    #[test]
    fn a_flat_picture_stays_flat_at_any_size() {
        for (w, h) in [(3, 2), (7, 5), (16, 9), (50, 40)] {
            let r = resized(&flat(16, 9, 200), w, h);
            assert!(r.rgba.iter().all(|&b| b == 200), "{w}x{h}");
            assert_eq!(r.rgba.len(), (w * h * 4) as usize);
        }
    }

    #[test]
    fn halving_averages_pixel_pairs() {
        let mut rgba = vec![0u8; 4 * 4];
        for (i, v) in [0u8, 100, 100, 200].iter().enumerate() {
            rgba[i * 4..i * 4 + 4].copy_from_slice(&[*v; 4]);
        }
        let img = Arc::new(RasterImage { width: 4, height: 1, serial: 9, rgba });
        let r = resized(&img, 2, 1);
        assert_eq!((r.rgba[0], r.rgba[4]), (50, 150));
    }

    #[test]
    fn the_same_input_gives_the_same_serial_and_a_new_size_a_new_one() {
        let a = resized(&flat(8, 8, 1), 4, 4);
        assert_eq!(a.serial, resized(&flat(8, 8, 1), 4, 4).serial);
        assert_ne!(a.serial, resized(&flat(8, 8, 1), 4, 5).serial);
    }
}
