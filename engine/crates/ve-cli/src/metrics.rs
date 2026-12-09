use ve_encode::Frame;

const MAX_DB: f64 = 99.0;
const WINDOW: usize = 8;
const STRIDE: usize = 4;

/// PSNR over the colour channels, in dB, capped at 99 for identical frames. `None` when the sizes differ.
pub fn psnr(a: &Frame, b: &Frame) -> Option<f64> {
    if (a.width, a.height) != (b.width, b.height) || a.data.is_empty() {
        return None;
    }
    let (mut sum, mut n) = (0u64, 0u64);
    for (pa, pb) in a.data.as_chunks::<4>().0.iter().zip(b.data.as_chunks::<4>().0) {
        for c in 0..3 {
            let d = pa[c].abs_diff(pb[c]) as u64;
            sum += d * d;
            n += 1;
        }
    }
    if sum == 0 {
        return Some(MAX_DB);
    }
    let mse = sum as f64 / n as f64;
    Some((10.0 * (255.0f64 * 255.0 / mse).log10()).min(MAX_DB))
}

fn luma(f: &Frame) -> Vec<f64> {
    f.data.as_chunks::<4>().0.iter().map(|p| 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64).collect()
}

/// Mean SSIM of the luma over 8x8 windows at stride 4 (uniform weights). `None` when the sizes differ.
pub fn ssim(a: &Frame, b: &Frame) -> Option<f64> {
    if (a.width, a.height) != (b.width, b.height) || a.data.is_empty() {
        return None;
    }
    let (w, h) = (a.width as usize, a.height as usize);
    let (la, lb) = (luma(a), luma(b));
    let (c1, c2) = ((0.01f64 * 255.0).powi(2), (0.03f64 * 255.0).powi(2));
    let (win_w, win_h) = (WINDOW.min(w), WINDOW.min(h));
    let n = (win_w * win_h) as f64;
    let (mut total, mut windows) = (0.0, 0u64);
    for y in (0..=h - win_h).step_by(STRIDE) {
        for x in (0..=w - win_w).step_by(STRIDE) {
            let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for j in 0..win_h {
                let row = (y + j) * w + x;
                for i in 0..win_w {
                    let (va, vb) = (la[row + i], lb[row + i]);
                    sa += va;
                    sb += vb;
                    saa += va * va;
                    sbb += vb * vb;
                    sab += va * vb;
                }
            }
            let (ma, mb) = (sa / n, sb / n);
            let (va, vb, cov) = (saa / n - ma * ma, sbb / n - mb * mb, sab / n - ma * mb);
            total += ((2.0 * ma * mb + c1) * (2.0 * cov + c2)) / ((ma * ma + mb * mb + c1) * (va + vb + c2));
            windows += 1;
        }
    }
    Some(total / windows as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_frames_score_perfect() {
        let f = Frame::solid(16, 16, [10, 200, 30, 255]);
        assert_eq!(psnr(&f, &f), Some(99.0));
        assert!((ssim(&f, &f).unwrap() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_different_frame_scores_lower_and_size_mismatch_is_none() {
        let a = Frame::solid(16, 16, [0, 0, 0, 255]);
        let b = Frame::solid(16, 16, [255, 255, 255, 255]);
        assert!(psnr(&a, &b).unwrap() < 1.0);
        assert!(ssim(&a, &b).unwrap() < 0.1);
        assert_eq!(psnr(&a, &Frame::solid(8, 8, [0; 4])), None);
        assert_eq!(ssim(&a, &Frame::solid(8, 8, [0; 4])), None);
    }
}
