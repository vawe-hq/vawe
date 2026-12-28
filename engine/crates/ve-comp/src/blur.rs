//! Gaussian blur for premultiplied RGBA f32 buffers. Sigma from `BOX_MIN_SIGMA` up is three box blurs (the kernel peak is
//! 6 percent low per axis, the limit of three boxes), so the cost per pixel does not grow with sigma. Below it a true kernel is cheap and
//! the box approximation is too coarse. Pixels outside the buffer count as transparent.
//! The GPU filter shader uses the same windows (`box_windows`), so both paths blur alike.

pub const BOX_MIN_SIGMA: f32 = 5.0;

/// One box blur: output pixel `i` is the mean of source pixels `i - left ..= i + right`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxWindow {
    pub left: u32,
    pub right: u32,
}

/// Three centred odd windows whose summed variance is closest to `sigma^2` (Kovesi, "Fast almost-gaussian filtering").
pub fn box_windows(sigma: f32) -> [BoxWindow; 3] {
    let s2 = (sigma * sigma) as f64;
    let ideal = (4.0 * s2 + 1.0).sqrt();
    let mut lo = ideal.floor() as i64;
    if lo % 2 == 0 {
        lo -= 1;
    }
    let lo = lo.max(1);
    let m = ((12.0 * s2 - 3.0 * (lo * lo) as f64 - 12.0 * lo as f64 - 9.0) / (-4.0 * lo as f64 - 4.0)).round().clamp(0.0, 3.0) as usize;
    let win = |i: usize| {
        let r = ((if i < m { lo } else { lo + 2 }) as u32 - 1) / 2;
        BoxWindow { left: r, right: r }
    };
    [win(0), win(1), win(2)]
}

/// How far the blur of a pixel reaches, in pixels.
pub fn reach(sigma: f32) -> u32 {
    (3.0 * sigma).ceil() as u32 + 3
}

/// Weights of the direct kernel, `2 * r + 1` long, normalised by the full sum so the buffer edge loses energy like
/// the GPU shader does.
pub fn kernel(sigma: f32) -> Vec<f32> {
    let s = sigma.max(0.05);
    let r = (3.0 * s).ceil() as i32;
    let k = -0.5 / (s * s);
    let w: Vec<f32> = (-r..=r).map(|i| (k * (i * i) as f32).exp()).collect();
    let sum: f32 = w.iter().sum();
    w.into_iter().map(|v| v / sum).collect()
}

/// Rows or columns blurred together. Their sums do not depend on each other, so the CPU adds them side by side.
const LINES: usize = 32;

/// The passes along one axis.
enum Passes {
    Boxes([BoxWindow; 3]),
    Kernel(Vec<f32>),
}

impl Passes {
    fn new(sigma: f32) -> Passes {
        if sigma < BOX_MIN_SIGMA { Passes::Kernel(kernel(sigma)) } else { Passes::Boxes(box_windows(sigma)) }
    }
}

/// Blurs `buf` (`w * h * 4` floats) in place.
pub fn gaussian(buf: &mut [f32], w: usize, h: usize, sigma: f32) {
    gaussian_xy(buf, w, h, sigma, sigma);
}

/// Blurs `buf` in place with deviation `sx` along x and `sy` along y; an axis whose deviation is zero keeps its pixels.
pub fn gaussian_xy(buf: &mut [f32], w: usize, h: usize, sx: f32, sy: f32) {
    if w == 0 || h == 0 {
        return;
    }
    if sx > 0.0 {
        blur_lines(buf, (w, 1), (h, w), sx);
    }
    if sy > 0.0 {
        blur_lines(buf, (h, w), (w, 1), sy);
    }
}

/// Blurs along lines of `len` pixels that lie `step` pixels apart; the `lines` start `next` pixels apart.
fn blur_lines(buf: &mut [f32], (len, step): (usize, usize), (lines, next): (usize, usize), sigma: f32) {
    let passes = Passes::new(sigma);
    let (mut part, mut scratch) = (Vec::new(), Vec::new());
    for first in (0..lines).step_by(LINES) {
        let n = LINES.min(lines - first);
        part.resize(len * n * 4, 0.0);
        scratch.resize(len * n * 4, 0.0);
        let at = |i: usize, j: usize| (i * step + (first + j) * next) * 4;
        for (i, row) in part.chunks_exact_mut(n * 4).enumerate() {
            for (j, p) in row.chunks_exact_mut(4).enumerate() {
                p.copy_from_slice(&buf[at(i, j)..][..4]);
            }
        }
        match &passes {
            Passes::Kernel(k) => {
                conv_v(&part, &mut scratch, n, len, k);
                std::mem::swap(&mut part, &mut scratch);
            }
            Passes::Boxes(windows) => {
                for b in windows {
                    box_v(&part, &mut scratch, n, len, *b);
                    std::mem::swap(&mut part, &mut scratch);
                }
            }
        }
        for (i, row) in part.chunks_exact(n * 4).enumerate() {
            for (j, p) in row.chunks_exact(4).enumerate() {
                buf[at(i, j)..][..4].copy_from_slice(p);
            }
        }
    }
}

fn box_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, b: BoxWindow) {
    let (l, r) = (b.left as usize, b.right as usize);
    let inv = 1.0 / (l + r + 1) as f32;
    let stride = w * 4;
    let mut s = vec![0.0f32; stride];
    for y in 0..=r.min(h - 1) {
        for (a, v) in s.iter_mut().zip(&src[y * stride..(y + 1) * stride]) {
            *a += v;
        }
    }
    for y in 0..h {
        for (o, a) in dst[y * stride..(y + 1) * stride].iter_mut().zip(&s) {
            *o = a * inv;
        }
        let add = y + 1 + r;
        if add < h {
            for (a, v) in s.iter_mut().zip(&src[add * stride..(add + 1) * stride]) {
                *a += v;
            }
        }
        if y >= l {
            for (a, v) in s.iter_mut().zip(&src[(y - l) * stride..(y - l + 1) * stride]) {
                *a -= v;
            }
        }
    }
}

