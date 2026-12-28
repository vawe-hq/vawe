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

/// Blurs `buf` (`w * h * 4` floats) in place. `scratch` is resized as needed.
pub fn gaussian(buf: &mut Vec<f32>, scratch: &mut Vec<f32>, w: usize, h: usize, sigma: f32) {
    gaussian_xy(buf, scratch, w, h, sigma, sigma);
}

/// Blurs `buf` in place with deviation `sx` along x and `sy` along y; an axis whose deviation is zero keeps its pixels.
pub fn gaussian_xy(buf: &mut Vec<f32>, scratch: &mut Vec<f32>, w: usize, h: usize, sx: f32, sy: f32) {
    if w == 0 || h == 0 {
        return;
    }
    scratch.resize(buf.len(), 0.0);
    if sx > 0.0 {
        if sx < BOX_MIN_SIGMA {
            conv_h(buf, scratch, w, h, &kernel(sx));
            std::mem::swap(buf, scratch);
        } else {
            for b in box_windows(sx) {
                box_h(buf, scratch, w, h, b);
                std::mem::swap(buf, scratch);
            }
        }
    }
    if sy > 0.0 {
        if sy < BOX_MIN_SIGMA {
            conv_v(buf, scratch, w, h, &kernel(sy));
            std::mem::swap(buf, scratch);
        } else {
            for b in box_windows(sy) {
                box_v(buf, scratch, w, h, b);
                std::mem::swap(buf, scratch);
            }
        }
    }
}

fn box_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, b: BoxWindow) {
    let (l, r) = (b.left as usize, b.right as usize);
    let inv = 1.0 / (l + r + 1) as f32;
    for y in 0..h {
        let row = &src[y * w * 4..(y + 1) * w * 4];
        let out = &mut dst[y * w * 4..(y + 1) * w * 4];
        let mut s = [0.0f32; 4];
        for i in 0..=r.min(w - 1) {
            for c in 0..4 {
                s[c] += row[i * 4 + c];
            }
        }
        for x in 0..w {
            for c in 0..4 {
                out[x * 4 + c] = s[c] * inv;
            }
            let add = x + 1 + r;
            if add < w {
                for c in 0..4 {
                    s[c] += row[add * 4 + c];
                }
            }
            if x >= l {
                for c in 0..4 {
                    s[c] -= row[(x - l) * 4 + c];
                }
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

fn conv_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, k: &[f32]) {
    let r = (k.len() / 2) as isize;
    for y in 0..h {
        let row = &src[y * w * 4..(y + 1) * w * 4];
        let out = &mut dst[y * w * 4..(y + 1) * w * 4];
        for x in 0..w as isize {
            let mut s = [0.0f32; 4];
            for (j, wt) in k.iter().enumerate() {
                let sx = x + j as isize - r;
                if sx >= 0 && sx < w as isize {
                    for c in 0..4 {
                        s[c] += wt * row[sx as usize * 4 + c];
                    }
                }
            }
            out[x as usize * 4..x as usize * 4 + 4].copy_from_slice(&s);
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
            let mut scratch = Vec::new();
            gaussian(&mut buf, &mut scratch, n, n, sigma);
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
            let mut scratch = Vec::new();
            gaussian(&mut buf, &mut scratch, n, n, sigma);
            let sum: f32 = (0..n * n).map(|i| buf[i * 4 + 3]).sum();
            assert!((sum - 1.0).abs() < 0.01, "sigma {sigma}: sum {sum}");
        }
    }

    #[test]
    fn edges_count_as_transparent() {
        let (w, h) = (16usize, 4usize);
        let mut buf = vec![1.0f32; w * h * 4];
        let mut scratch = Vec::new();
        gaussian(&mut buf, &mut scratch, w, h, 4.0);
        assert!(buf[(2 * w) * 4 + 3] < 0.6, "left edge fades: {}", buf[(2 * w) * 4 + 3]);
    }
}
