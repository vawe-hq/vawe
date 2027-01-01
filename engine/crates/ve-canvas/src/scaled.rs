//! A picture in an upright rectangle: the bytes tiny-skia makes, without its general pipeline. The math and its order are those of
//! its `highp` stages, which it uses for every picture, so a pixel never depends on which of the two drew it.

use tiny_skia::{FillRule, FilterQuality, Paint, Path, PathBuilder, PathSegment, Pattern, Pixmap, Rect, SpreadMode, Transform};

const FROM_BYTE: f32 = 1.0 / 255.0;
/// Above this side tiny-skia draws in tiles of its own.
const MAX_SIDE: u32 = 8191;

/// The two neighbours of a sample on one axis and their weights.
struct Tap {
    at: [usize; 2],
    weight: [f32; 2],
}

fn tap(device: u32, scale: f32, offset: f32, side: u32) -> Tap {
    let last = f32::from_bits((side as f32).to_bits() - 1);
    let c = (device as f32 + 0.5) * scale + offset;
    let f = (c + 0.5) - (c + 0.5).floor();
    let first = c - 0.5;
    let at = |v: f32| v.max(0.0).min(last) as usize;
    Tap { at: [at(first), at(first + 1.0)], weight: [1.0 - f, f] }
}

/// The device rectangle of an upright rectangular path.
fn upright(path: &Path) -> Option<Rect> {
    let mut segments = path.segments();
    let Some(PathSegment::MoveTo(a)) = segments.next() else { return None };
    let mut line = || if let Some(PathSegment::LineTo(p)) = segments.next() { Some(p) } else { None };
    let (b, c, d) = (line()?, line()?, line()?);
    let closed = segments.next() == Some(PathSegment::Close) && segments.next().is_none();
    let square = closed && a.y == b.y && b.x == c.x && c.y == d.y && d.x == a.x;
    square.then(|| path.bounds())
}

/// The pixels from `lo` to `hi` that the edges do not touch, one more pixel away from an edge between two pixels.
fn inner(lo: f32, hi: f32, side: u32) -> (u32, u32) {
    let first = if lo.fract() == 0.0 { lo } else { lo.ceil() + 1.0 };
    let end = if hi.fract() == 0.0 { hi } else { hi.floor() - 1.0 };
    (first.clamp(0.0, side as f32) as u32, end.clamp(0.0, side as f32) as u32)
}

fn load(data: &[u8], pixel: usize) -> [f32; 4] {
    let p = &data[pixel * 4..pixel * 4 + 4];
    [p[0] as f32 * FROM_BYTE, p[1] as f32 * FROM_BYTE, p[2] as f32 * FROM_BYTE, p[3] as f32 * FROM_BYTE]
}

fn add(sum: &mut [f32; 4], weight: f32, c: [f32; 4]) {
    for (s, c) in sum.iter_mut().zip(c) {
        *s += weight * c;
    }
}

