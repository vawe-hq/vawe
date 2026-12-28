//! The coverage of a blurred rounded rectangle, the Gaussian convolution Chrome draws box shadows with. Both
//! compositors draw this one picture, scaled up bilinearly: the coverage is smooth at a quarter of sigma.

use std::collections::HashMap;
use std::sync::Arc;
use ve_image::RasterImage;

/// A larger grid gets a coarser step, so one shadow never costs more than this.
const MAX_CELLS: f64 = 4e6;
/// Cells kept, about 4 bytes each.
const CACHE_CELLS: usize = 20_000_000;

/// Lengths are in css pixels. `shape` casts the shadow and `cover` must be painted: `[x0, y0, x1, y1]`.
pub struct Blurred {
    pub shape: [f64; 4],
    pub cover: [f64; 4],
    pub radius: f64,
    pub sigma: f64,
    /// Device pixels per css pixel.
    pub scale: f64,
    pub color: [u8; 4],
    /// Paint where the shape is not (an inset shadow).
    pub invert: bool,
}

/// The picture and the rectangle it covers, `[x0, y0, x1, y1]`.
pub type Mask = (Arc<RasterImage>, [f64; 4]);

#[derive(Default)]
pub struct ShadowCache {
    masks: HashMap<[u64; 11], Mask>,
    cells: usize,
}

impl ShadowCache {
    pub fn mask(&mut self, b: &Blurred) -> Mask {
        let [x0, y0, x1, y1] = b.shape;
        let (w, h) = (x1 - x0, y1 - y0);
        let pad = 3.0 * b.sigma;
        let scale = bucket(b.scale);
        // Relative to the shape, so a shadow that only moves is computed once.
        let cover = [b.cover[0].min(x0 - pad) - x0, b.cover[1].min(y0 - pad) - y0, b.cover[2].max(x1 + pad) - x0, b.cover[3].max(y1 + pad) - y0];
        let key =
            [w, h, cover[0], cover[1], cover[2], cover[3], b.radius, b.sigma, scale, f64::from(u32::from_le_bytes(b.color)), f64::from(u8::from(b.invert))]
                .map(f64::to_bits);
        let (image, at) = match self.masks.get(&key) {
            Some(mask) => mask.clone(),
            None => {
                let mask = raster(b, scale, (w, h), cover);
                let cells = mask.0.rgba.len() / 4;
                if self.cells + cells > CACHE_CELLS {
                    self.masks.clear();
                    self.cells = 0;
                }
                self.cells += cells;
                self.masks.insert(key, mask.clone());
                mask
            }
        };
        (image, [x0 + at[0], y0 + at[1], x0 + at[2], y0 + at[3]])
    }
}

/// The power of 1.25 at or above `scale`, so that a scaling box draws one picture for a while: a function of the frame
/// alone. The floor keeps the step finite at `scale(0)`.
fn bucket(scale: f64) -> f64 {
    let ratio: f64 = 1.25;
    ratio.powi((scale.max(0.05).ln() / ratio.ln() - 1e-6).ceil() as i32)
}

fn raster(b: &Blurred, scale: f64, (w, h): (f64, f64), cover: [f64; 4]) -> Mask {
    let area = (cover[2] - cover[0]) * (cover[3] - cover[1]) * scale * scale;
    let step = (b.sigma * scale / 4.0).floor().max(1.0).max((area / MAX_CELLS).sqrt().ceil()) / scale;
    let (left, top) = (cover[0] - step, cover[1] - step);
    let cols = (((cover[2] + step - left) / step).ceil() as usize).max(1);
    let rows = (((cover[3] + step - top) / step).ceil() as usize).max(1);
    // Cell centres, relative to the middle of the shape.
    let xs: Vec<f64> = (0..cols).map(|i| left + (i as f64 + 0.5) * step - w / 2.0).collect();
    let ys: Vec<f64> = (0..rows).map(|j| top + (j as f64 + 0.5) * step - h / 2.0).collect();
    let k = 1.0 / (b.sigma * std::f64::consts::SQRT_2);
    let mass = |lo: f64, hi: f64, at: f64| 0.5 * (erf((hi - at) * k) - erf((lo - at) * k));
    let mut coverage = vec![0.0f32; cols * rows];
    for (bands, half_width) in slices(w / 2.0, h / 2.0, b.radius, b.sigma) {
        let across: Vec<f32> = xs.iter().map(|&x| mass(-half_width, half_width, x) as f32).collect();
        for (row, &y) in coverage.chunks_exact_mut(cols).zip(&ys) {
            let down: f64 = bands.iter().map(|&(lo, hi)| mass(lo, hi, y)).sum();
            if down > 1e-4 {
                let down = down as f32;
                row.iter_mut().zip(&across).for_each(|(c, a)| *c += down * a);
            }
        }
    }
    let [r, g, bl, a] = b.color;
    let rgba: Vec<u8> = coverage
        .iter()
        .flat_map(|&c| {
            let c = c.clamp(0.0, 1.0);
            let c = if b.invert { 1.0 - c } else { c };
            [r, g, bl, (c * f32::from(a)).round() as u8]
        })
        .collect();
    let image = RasterImage::new(cols as u32, rows as u32, rgba);
    (Arc::new(image), [left, top, left + cols as f64 * step, top + rows as f64 * step])
}

