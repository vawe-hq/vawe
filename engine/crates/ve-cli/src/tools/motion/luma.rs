//! Small luma planes of a frame: box downscale, a binomial blur, a half-size level and block sums.

use ve_encode::{Frame, PixelFormat};

/// Plane values are luma times this, so a box mean keeps four fractional bits.
pub const ONE: i32 = 16;
/// The long edge of the analysed plane, in plane pixels, before rounding the downscale factor.
const TARGET_EDGE: f64 = 240.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    pub w: usize,
    pub h: usize,
    pub px: Vec<i32>,
}

impl Plane {
    pub fn at(&self, x: usize, y: usize) -> i32 {
        self.px[y * self.w + x]
    }

    pub fn clamped(&self, x: isize, y: isize) -> i32 {
        self.at(x.clamp(0, self.w as isize - 1) as usize, y.clamp(0, self.h as isize - 1) as usize)
    }

    pub fn bilinear(&self, x: f64, y: f64) -> f64 {
        let x = x.clamp(0.0, (self.w - 1) as f64);
        let y = y.clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let top = self.at(x0, y0) as f64 * (1.0 - fx) + self.at(x1, y0) as f64 * fx;
        let bottom = self.at(x0, y1) as f64 * (1.0 - fx) + self.at(x1, y1) as f64 * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

impl Plane {
    /// `bilinear` at (x + i, y + j) for each cell of an `N` x `N` block, row by row.
    pub fn bilinear_block<const N: usize>(&self, x: f64, y: f64, out: &mut [f64]) {
        let (fx0, fy0) = (x.floor(), y.floor());
        let inside = fx0 >= 0.0 && fy0 >= 0.0 && (fx0 as usize) + N < self.w && (fy0 as usize) + N < self.h;
        if !inside {
            for j in 0..N {
                for i in 0..N {
                    out[j * N + i] = self.bilinear(x + i as f64, y + j as f64);
                }
            }
            return;
        }
        let (x0, y0) = (fx0 as usize, fy0 as usize);
        let (fx, fy) = (x - fx0, y - fy0);
        for j in 0..N {
            let upper = &self.px[(y0 + j) * self.w + x0..][..N + 1];
            let lower = &self.px[(y0 + j + 1) * self.w + x0..][..N + 1];
            for i in 0..N {
                let top = upper[i] as f64 * (1.0 - fx) + upper[i + 1] as f64 * fx;
                let bottom = lower[i] as f64 * (1.0 - fx) + lower[i + 1] as f64 * fx;
                out[j * N + i] = top * (1.0 - fy) + bottom * fy;
            }
        }
    }
}

/// Output pixels per plane pixel: the long edge lands near `TARGET_EDGE`.
pub fn factor(w: u32, h: u32) -> usize {
    ((w.max(h) as f64 / TARGET_EDGE).round() as usize).max(1)
}

/// Box mean of each `f` x `f` cell of Rec. 601 luma; a partial cell at the right or bottom edge is dropped.
pub fn downscale(frame: &Frame, f: usize) -> Plane {
    let (r, b) = match frame.format {
        PixelFormat::Rgba8 => (0, 2),
        PixelFormat::Bgra8 => (2, 0),
    };
    let w = frame.width as usize;
    let (dw, dh) = (w / f, frame.height as usize / f);
    // Every other row of a tall cell: half the memory reads, and still f * f / 2 samples to average grain over.
    let row_step = if f >= 4 { 2 } else { 1 };
    let area = (f * f.div_ceil(row_step)) as u64 * 256;
    let mut px = Vec::with_capacity(dw * dh);
    let mut acc = vec![[0u32; 3]; dw];
    for y in 0..dh {
        acc.fill([0; 3]);
        for sy in (y * f..(y + 1) * f).step_by(row_step) {
            let row = &frame.data[sy * w * 4..][..dw * f * 4];
            for (cell, sum) in row.chunks_exact(f * 4).zip(acc.iter_mut()) {
                add_channels(cell, sum);
            }
        }
        px.extend(acc.iter().map(|s| {
            let luma = 77 * s[r] as u64 + 150 * s[1] as u64 + 29 * s[b] as u64;
            ((luma * ONE as u64 + area / 2) / area) as i32
        }));
    }
    Plane { w: dw, h: dh, px }
}

/// Adds bytes 0, 1 and 2 of each 4-byte pixel of `cell` to `sum`, two pixels per u64 in 16-bit lanes.
fn add_channels(cell: &[u8], sum: &mut [u32; 3]) {
    const LANES: u64 = 0x00ff_00ff_00ff_00ff;
    let (words, rest) = cell.as_chunks::<8>();
    let (mut even, mut odd) = (0u64, 0u64);
    for w in words {
        let v = u64::from_le_bytes(*w);
        even += v & LANES;
        odd += (v >> 8) & LANES;
    }
    let lane = |v: u64, k: u32| ((v >> (16 * k)) & 0xffff) as u32;
    sum[0] += lane(even, 0) + lane(even, 2);
    sum[1] += lane(odd, 0) + lane(odd, 2);
    sum[2] += lane(even, 1) + lane(even, 3);
    if let [c0, c1, c2, _] = *rest {
        sum[0] += c0 as u32;
        sum[1] += c1 as u32;
        sum[2] += c2 as u32;
    }
}

/// Separable [1 2 1] / 4 with clamped edges.
pub fn blur(p: &Plane) -> Plane {
    let tap = |a: i32, b: i32, c: i32| (a + 2 * b + c + 2) >> 2;
    let mut across = vec![0; p.px.len()];
    for y in 0..p.h {
        for x in 0..p.w {
            let (xi, yi) = (x as isize, y as isize);
            across[y * p.w + x] = tap(p.clamped(xi - 1, yi), p.at(x, y), p.clamped(xi + 1, yi));
        }
    }
    let across = Plane { w: p.w, h: p.h, px: across };
    let mut px = vec![0; p.px.len()];
    for y in 0..p.h {
        for x in 0..p.w {
            let (xi, yi) = (x as isize, y as isize);
            px[y * p.w + x] = tap(across.clamped(xi, yi - 1), across.at(x, y), across.clamped(xi, yi + 1));
        }
    }
    Plane { w: p.w, h: p.h, px }
}

pub fn half(p: &Plane) -> Plane {
    let (w, h) = (p.w / 2, p.h / 2);
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            px.push((p.at(2 * x, 2 * y) + p.at(2 * x + 1, 2 * y) + p.at(2 * x, 2 * y + 1) + p.at(2 * x + 1, 2 * y + 1) + 2) >> 2);
        }
    }
    Plane { w, h, px }
}

