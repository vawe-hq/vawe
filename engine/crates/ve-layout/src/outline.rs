//! Glyph outlines as paths, with the dilation that Chrome's glyph rasteriser on macOS gives text.

use std::collections::HashMap;
use std::sync::Arc;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::types::F2Dot14;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::GlyphRun;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathEl {
    MoveTo([f32; 2]),
    LineTo([f32; 2]),
    QuadTo([f32; 2], [f32; 2]),
    CurveTo([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

impl PathEl {
    fn points(&self) -> Vec<[f32; 2]> {
        match *self {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
            PathEl::QuadTo(a, p) => vec![a, p],
            PathEl::CurveTo(a, b, p) => vec![a, b, p],
            PathEl::Close => vec![],
        }
    }

    fn with_points(&self, p: &[[f32; 2]]) -> PathEl {
        match self {
            PathEl::MoveTo(_) => PathEl::MoveTo(p[0]),
            PathEl::LineTo(_) => PathEl::LineTo(p[0]),
            PathEl::QuadTo(..) => PathEl::QuadTo(p[0], p[1]),
            PathEl::CurveTo(..) => PathEl::CurveTo(p[0], p[1], p[2]),
            PathEl::Close => PathEl::Close,
        }
    }
}

/// How one glyph is drawn: its size in pixels, variable-font coordinates, a horizontal skew (tan of the slant angle,
/// positive leans right), the outward offset of its edges in pixels and an upward shift in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphStyle<'a> {
    pub size: f32,
    pub coords: &'a [i16],
    pub skew: f32,
    pub dilate: f32,
    pub lift: f32,
}

/// The outline of `glyph` relative to its origin, in pixels with y down; `None` when the font or glyph cannot be read.
pub fn glyph_path(font: &[u8], index: u32, glyph: u32, style: GlyphStyle) -> Option<Vec<PathEl>> {
    let font = FontRef::from_index(font, index).ok()?;
    let outline = font.outline_glyphs().get(GlyphId::new(glyph))?;
    let coords: Vec<F2Dot14> = style.coords.iter().map(|c| F2Dot14::from_bits(*c)).collect();
    let mut pen = Collect(Vec::new());
    outline.draw(DrawSettings::unhinted(Size::new(style.size), LocationRef::new(&coords)), &mut pen).ok()?;
    let path = if style.dilate > 0.0 { embolden(&pen.0, style.dilate) } else { pen.0 };
    let map = |p: [f32; 2]| [p[0] + p[1] * style.skew, -p[1] - style.lift];
    Some(path.iter().map(|el| el.with_points(&el.points().into_iter().map(map).collect::<Vec<_>>())).collect())
}

/// The outward offset, in device pixels, of the edges of a glyph drawn at `ppem` device pixels per em. Chrome on
/// macOS rasterises glyphs with Core Text font smoothing, which widens them by this much on each side and raises their
/// top edges by twice this much, the bottom edges staying put. Fitted to the edges and the ink of Archivo stems and
/// dashes in Chrome frames at 10 to 100 px.
pub fn smoothing_dilation(ppem: f32) -> f32 {
    (ppem * 0.0057).clamp(0.0, 0.3)
}

type Paths = HashMap<u32, Option<Arc<Vec<PathEl>>>>;

/// Glyph paths by run style and glyph id, kept across frames by one compositor.
#[derive(Default)]
pub struct GlyphCache {
    runs: HashMap<RunKey, Paths>,
}

/// A run's font and `GlyphStyle`, floats as bits.
#[derive(Clone, PartialEq, Eq, Hash)]
struct RunKey {
    blob_id: u64,
    index: u32,
    coords: Vec<i16>,
    style: [u32; 4],
}

impl GlyphCache {
    /// The path of each glyph of `run` (relative to its origin, y down) drawn at `device_scale` device pixels per run
    /// pixel: synthetic skew and bold, then Chrome's smoothing dilation. `None` for a glyph the font cannot draw.
    pub fn run_paths(&mut self, font: &[u8], run: &GlyphRun, device_scale: f32) -> Vec<Option<Arc<Vec<PathEl>>>> {
        let smoothing = if device_scale > 1e-3 { smoothing_dilation(run.font_size * device_scale) / device_scale } else { 0.0 };
        let style = GlyphStyle { size: run.font_size, coords: &run.normalized_coords, skew: run.skew, dilate: smoothing + run.embolden, lift: smoothing };
        if self.runs.len() > 512 {
            self.runs.clear();
        }
        let key = RunKey {
            blob_id: run.font.blob_id,
            index: run.font.index,
            coords: run.normalized_coords.clone(),
            style: [style.size, style.skew, style.dilate, style.lift].map(f32::to_bits),
        };
        let paths = self.runs.entry(key).or_default();
        run.glyphs.iter().map(|g| paths.entry(g.id).or_insert_with(|| glyph_path(font, run.font.index, g.id, style).map(Arc::new)).clone()).collect()
    }
}

struct Collect(Vec<PathEl>);

impl OutlinePen for Collect {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(PathEl::MoveTo([x, y]));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(PathEl::LineTo([x, y]));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.push(PathEl::QuadTo([cx0, cy0], [x, y]));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.push(PathEl::CurveTo([cx0, cy0], [cx1, cy1], [x, y]));
    }
    fn close(&mut self) {
        self.0.push(PathEl::Close);
    }
}

/// Moves every point, on and off the curve, along the bisector of its two edges so that each edge moves `amount`
/// outward and each counter shrinks: FreeType's `FT_Outline_EmboldenXY` with equal strengths, y up.
fn embolden(path: &[PathEl], amount: f32) -> Vec<PathEl> {
    let contours = contours(path);
    let area: f32 = contours.iter().map(|c| signed_area(&c.points)).sum();
    if area == 0.0 {
        return path.to_vec();
    }
    // Outward is to the right of travel on a counter-clockwise (positive area, y up) outline.
    let side = area.signum();
    let mut out = Vec::with_capacity(path.len());
    for c in &contours {
        let moved = offset_ring(&c.points, amount, side);
        let mut k = 0;
        for el in &path[c.els.clone()] {
            let n = el.points().len();
            out.push(el.with_points(&moved[k..k + n]));
            k += n;
        }
    }
    out
}

struct Contour {
    els: std::ops::Range<usize>,
    points: Vec<[f32; 2]>,
}

fn contours(path: &[PathEl]) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    for (i, el) in path.iter().enumerate() {
        if matches!(el, PathEl::MoveTo(_)) || out.is_empty() {
            out.push(Contour { els: i..i, points: Vec::new() });
        }
        let c = out.last_mut().expect("a contour is open");
        c.els.end = i + 1;
        c.points.extend(el.points());
    }
    out
}

