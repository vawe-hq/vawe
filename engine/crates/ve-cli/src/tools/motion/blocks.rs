//! Block matching between two planes: coarse search on the half level, fine search near it and near zero,
//! mean-normalised SAD so a fade or bloom does not read as motion, then a sub-pixel Lucas-Kanade step.

use super::luma::Level;

pub const BLOCK: usize = 8;
const AREA: i32 = (BLOCK * BLOCK) as i32;
/// Search radius on the half level, so +-16 plane pixels plus the fine window.
const COARSE_RADIUS: isize = 8;
const FINE_RADIUS: isize = 2;
/// Block variance under this, in plane units squared, is flat: about 1.5 luma levels of spread.
const MIN_VARIANCE: i64 = 576;
/// The best match must leave at most 3/5 of the block's own deviation, else the block is noise and has no vector.
const MATCH_NUM: i64 = 3;
const MATCH_DEN: i64 = 5;
const MAX_SUBPIXEL: f64 = 1.5;
/// The sub-pixel offset is kept only when its squared error is under this share of the whole-pixel one.
/// Bilinear sampling halfway between pixels averages grain away and alone gets to about 0.6 on pure noise.
const SUBPIXEL_GAIN: f64 = 0.5;
/// Least ratio of the weak to the strong gradient direction (structure tensor eigenvalues) of a measurable block.
const MIN_CORNER: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Block {
    /// Too little texture to measure.
    Flat,
    /// Textured, but no shift explains it (noise, a dissolve, new content).
    Unmatched,
    /// Content moved by (u, v) plane pixels from the previous plane to this one.
    Moved { u: f64, v: f64 },
}

impl Block {
    pub fn moved(&self) -> Option<(f64, f64)> {
        match *self {
            Block::Moved { u, v } => Some((u, v)),
            _ => None,
        }
    }
}

pub fn grid(level: &Level) -> (usize, usize) {
    (level.plane.w / BLOCK, level.plane.h / BLOCK)
}

/// `Σ |64 (c - p) - (Σc - Σp)|`: SAD after both blocks lose their mean, stopped early once past `limit`.
fn sad(cur: &Level, prev: &Level, x0: usize, y0: usize, cur_sum: i32, (px, py): (usize, usize), limit: i32) -> i32 {
    let w = cur.plane.w;
    let offset = cur_sum - prev.block_sum(px, py, BLOCK) as i32;
    let mut total = 0;
    for j in 0..BLOCK {
        let c = &cur.plane.px[(y0 + j) * w + x0..][..BLOCK];
        let p = &prev.plane.px[(py + j) * w + px..][..BLOCK];
        total += c.iter().zip(p).map(|(c, p)| (AREA * (c - p) - offset).abs()).sum::<i32>();
        if total >= limit {
            return total;
        }
    }
    total
}

#[derive(Clone, Copy)]
struct Best {
    sad: i32,
    s: (isize, isize),
}

impl Best {
    fn beats(&self, sad: i32, s: (isize, isize)) -> bool {
        (sad, s.0 * s.0 + s.1 * s.1) < (self.sad, self.s.0 * self.s.0 + self.s.1 * self.s.1)
    }
}

/// A block of the current plane: its top-left corner and the sum of its values.
#[derive(Clone, Copy)]
struct Probe {
    x0: usize,
    y0: usize,
    sum: i32,
}

fn search(cur: &Level, prev: &Level, Probe { x0, y0, sum: cur_sum }: Probe, centre: (isize, isize), radius: isize, best: &mut Best) {
    let (max_x, max_y) = ((prev.plane.w - BLOCK) as isize, (prev.plane.h - BLOCK) as isize);
    for sy in centre.1 - radius..=centre.1 + radius {
        let py = y0 as isize + sy;
        if py < 0 || py > max_y {
            continue;
        }
        for sx in centre.0 - radius..=centre.0 + radius {
            let px = x0 as isize + sx;
            if px < 0 || px > max_x {
                continue;
            }
            let d = sad(cur, prev, x0, y0, cur_sum, (px as usize, py as usize), best.sad.saturating_add(1));
            if best.beats(d, (sx, sy)) {
                *best = Best { sad: d, s: (sx, sy) };
            }
        }
    }
}

fn block_stats(level: &Level, x0: usize, y0: usize) -> (i32, i64) {
    let mut sum = 0i64;
    let mut sq = 0i64;
    for j in 0..BLOCK {
        for &v in &level.plane.px[(y0 + j) * level.plane.w + x0..][..BLOCK] {
            sum += v as i64;
            sq += v as i64 * v as i64;
        }
    }
    let n = AREA as i64;
    (sum as i32, (n * sq - sum * sum) / (n * n))
}

pub fn textured(level: &Level) -> usize {
    let (cols, rows) = grid(level);
    (0..rows).flat_map(|by| (0..cols).map(move |bx| (bx, by))).filter(|&(bx, by)| block_stats(level, bx * BLOCK, by * BLOCK).1 >= MIN_VARIANCE).count()
}