/// The shape cut into horizontal slices of one width each: the straight middle, then each corner's arc in steps.
/// A slice is its spans along y and its half width along x, relative to the middle.
fn slices(half_w: f64, half_h: f64, radius: f64, sigma: f64) -> Vec<(Vec<(f64, f64)>, f64)> {
    let r = radius.clamp(0.0, half_w.min(half_h).max(0.0));
    let flat = half_h - r;
    let mut out = vec![(vec![(-flat, flat)], half_w)];
    if r > 0.0 {
        let n = (2.0 * r / sigma).ceil().clamp(6.0, 24.0) as usize;
        let angle = |i: f64| i / n as f64 * std::f64::consts::FRAC_PI_2;
        for i in 0..n {
            let (lo, hi) = (flat + r * angle(i as f64).sin(), flat + r * angle(i as f64 + 1.0).sin());
            out.push((vec![(lo, hi), (-hi, -lo)], half_w - r + r * angle(i as f64 + 0.5).cos()));
        }
    }
    out
}

/// Abramowitz and Stegun 7.1.26, within 1.5e-7.
fn erf(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    (1.0 - poly * (-x * x).exp()).copysign(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The alpha at css point `(x, y)`, one cell being one css pixel.
    fn at((image, rect): &Mask, x: f64, y: f64) -> u8 {
        let (i, j) = ((x - rect[0]) as usize, (y - rect[1]) as usize);
        image.rgba[(j * image.width as usize + i) * 4 + 3]
    }

    fn blurred(shape: [f64; 4], radius: f64, sigma: f64, invert: bool) -> Blurred {
        Blurred { shape, cover: shape, radius, sigma, scale: 0.25, color: [255, 0, 0, 255], invert }
    }

    #[test]
    fn the_coverage_is_the_gaussian_of_the_shape_also_when_it_is_small_for_its_blur() {
        let mut cache = ShadowCache::default();
        let mut b = blurred([0.0, 0.0, 100.0, 200.0], 0.0, 40.0, false);
        b.scale = 1.0;
        let (image, rect) = cache.mask(&b);
        let step = (rect[2] - rect[0]) / f64::from(image.width);
        let mass = |x: f64, half: f64| 0.5 * (erf((x + half) / (40.0 * 2f64.sqrt())) - erf((x - half) / (40.0 * 2f64.sqrt())));
        for (i, j) in [(5, 5), (image.width / 2, image.height / 2), (image.width / 3, 2)] {
            let (x, y) = (rect[0] + (f64::from(i) + 0.5) * step, rect[1] + (f64::from(j) + 0.5) * step);
            let exact = 255.0 * mass(x - 50.0, 50.0) * mass(y - 100.0, 100.0);
            assert!((f64::from(image.rgba[((j * image.width + i) * 4 + 3) as usize]) - exact).abs() <= 1.0);
        }
    }

    #[test]
    fn a_circle_keeps_its_corners_and_an_inverted_shadow_is_the_complement() {
        let mut cache = ShadowCache::default();
        let mut b = blurred([0.0, 0.0, 40.0, 40.0], 20.0, 1.0, false);
        b.scale = 1.0;
        let disc = cache.mask(&b);
        assert!(at(&disc, 20.0, 20.0) == 255 && at(&disc, 3.0, 3.0) == 0 && at(&disc, 20.0, 2.0) > 200);
        b.invert = true;
        let hole = cache.mask(&b);
        assert!(at(&hole, 20.0, 20.0) == 0 && at(&hole, 3.0, 3.0) == 255);
    }

    #[test]
    fn a_shadow_that_only_moved_is_the_same_picture() {
        let mut cache = ShadowCache::default();
        let a = cache.mask(&blurred([0.0, 0.0, 80.0, 80.0], 8.0, 4.0, false));
        let b = cache.mask(&blurred([10.0, 20.0, 90.0, 100.0], 8.0, 4.0, false));
        assert_eq!(a.0.id, b.0.id);
        assert_eq!(b.1[0] - a.1[0], 10.0);
    }

    #[test]
    fn nearby_scales_share_one_picture_and_scale_zero_still_has_a_size() {
        let mut cache = ShadowCache::default();
        let mut b = blurred([0.0, 0.0, 80.0, 80.0], 8.0, 4.0, false);
        let mut mask = |scale: f64| {
            b.scale = scale;
            cache.mask(&b)
        };
        assert_eq!(mask(1.01).0.id, mask(1.2).0.id);
        assert_ne!(mask(1.2).0.id, mask(1.3).0.id);
        let (image, rect) = mask(0.0);
        assert!(rect.iter().all(|v| v.is_finite()) && image.width > 0 && image.width < 100);
        assert!(bucket(1.25) == 1.25 && bucket(1.0) == 1.0 && bucket(1.0001) == 1.25);
    }
}
