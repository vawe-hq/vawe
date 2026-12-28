//! Gaussian blur as three box blurs per axis, on premultiplied RGBA8.

use tiny_skia::Pixmap;

fn box_sizes(sigma: f32) -> [usize; 3] {
    let n = 3.0f32;
    let ideal = (12.0 * sigma * sigma / n + 1.0).sqrt().floor();
    let mut wl = ideal as i64;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wl = wl.max(1);
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - n * (wl * wl) as f32 - 4.0 * n * wl as f32 - 3.0 * n) / (-4.0 * wl as f32 - 4.0)).round() as i64;
    let mut out = [0usize; 3];
    for (i, o) in out.iter_mut().enumerate() {
        *o = if (i as i64) < m { wl } else { wu } as usize;
    }
    out
}

fn box_line(src: &[u8], dst: &mut [u8], len: usize, stride: usize, radius: usize) {
    let r = radius as i64;
    let win = (2 * r + 1) as u32;
    for c in 0..4 {
        let at = |i: i64| -> u32 { if i < 0 || i >= len as i64 { 0 } else { src[i as usize * stride + c] as u32 } };
        let mut sum: u32 = 0;
        for i in -r..=r {
            sum += at(i);
        }
        for i in 0..len as i64 {
            dst[i as usize * stride + c] = ((sum + win / 2) / win) as u8;
            sum = sum + at(i + r + 1) - at(i - r);
        }
    }
}

/// Blurs `rect` (x, y, w, h) of the pixmap in place. Pixels outside the pixmap count as transparent.
pub fn gaussian(pm: &mut Pixmap, sigma_x: f32, sigma_y: f32) {
    let (w, h) = (pm.width() as usize, pm.height() as usize);
    let data = pm.data_mut();
    let mut tmp = vec![0u8; data.len()];
    if sigma_x > 0.01 {
        for s in box_sizes(sigma_x) {
            let r = (s - 1) / 2;
            for y in 0..h {
                let row = y * w * 4;
                box_line(&data[row..row + w * 4], &mut tmp[row..row + w * 4], w, 4, r);
            }
            data.copy_from_slice(&tmp);
        }
    }
    if sigma_y > 0.01 {
        let mut col_in = vec![0u8; h * 4];
        let mut col_out = vec![0u8; h * 4];
        for s in box_sizes(sigma_y) {
            let r = (s - 1) / 2;
            for x in 0..w {
                for y in 0..h {
                    let i = (y * w + x) * 4;
                    col_in[y * 4..y * 4 + 4].copy_from_slice(&data[i..i + 4]);
                }
                box_line(&col_in, &mut col_out, h, 4, r);
                for y in 0..h {
                    let i = (y * w + x) * 4;
                    data[i..i + 4].copy_from_slice(&col_out[y * 4..y * 4 + 4]);
                }
            }
        }
    }
}