fn conv_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, k: &[f32]) {
    let r = (k.len() / 2) as isize;
    let stride = w * 4;
    for y in 0..h as isize {
        let out = &mut dst[y as usize * stride..(y as usize + 1) * stride];
        out.fill(0.0);
        for (j, wt) in k.iter().enumerate() {
            let sy = y + j as isize - r;
            if sy >= 0 && sy < h as isize {
                for (o, v) in out.iter_mut().zip(&src[sy as usize * stride..(sy as usize + 1) * stride]) {
                    *o += wt * v;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn impulse(n: usize) -> Vec<f32> {
        let mut v = vec![0.0; n * n * 4];
        v[(n / 2 * n + n / 2) * 4 + 3] = 1.0;
        v
    }

    fn reference(n: usize, sigma: f32) -> Vec<f32> {
        let c = (n / 2) as f32;
        let mut out = vec![0.0; n * n * 4];
        for y in 0..n {
            for x in 0..n {
                let (dx, dy) = (x as f32 - c, y as f32 - c);
                out[(y * n + x) * 4 + 3] = (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() / (2.0 * std::f32::consts::PI * sigma * sigma);
            }
        }
        out
    }

    #[test]
    fn windows_match_the_variance() {
        for sigma in [5.0f32, 6.3, 8.0, 21.7, 60.0] {
            let var: f32 = box_windows(sigma).iter().map(|b| ((b.left + b.right + 1).pow(2) as f32 - 1.0) / 12.0).sum();
            assert!((var / (sigma * sigma) - 1.0).abs() < 0.12, "sigma {sigma}: variance {var}");
        }
    }

    #[test]
    fn box_blur_is_close_to_a_true_gaussian() {
        for sigma in [5.0f32, 9.0, 20.0] {
            let n = (8.0 * sigma) as usize | 1;
            let mut buf = impulse(n);
            gaussian(&mut buf, n, n, sigma);
            let want = reference(n, sigma);
            let peak = want.iter().cloned().fold(0.0, f32::max);
            let err = (0..n * n).map(|i| (buf[i * 4 + 3] - want[i * 4 + 3]).abs()).fold(0.0, f32::max);
            assert!(err < 0.13 * peak, "sigma {sigma}: error {err} vs peak {peak}");
        }
    }

    #[test]
    fn blur_keeps_the_energy_inside_the_buffer() {
        for sigma in [1.0f32, 7.0] {
            let n = 101;
            let mut buf = impulse(n);
            gaussian(&mut buf, n, n, sigma);
            let sum: f32 = (0..n * n).map(|i| buf[i * 4 + 3]).sum();
            assert!((sum - 1.0).abs() < 0.01, "sigma {sigma}: sum {sum}");
        }
    }

    /// One box or kernel sum per pixel and channel, along one row or column.
    fn line(v: &[f32], sigma: f32) -> Vec<f32> {
        let n = v.len() as isize;
        if sigma < BOX_MIN_SIGMA {
            let k = kernel(sigma);
            let r = (k.len() / 2) as isize;
            let at =
                |x: isize| k.iter().enumerate().filter_map(|(j, wt)| v.get(usize::try_from(x + j as isize - r).ok()?).map(|v| wt * v)).fold(0.0, |s, v| s + v);
            return (0..n).map(at).collect();
        }
        box_windows(sigma).iter().fold(v.to_vec(), |v, b| {
            let (l, r, inv) = (b.left as usize, b.right as usize, 1.0 / (b.left + b.right + 1) as f32);
            let mut s = v.iter().take(r + 1).fold(0.0, |s, v| s + v);
            (0..v.len())
                .map(|x| {
                    let out = s * inv;
                    s += v.get(x + 1 + r).unwrap_or(&0.0);
                    s -= if x >= l { v[x - l] } else { 0.0 };
                    out
                })
                .collect()
        })
    }

    #[test]
    fn lines_blurred_together_give_the_bits_of_each_line_alone() {
        let (w, h) = (LINES * 2 + 7, LINES + 13);
        let buf: Vec<f32> = (0..w * h * 4).map(|i| ((i * 7919) % 256) as f32 / 255.0).collect();
        for (sx, sy) in [(0.0, 0.0), (1.5, 0.0), (0.0, 2.5), (8.0, 0.0), (0.0, 8.0), (30.0, 3.0), (3.0, 30.0)] {
            let mut want = buf.clone();
            let mut one_axis = |sigma: f32, (len, step): (usize, usize), (lines, next): (usize, usize)| {
                for at in (0..lines).flat_map(|j| (0..4).map(move |c| j * next * 4 + c)).filter(|_| sigma > 0.0) {
                    let v: Vec<f32> = (0..len).map(|i| want[at + i * step * 4]).collect();
                    line(&v, sigma).iter().enumerate().for_each(|(i, v)| want[at + i * step * 4] = *v);
                }
            };
            one_axis(sx, (w, 1), (h, w));
            one_axis(sy, (h, w), (w, 1));
            let mut got = buf.clone();
            gaussian_xy(&mut got, w, h, sx, sy);
            assert!(got == want, "deviation {sx} {sy}");
        }
    }

    #[test]
    fn edges_count_as_transparent() {
        let (w, h) = (16usize, 4usize);
        let mut buf = vec![1.0f32; w * h * 4];
        gaussian(&mut buf, w, h, 4.0);
        assert!(buf[(2 * w) * 4 + 3] < 0.6, "left edge fades: {}", buf[(2 * w) * 4 + 3]);
    }
}
