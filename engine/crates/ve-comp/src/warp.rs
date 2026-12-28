//! Perspective-correct resampling of premultiplied RGBA8 through a `ve_paint::transform3d::Warp`. The bilinear weights are 8-bit
//! fixed point and the blend is integer, so the result depends only on the inputs; `shaders/warp.wgsl` is the same function.
//! Outside the source an axis repeats or clamps to the edge texel (a projected layer's texture has a transparent edge).

use ve_paint::transform3d::Warp;

fn texel(src: &[u8], (sw, sh): (u32, u32), (rx, ry): (bool, bool), x: i32, y: i32) -> [u32; 4] {
    let wrap = |v: i32, n: u32, on: bool| if on { v.rem_euclid(n as i32) } else { v.clamp(0, n as i32 - 1) };
    let i = (wrap(y, sh, ry) as usize * sw as usize + wrap(x, sw, rx) as usize) * 4;
    [src[i] as u32, src[i + 1] as u32, src[i + 2] as u32, src[i + 3] as u32]
}

/// One target pixel: the source sampled at the image of the pixel centre `(px, py)`.
fn sample(src: &[u8], size: (u32, u32), repeat: (bool, bool), m: &[f32; 9], px: f32, py: f32) -> [u8; 4] {
    let qw = m[6] * px + m[7] * py + m[8];
    if qw <= 0.0 {
        return [0; 4];
    }
    let limit = |v: f32, n: u32| v.clamp(-4.0, n as f32 + 4.0);
    let mut u = (m[0] * px + m[1] * py + m[2]) / qw - 0.5;
    let mut v = (m[3] * px + m[4] * py + m[5]) / qw - 0.5;
    if !repeat.0 {
        u = limit(u, size.0);
    }
    if !repeat.1 {
        v = limit(v, size.1);
    }
    let (fu, fv) = (u.floor(), v.floor());
    let wx = ((u - fu) * 256.0 + 0.5).floor() as u32;
    let wy = ((v - fv) * 256.0 + 0.5).floor() as u32;
    let (x0, y0) = (fu as i64 as i32, fv as i64 as i32);
    let t00 = texel(src, size, repeat, x0, y0);
    let t10 = texel(src, size, repeat, x0 + 1, y0);
    let t01 = texel(src, size, repeat, x0, y0 + 1);
    let t11 = texel(src, size, repeat, x0 + 1, y0 + 1);
    let mut out = [0u8; 4];
    for k in 0..4 {
        let top = t00[k] * (256 - wx) + t10[k] * wx;
        let bottom = t01[k] * (256 - wx) + t11[k] * wx;
        out[k] = ((top * (256 - wy) + bottom * wy + 32768) >> 16) as u8;
    }
    out
}

/// The `w.region` pixels of the target, premultiplied, row by row.
pub fn resample(src: &[u8], size: (u32, u32), w: &Warp, repeat: (bool, bool), out: &mut Vec<u8>) {
    let [rx, ry, rw, rh] = w.region;
    out.clear();
    out.reserve(rw as usize * rh as usize * 4);
    for y in 0..rh {
        for x in 0..rw {
            let (px, py) = ((rx + x) as f32 + 0.5, (ry + y) as f32 + 0.5);
            out.extend(sample(src, size, repeat, &w.inv, px, py));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_integer_shift_copies_texels_and_a_half_texel_shift_averages_them() {
        let src: Vec<u8> = [[200, 0, 0, 200], [0, 100, 0, 100]].concat();
        let shift = |dx: f32| Warp { inv: [1.0, 0.0, -dx, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], region: [0, 0, 3, 1] };
        let mut out = Vec::new();
        resample(&src, (2, 1), &shift(0.0), (false, false), &mut out);
        assert_eq!(out, [[200, 0, 0, 200], [0, 100, 0, 100], [0, 100, 0, 100]].concat());
        resample(&src, (2, 1), &shift(0.5), (false, false), &mut out);
        assert_eq!(out, [[200, 0, 0, 200], [100, 50, 0, 150], [0, 100, 0, 100]].concat());
        resample(&src, (2, 1), &shift(0.0), (true, false), &mut out);
        assert_eq!(&out[8..], &[200, 0, 0, 200]);
    }

    #[test]
    fn a_pixel_behind_the_viewer_is_empty() {
        let src = vec![255u8; 16];
        let w = Warp { inv: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 1.0], region: [0, 0, 2, 1] };
        let mut out = Vec::new();
        resample(&src, (2, 2), &w, (false, false), &mut out);
        assert_eq!(&out[4..], &[0; 4]);
    }
}
