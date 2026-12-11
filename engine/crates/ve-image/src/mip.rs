//! Mipmaps built as Skia builds them (`SkMipmap`), and the level Chrome draws a minified image from.

/// The mip level Chrome's compositor uploads for an image of `size` drawn at `target` device pixels:
/// the smallest level that is still at least `target` in both axes (cc `MipMapUtil::GetLevelForSize`).
pub fn level_for(size: (u32, u32), target: (f32, f32)) -> u32 {
    let axis = |s: u32, t: f32| {
        let mut level = 0;
        while s >> (level + 1) > 0 && (s >> (level + 1)) as f32 >= t {
            level += 1;
        }
        level
    };
    axis(size.0, target.0).min(axis(size.1, target.1))
}

/// The taps of one source axis for one output pixel: `[1]` at size 1, `[1,1]` at an even size, `[1,2,1]` at an odd one.
fn taps(size: u32) -> &'static [u32] {
    match size {
        1 => &[1],
        s if s % 2 == 0 => &[1, 1],
        _ => &[1, 2, 1],
    }
}

/// The next mip level of premultiplied RGBA8: half the size, each pixel the weighted sum of its taps shifted down, as Skia's
/// `downsample_*` procs do (they truncate).
pub fn half(rgba: &[u8], w: u32, h: u32) -> (Vec<u8>, u32, u32) {
    let (ow, oh) = ((w / 2).max(1), (h / 2).max(1));
    let (tx, ty) = (taps(w), taps(h));
    let shift = (tx.iter().sum::<u32>() * ty.iter().sum::<u32>()).trailing_zeros();
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        for x in 0..ow {
            let mut sum = [0u32; 4];
            for (j, wy) in ty.iter().enumerate() {
                let sy = (2 * y + j as u32).min(h - 1);
                for (i, wx) in tx.iter().enumerate() {
                    let sx = (2 * x + i as u32).min(w - 1);
                    let p = ((sy * w + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += rgba[p + c] as u32 * wx * wy;
                    }
                }
            }
            let o = ((y * ow + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (sum[c] >> shift) as u8;
            }
        }
    }
    (out, ow, oh)
}

/// Premultiplied RGBA8 at mip `level`.
pub fn level(rgba: &[u8], w: u32, h: u32, level: u32) -> (Vec<u8>, u32, u32) {
    let mut cur = (rgba.to_vec(), w, h);
    for _ in 0..level {
        cur = half(&cur.0, cur.1, cur.2);
    }
    cur
}

pub fn premultiply(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
}

pub fn unpremultiply(rgba: &mut [u8]) {
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_is_the_smallest_still_as_big_as_the_target() {
        assert_eq!(level_for((256, 256), (64.0, 64.0)), 2);
        assert_eq!(level_for((256, 256), (65.0, 65.0)), 1);
        assert_eq!(level_for((256, 256), (300.0, 300.0)), 0);
        assert_eq!(level_for((256, 64), (64.0, 8.0)), 2);
        assert_eq!(level_for((1, 1), (0.1, 0.1)), 0);
    }

    #[test]
    fn even_sizes_average_two_by_two_and_odd_sizes_take_one_two_one() {
        let px = |v: u8| [v, v, v, 255];
        let row: Vec<u8> = [0u8, 100, 200, 40].iter().flat_map(|&v| px(v)).collect();
        let (out, w, h) = half(&[row.clone(), row].concat(), 4, 2);
        assert_eq!((w, h, out[0], out[4]), (2, 1, 50, 120));
        let odd: Vec<u8> = [0u8, 100, 200].iter().flat_map(|&v| px(v)).collect();
        let (out, w, _) = half(&[odd.clone(), odd].concat(), 3, 2);
        assert_eq!((w, out[0], out[3]), (1, 100, 255), "(0 + 2*100 + 200) / 4");
        let (out, ..) = half(&[px(3), px(0), px(0), px(0)].concat(), 2, 2);
        assert_eq!(out[0], 0, "Skia truncates: 3 / 4 is 0");
    }
}