/// Shift of each half-level block from the previous half level; a coarse guess for the four plane blocks under it.
fn coarse_shifts(cur: &Level, prev: &Level) -> (usize, Vec<(isize, isize)>) {
    let (cols, rows) = grid(cur);
    let mut shifts = Vec::with_capacity(cols * rows);
    for by in 0..rows {
        for bx in 0..cols {
            let (x0, y0) = (bx * BLOCK, by * BLOCK);
            let (sum, _) = block_stats(cur, x0, y0);
            // Starting from the zero shift's SAD lets most candidates stop after a row or two.
            let mut best = Best { sad: sad(cur, prev, x0, y0, sum, (x0, y0), i32::MAX), s: (0, 0) };
            search(cur, prev, Probe { x0, y0, sum }, (0, 0), COARSE_RADIUS, &mut best);
            shifts.push(best.s);
        }
    }
    (cols, shifts)
}

/// Lucas-Kanade on the mean-removed block: the offset `d` with prev(x + d) closest to cur(x), starting at `start`.
/// `None` for a block whose texture runs one way only (a straight edge): its shift along the edge is unknown.
fn refine(cur: &Level, prev: &Level, x0: usize, y0: usize, start: (isize, isize)) -> Option<(f64, f64)> {
    let c = &cur.plane;
    let n = AREA as f64;
    let mut values = [0.0; BLOCK * BLOCK];
    let mut grads = [(0.0, 0.0); BLOCK * BLOCK];
    let (mut gxx, mut gxy, mut gyy) = (0.0, 0.0, 0.0);
    for j in 0..BLOCK {
        for i in 0..BLOCK {
            let (x, y) = ((x0 + i) as isize, (y0 + j) as isize);
            let g = ((c.clamped(x + 1, y) - c.clamped(x - 1, y)) as f64 / 2.0, (c.clamped(x, y + 1) - c.clamped(x, y - 1)) as f64 / 2.0);
            values[j * BLOCK + i] = c.at(x0 + i, y0 + j) as f64;
            grads[j * BLOCK + i] = g;
            gxx += g.0 * g.0;
            gxy += g.0 * g.1;
            gyy += g.1 * g.1;
        }
    }
    let start = (start.0 as f64, start.1 as f64);
    let det = gxx * gyy - gxy * gxy;
    let half_trace = (gxx + gyy) / 2.0;
    let spread = ((gxx - gyy) * (gxx - gyy) / 4.0 + gxy * gxy).sqrt();
    if half_trace - spread < MIN_CORNER * (half_trace + spread) {
        return None;
    }
    let mean_c = values.iter().sum::<f64>() / n;
    let mut d = start;
    let mut sampled = [0.0; BLOCK * BLOCK];
    let mut start_error = None;
    let mut best = (f64::MAX, start);
    for _ in 0..4 {
        for j in 0..BLOCK {
            for i in 0..BLOCK {
                sampled[j * BLOCK + i] = prev.plane.bilinear((x0 + i) as f64 + d.0, (y0 + j) as f64 + d.1);
            }
        }
        let mean_p = sampled.iter().sum::<f64>() / n;
        let (mut bx, mut by, mut error) = (0.0, 0.0, 0.0);
        for k in 0..BLOCK * BLOCK {
            let e = (values[k] - mean_c) - (sampled[k] - mean_p);
            bx += grads[k].0 * e;
            by += grads[k].1 * e;
            error += e * e;
        }
        start_error.get_or_insert(error);
        if error < best.0 {
            best = (error, d);
        }
        let step = ((gyy * bx - gxy * by) / det, (gxx * by - gxy * bx) / det);
        d = ((d.0 + step.0).clamp(start.0 - MAX_SUBPIXEL, start.0 + MAX_SUBPIXEL), (d.1 + step.1).clamp(start.1 - MAX_SUBPIXEL, start.1 + MAX_SUBPIXEL));
        if step.0.abs() < 0.01 && step.1.abs() < 0.01 {
            break;
        }
    }
    match start_error {
        Some(e0) if best.0 < SUBPIXEL_GAIN * e0 => Some(best.1),
        _ => Some(start),
    }
}