fn signed_area(p: &[[f32; 2]]) -> f32 {
    (0..p.len())
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f32>()
        / 2.0
}

/// The points of one closed contour moved outward. A point that repeats its predecessor (the explicit closing point
/// of a contour) moves with it.
fn offset_ring(p: &[[f32; 2]], amount: f32, side: f32) -> Vec<[f32; 2]> {
    let n = p.len();
    let same = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
    let unit = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt();
        [dx / l, dy / l]
    };
    let prev = |i: usize| (1..n).map(|k| p[(i + n - k) % n]).find(|&q| !same(q, p[i]));
    let next = |i: usize| (1..n).map(|k| p[(i + k) % n]).find(|&q| !same(q, p[i]));
    (0..n)
        .map(|i| {
            let (Some(a), Some(b)) = (prev(i), next(i)) else { return p[i] };
            let (vin, vout) = (unit(a, p[i]), unit(p[i], b));
            let d = vin[0] * vout[0] + vin[1] * vout[1];
            // FreeType leaves a point whose edges turn by more than about 160 degrees in place.
            if d <= -0.9375 {
                return p[i];
            }
            // The outward normals of both edges, summed: a miter of length amount / cos(half the turn).
            let shift = [side * (vin[1] + vout[1]), -side * (vin[0] + vout[0])];
            let q = side * (vout[0] * vin[1] - vout[1] * vin[0]);
            // A short edge between sharp turns would move past its neighbours: FreeType caps the miter there.
            let s = if q <= 1.0 + d { amount / (1.0 + d) } else { amount / q };
            [p[i][0] + shift[0] * s, p[i][1] + shift[1] * s]
        })
        .collect()
}

/// The synthetic skew and bold of a run, as `GlyphRun::skew` and `GlyphRun::embolden` hold them. Skia's fake bold
/// strokes the outline `size / 24` wide at 9 px and below, `size / 32` from 36 px, linear between; half of it lies
/// outside the outline.
pub(crate) fn synthesis(skew_degrees: Option<f32>, embolden: bool, size: f32) -> (f32, f32) {
    let skew = skew_degrees.map_or(0.0, |d| d.to_radians().tan());
    let t = ((size - 9.0) / (36.0 - 9.0)).clamp(0.0, 1.0);
    let bold = if embolden { size * (1.0 / 24.0 + t * (1.0 / 32.0 - 1.0 / 24.0)) / 2.0 } else { 0.0 };
    (skew, bold)
}