/// A plane with its summed-area table, for the mean of any block in O(1).
pub struct Level {
    pub plane: Plane,
    sums: Vec<i64>,
}

impl Level {
    pub fn new(plane: Plane) -> Level {
        let stride = plane.w + 1;
        let mut sums = vec![0i64; stride * (plane.h + 1)];
        for y in 0..plane.h {
            let mut row = 0i64;
            for x in 0..plane.w {
                row += plane.at(x, y) as i64;
                sums[(y + 1) * stride + x + 1] = sums[y * stride + x + 1] + row;
            }
        }
        Level { plane, sums }
    }

    pub fn block_sum(&self, x: usize, y: usize, n: usize) -> i64 {
        let s = self.plane.w + 1;
        self.sums[(y + n) * s + x + n] - self.sums[y * s + x + n] - self.sums[(y + n) * s + x] + self.sums[y * s + x]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downscale_is_the_rounded_box_mean_of_luma() {
        let mut frame = Frame::solid(4, 2, [255, 255, 255, 255]);
        frame.data[..4].copy_from_slice(&[0, 0, 0, 255]);
        let p = downscale(&frame, 2);
        assert_eq!((p.w, p.h), (2, 1));
        assert_eq!(p.px, vec![(3 * 255 * ONE + 2) / 4, 255 * ONE]);
        assert_eq!(factor(1920, 1080), 8);
        assert_eq!(factor(1080, 1920), 8);
        assert_eq!(factor(480, 270), 2);
        assert_eq!(factor(64, 36), 1);
    }

    #[test]
    fn channel_sums_cover_odd_cells_and_full_bytes() {
        let cell: Vec<u8> = (0..5).flat_map(|i| [255, i * 10, 255 - i, 7]).collect();
        let mut sum = [1, 2, 3];
        add_channels(&cell, &mut sum);
        assert_eq!(sum, [1 + 5 * 255, 2 + 100, 3 + 5 * 255 - 10]);
    }

    #[test]
    fn block_sampling_matches_bilinear_inside_and_at_the_edges() {
        let plane = Plane { w: 12, h: 11, px: (0..132).map(|v| (v * 37) % 101).collect() };
        for (x, y) in [(1.25, 2.5), (-0.75, 0.5), (3.9, 2.1), (4.0, 3.0)] {
            let mut out = [0.0; 64];
            plane.bilinear_block::<8>(x, y, &mut out);
            for (k, got) in out.iter().enumerate() {
                let want = plane.bilinear(x + (k % 8) as f64, y + (k / 8) as f64);
                assert!((got - want).abs() < 1e-9, "({x}, {y}) cell {k}: {got} against {want}");
            }
        }
    }

    #[test]
    fn block_sums_match_a_direct_sum() {
        let plane = Plane { w: 5, h: 4, px: (0..20).collect() };
        let level = Level::new(plane.clone());
        let direct: i64 = (1..4).flat_map(|y| (2..5).map(move |x| (x, y))).map(|(x, y)| plane.at(x, y) as i64).sum();
        assert_eq!(level.block_sum(2, 1, 3), direct);
    }
}