fn row(out: &mut [u8], image: &Pixmap, columns: &[Tap], y: &Tap, alpha: f32) {
    let (data, w) = (image.data(), image.width() as usize);
    let [above, below] = y.at.map(|at| &data[at * w * 4..(at + 1) * w * 4]);
    for (px, x) in out.as_chunks_mut::<4>().0.iter_mut().zip(columns) {
        let mut c = [0.0f32; 4];
        add(&mut c, x.weight[0] * y.weight[0], load(above, x.at[0]));
        add(&mut c, x.weight[1] * y.weight[0], load(above, x.at[1]));
        add(&mut c, x.weight[0] * y.weight[1], load(below, x.at[0]));
        add(&mut c, x.weight[1] * y.weight[1], load(below, x.at[1]));
        let c = c.map(|v| v * alpha);
        let (under, clear) = (load(px, 0), 1.0 - c[3]);
        for i in 0..4 {
            px[i] = ((under[i] * clear + c[i]).clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
        }
    }
}

/// One row of an unscaled picture over what is there.
fn copy_row(out: &mut [u8], src: &[u8]) {
    for (px, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
        let clear = 255 - s[3] as u16;
        for i in 0..4 {
            px[i] = (s[i] as u16 + (px[i] as u16 * clear + 127) / 255) as u8;
        }
    }
}

/// Where column or row `from` of the target sits in the picture, when `from..to` lies in it and the offset is whole.
fn unscaled(from: u32, to: u32, offset: f32, side: u32) -> Option<usize> {
    let whole = offset.fract() == 0.0 && from as f32 + offset >= 0.0 && to as f32 + offset <= side as f32;
    whole.then_some((from as f32 + offset) as usize)
}

/// Fills `path` with `image` under `ts`, source over, with bilinear sampling. False, with nothing drawn, when the case is not the simple one.
pub(crate) fn fill(target: &mut Pixmap, path: &Path, image: &Pixmap, alpha: f32, ts: Transform) -> bool {
    let (w, h) = (target.width(), target.height());
    let Some(inv) = ts.invert().filter(|m| m.kx == 0.0 && m.ky == 0.0) else { return false };
    let Some(r) = path.clone().transform(ts).as_ref().and_then(upright) else { return false };
    if w.max(h) > MAX_SIDE {
        return false;
    }
    let ((x0, x1), (y0, y1)) = (inner(r.left(), r.right(), w), inner(r.top(), r.bottom(), h));
    if x1 <= x0 || y1 <= y0 {
        return false;
    }
    let plain = inv.sx == 1.0 && inv.sy == 1.0;
    let start = unscaled(x0, x1, inv.tx, image.width()).zip(unscaled(y0, y1, inv.ty, image.height()));
    if plain && (alpha != 1.0 || start.is_none()) {
        return false;
    }
    let (fx0, fx1, fy0, fy1) = (x0 as f32, x1 as f32, y0 as f32, y1 as f32);
    let edges = [(r.left(), r.top(), r.right(), fy0), (r.left(), fy1, r.right(), r.bottom()), (r.left(), fy0, fx0, fy1), (fx1, fy0, r.right(), fy1)];
    let shader = Pattern::new(image.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, alpha, ts);
    let paint = Paint { shader, anti_alias: true, ..Paint::default() };
    for (l, t, r, b) in edges {
        if l < r
            && t < b
            && l < w as f32
            && t < h as f32
            && r > 0.0
            && b > 0.0
            && let Some(edge) = Rect::from_ltrb(l, t, r, b)
        {
            target.fill_path(&PathBuilder::from_rect(edge), &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    let alpha = alpha.clamp(0.0, 1.0);
    let columns: Vec<Tap> = (x0..x1).map(|x| tap(x, inv.sx, inv.tx, image.width())).collect();
    let stride = w as usize * 4;
    for y in y0..y1 {
        let line = &mut target.data_mut()[y as usize * stride..][x0 as usize * 4..x1 as usize * 4];
        match start.filter(|_| plain) {
            Some((sx, sy)) => copy_row(line, &image.data()[((sy + (y - y0) as usize) * image.width() as usize + sx) * 4..]),
            None => row(line, image, &columns, &tap(y, inv.sy, inv.ty, image.height()), alpha),
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(w: u32, h: u32, seed: &mut u32, opaque: bool) -> Pixmap {
        let mut p = Pixmap::new(w, h).unwrap();
        for px in p.data_mut().as_chunks_mut::<4>().0 {
            let a = if opaque { 255 } else { (next(seed) * 256.0) as u32 };
            *px = [0, 1, 2, 3].map(|i| if i == 3 { a as u8 } else { (next(seed) * (a + 1) as f32) as u8 });
        }
        p
    }

    fn next(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 8) as f32 / (1u32 << 24) as f32
    }

    #[test]
    fn every_scaled_picture_has_the_bytes_of_tiny_skia() {
        let (mut seed, mut drawn, mut clear_copies) = (7u32, 0, 0);
        for case in 0..600 {
            let image = noise(1 + (next(&mut seed) * 90.0) as u32, 1 + (next(&mut seed) * 90.0) as u32, &mut seed, case % 2 == 0);
            let mut ours = noise(97, 71, &mut seed, case % 3 == 0);
            let mut theirs = ours.clone();
            let whole = case % 5 == 0;
            let mut at = |span: f32, from: f32| {
                let v = next(&mut seed) * span + from;
                if whole { v.round() } else { v }
            };
            let (x, y, dw, dh) = (at(90.0, -30.0), at(70.0, -25.0), at(130.0, 2.0), at(100.0, 2.0));
            let flip = if case % 7 == 0 { -1.0 } else { 1.0 };
            let (iw, ih) = (image.width() as f32, image.height() as f32);
            let scaled = Transform::from_row(flip * dw / iw, 0.0, 0.0, dh / ih, if flip < 0.0 { x + dw } else { x }, y);
            let copy = case % 5 == 1;
            let ts = if copy { Transform::from_translate(x.round(), y.round()) } else { scaled };
            let alpha = if case % 4 == 0 { 0.37 } else { 1.0 };
            let path = PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, iw, ih).unwrap());
            let shader = Pattern::new(image.as_ref(), SpreadMode::Pad, FilterQuality::Bilinear, alpha, Transform::identity());
            theirs.fill_path(&path, &Paint { shader, anti_alias: true, ..Paint::default() }, FillRule::Winding, ts, None);
            if fill(&mut ours, &path, &image, alpha, ts) {
                drawn += 1;
                clear_copies += (copy && case % 2 == 1) as u32;
                let off = ours.data().iter().zip(theirs.data()).position(|(a, b)| a != b);
                assert_eq!(off, None, "case {case}: {ts:?} alpha {alpha}, image {iw}x{ih}");
            }
        }
        assert!(drawn > 400 && clear_copies > 30, "{drawn} cases took the direct path, {clear_copies} of them see-through copies");
    }
}