/// One entry per block of `grid(cur)`, row by row.
pub fn match_blocks(cur: &Level, prev: &Level, cur_half: &Level, prev_half: &Level) -> Vec<Block> {
    let (cols, rows) = grid(cur);
    let (coarse_cols, coarse) = coarse_shifts(cur_half, prev_half);
    let mut out = Vec::with_capacity(cols * rows);
    for by in 0..rows {
        for bx in 0..cols {
            let (x0, y0) = (bx * BLOCK, by * BLOCK);
            let (sum, variance) = block_stats(cur, x0, y0);
            if variance < MIN_VARIANCE {
                out.push(Block::Flat);
                continue;
            }
            let deviation: i64 = (0..BLOCK).flat_map(|j| cur.plane.px[(y0 + j) * cur.plane.w + x0..][..BLOCK].iter()).map(|&v| (AREA * v - sum).abs() as i64).sum();
            let zero = sad(cur, prev, x0, y0, sum, (x0, y0), i32::MAX);
            let mut best = Best { sad: zero, s: (0, 0) };
            search(cur, prev, Probe { x0, y0, sum }, (0, 0), FINE_RADIUS, &mut best);
            let guess = coarse.get((by / 2) * coarse_cols + bx / 2).filter(|_| bx / 2 < coarse_cols).map_or((0, 0), |s| (2 * s.0, 2 * s.1));
            if guess != (0, 0) {
                search(cur, prev, Probe { x0, y0, sum }, guess, FINE_RADIUS, &mut best);
            }
            // A shift less than a third better than none is grain; the sub-pixel step still finds a slow move from zero.
            if (zero as i64) * 3 <= (best.sad as i64) * 4 {
                best = Best { sad: zero, s: (0, 0) };
            }
            if best.sad as i64 * MATCH_DEN > deviation * MATCH_NUM {
                out.push(Block::Unmatched);
                continue;
            }
            out.push(match refine(cur, prev, x0, y0, best.s) {
                Some(d) => Block::Moved { u: -d.0, v: -d.1 },
                None => Block::Unmatched,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::luma::{Plane, blur, half};
    use super::*;

    /// A smooth random field: hashed values on a 6-pixel lattice, bilinear between, sampled at an offset.
    fn field(w: usize, h: usize, dx: f64, dy: f64) -> Plane {
        let hash = |x: i64, y: i64| -> f64 {
            let mut v = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            v ^= v >> 13;
            v = v.wrapping_mul(0x5bd1_e995);
            v ^= v >> 15;
            (v % 4000) as f64
        };
        let at = |x: f64, y: f64| {
            let (gx, gy) = (x / 6.0, y / 6.0);
            let (x0, y0) = (gx.floor(), gy.floor());
            let (fx, fy) = (gx - x0, gy - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let top = hash(x0, y0) * (1.0 - fx) + hash(x0 + 1, y0) * fx;
            let bottom = hash(x0, y0 + 1) * (1.0 - fx) + hash(x0 + 1, y0 + 1) * fx;
            top * (1.0 - fy) + bottom * fy
        };
        let px = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| at(x as f64 - dx + 100.0, y as f64 - dy + 100.0).round() as i32).collect();
        blur(&Plane { w, h, px })
    }

    fn levels(p: Plane) -> (Level, Level) {
        let h = half(&p);
        (Level::new(p), Level::new(h))
    }

    /// Median of each component over the matched blocks; border blocks whose content came from outside the plane are outliers.
    fn mean_motion(blocks: &[Block]) -> (f64, f64, usize) {
        let moved: Vec<(f64, f64)> = blocks.iter().filter_map(Block::moved).collect();
        let median = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(0.0)
        };
        (median(moved.iter().map(|m| m.0).collect()), median(moved.iter().map(|m| m.1).collect()), moved.len())
    }

    #[test]
    fn a_shifted_field_reads_as_its_shift_also_past_the_fine_window() {
        for shift in [(0.0, 0.0), (1.3, -0.6), (-11.0, 7.5)] {
            let (prev, prev_half) = levels(field(120, 64, 0.0, 0.0));
            let (cur, cur_half) = levels(field(120, 64, shift.0, shift.1));
            let blocks = match_blocks(&cur, &prev, &cur_half, &prev_half);
            let (u, v, n) = mean_motion(&blocks);
            assert!(n > blocks.len() / 2, "{shift:?}: only {n} of {} blocks matched", blocks.len());
            assert!((u - shift.0).abs() < 0.15 && (v - shift.1).abs() < 0.15, "{shift:?} read as ({u:.3}, {v:.3})");
        }
    }

    #[test]
    fn a_brightness_fade_is_not_motion_and_flat_blocks_are_flat() {
        let (prev, prev_half) = levels(field(64, 32, 0.0, 0.0));
        let brighter = Plane { px: prev.plane.px.iter().map(|v| v + 300).collect(), ..prev.plane.clone() };
        let (cur, cur_half) = levels(brighter);
        let (u, v, n) = mean_motion(&match_blocks(&cur, &prev, &cur_half, &prev_half));
        assert!(n > 0 && u.abs() < 0.01 && v.abs() < 0.01, "({u}, {v}) over {n}");
        let (flat, flat_half) = levels(Plane { w: 64, h: 32, px: vec![1000; 64 * 32] });
        assert!(match_blocks(&flat, &flat, &flat_half, &flat_half).iter().all(|b| *b == Block::Flat));
    }
}
