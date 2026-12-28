//! `text-decoration` lines of one text box, placed as Blink places them.

use crate::{Brush, CornerRadii, DisplayItem};
use ve_layout::outline::{GlyphStyle, PathEl, glyph_path};
use ve_layout::{GlyphRun, LayoutTree, Rect, TextFragment, TextLayout};
use ve_style::Rgba;
use ve_style::typed::{DecorationThickness, TextDecorationLine, TextDecorationSkipInk, TextDecorationStyle, UnderlineOffset};

/// One decorating box's lines, with the values of that box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Decoration {
    pub line: TextDecorationLine,
    pub style: TextDecorationStyle,
    pub color: Rgba,
    pub thickness: DecorationThickness,
    pub offset: UnderlineOffset,
    pub skip_ink: TextDecorationSkipInk,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Layer {
    /// Underline and overline are drawn under the glyphs.
    UnderGlyphs,
    /// Line-through is drawn over them.
    OverGlyphs,
}

fn thickness(d: &Decoration, font_size: f32, from_font: f32) -> f32 {
    let auto = (font_size / 10.0).max(1.0);
    match d.thickness {
        DecorationThickness::Auto => auto,
        DecorationThickness::FromFont if from_font > 0.0 => from_font.max(1.0),
        DecorationThickness::FromFont => auto,
        DecorationThickness::Px(v) => v.max(0.0),
    }
}

/// The top edge of the first line of each kind, as an offset from the baseline, and the thickness.
fn place(d: &Decoration, frag: &TextFragment, font_size: f32, kind: TextDecorationLine) -> (f32, f32) {
    if kind.underline {
        let t = thickness(d, font_size, frag.underline_size);
        let top = match d.offset {
            UnderlineOffset::Auto => (t / 2.0).ceil().max(1.0),
            UnderlineOffset::Px(v) => v,
        };
        (top, t)
    } else if kind.overline {
        let t = thickness(d, font_size, frag.underline_size);
        (-frag.ascent - t, t)
    } else {
        let t = thickness(d, font_size, frag.strikethrough_size);
        (-(frag.ascent / 3.0) - t / 2.0, t)
    }
}

/// The x ranges where glyph ink crosses the horizontal band `[y0, y1]` (page pixels), widened by `pad` on each side.
fn ink_ranges(tree: &LayoutTree, runs: &[GlyphRun], frag: &TextFragment, y0: f32, y1: f32, pad: f32) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::new();
    for run in runs {
        let Some(font) = tree.font_bytes(run.font) else { continue };
        for g in run.glyphs.iter().filter(|g| (g.y - frag.baseline).abs() < 0.01 && g.x >= frag.x - 0.01 && g.x <= frag.x + frag.w + 0.01) {
            let style = GlyphStyle { size: run.font_size, coords: &run.normalized_coords, skew: run.skew, dilate: 0.0, lift: 0.0 };
            let Some(path) = glyph_path(font, run.font.index, g.id, style) else { continue };
            for (lo, hi) in crossings(&path, y0 - g.y, y1 - g.y) {
                out.push((g.x + lo - pad, g.x + hi + pad));
            }
        }
    }
    merge(out)
}

fn merge(mut v: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<(f32, f32)> = Vec::new();
    for r in v {
        match out.last_mut() {
            Some(last) if r.0 <= last.1 => last.1 = last.1.max(r.1),
            _ => out.push(r),
        }
    }
    out
}

fn flatten(path: &[PathEl]) -> Vec<[[f32; 2]; 2]> {
    let (mut segs, mut cur, mut start) = (Vec::new(), [0.0, 0.0], [0.0, 0.0]);
    let lerp = |a: [f32; 2], b: [f32; 2], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    for el in path {
        match *el {
            PathEl::MoveTo(p) => (cur, start) = (p, p),
            PathEl::LineTo(p) => {
                segs.push([cur, p]);
                cur = p;
            }
            PathEl::QuadTo(c, p) => {
                let mut prev = cur;
                for i in 1..=8 {
                    let t = i as f32 / 8.0;
                    let q = lerp(lerp(cur, c, t), lerp(c, p, t), t);
                    segs.push([prev, q]);
                    prev = q;
                }
                cur = p;
            }
            PathEl::CurveTo(c1, c2, p) => {
                let mut prev = cur;
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let (a, b, c) = (lerp(cur, c1, t), lerp(c1, c2, t), lerp(c2, p, t));
                    let q = lerp(lerp(a, b, t), lerp(b, c, t), t);
                    segs.push([prev, q]);
                    prev = q;
                }
                cur = p;
            }
            PathEl::Close => {
                segs.push([cur, start]);
                cur = start;
            }
        }
    }
    segs
}

/// Filled x ranges of a glyph outline inside `[y0, y1]` (glyph space, y down): even-odd spans on a few scanlines.
fn crossings(path: &[PathEl], y0: f32, y1: f32) -> Vec<(f32, f32)> {
    let segs = flatten(path);
    let mut spans = Vec::new();
    for k in 0..=4 {
        let y = y0 + (y1 - y0) * k as f32 / 4.0;
        let mut xs: Vec<f32> = segs
            .iter()
            .filter(|s| (s[0][1] <= y) != (s[1][1] <= y))
            .map(|s| s[0][0] + (y - s[0][1]) / (s[1][1] - s[0][1]) * (s[1][0] - s[0][0]))
            .collect();
        xs.sort_by(f32::total_cmp);
        spans.extend(xs.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])));
    }
    spans
}

/// `[x0, x1]` minus the gaps.
fn minus(x0: f32, x1: f32, gaps: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    let mut at = x0;
    for &(a, b) in gaps {
        if b <= at || a >= x1 {
            continue;
        }
        if a > at {
            out.push((at, a));
        }
        at = at.max(b);
    }
    if at < x1 {
        out.push((at, x1));
    }
    out
}

fn solid(spans: &[(f32, f32)], y: f32, h: f32) -> Vec<(Rect, f32)> {
    spans.iter().map(|&(a, b)| (Rect { x: a, y, w: b - a, h }, 0.0)).collect()
}

/// The pieces of one line, each with its corner radius.
fn line(d: &Decoration, y: f32, t: f32, spans: &[(f32, f32)]) -> Vec<(Rect, f32)> {
    let Some(&(first, _)) = spans.first() else { return Vec::new() };
    let last = spans.last().map_or(first, |s| s.1);
    let inside = |a: f32, b: f32| spans.iter().any(|&(x0, x1)| a >= x0 - 1e-3 && b <= x1 + 1e-3);
    match d.style {
        TextDecorationStyle::Solid | TextDecorationStyle::Double => solid(spans, y, t),
        TextDecorationStyle::Dashed => {
            let (dash, period) = (t * 3.0, t * 6.0);
            let mut out = Vec::new();
            let mut x = first;
            while x < last {
                let end = (x + dash).min(last);
                out.extend(solid(&minus(x, end, &complement(spans, first, last)), y, t));
                x += period;
            }
            out
        }
        TextDecorationStyle::Dotted => {
            let mut out = Vec::new();
            let mut x = first;
            while x + t <= last + 1e-3 {
                if inside(x, x + t) {
                    out.push((Rect { x, y, w: t, h: t }, t / 2.0));
                }
                x += t * 2.0;
            }
            out
        }
        TextDecorationStyle::Wavy => {
            let (amp, wave) = (t, t * 4.0);
            let mut out = Vec::new();
            let mut x = first.floor();
            while x < last {
                let (a, b) = (x.max(first), (x + 1.0).min(last));
                if b > a && inside(a, b) {
                    let phase = (x + 0.5 - first) / wave * std::f32::consts::TAU;
                    out.push((Rect { x: a, y: y + amp * (1.0 + phase.sin()) / 2.0, w: b - a, h: t }, 0.0));
                }
                x += 1.0;
            }
            out
        }
    }
}

fn complement(spans: &[(f32, f32)], first: f32, last: f32) -> Vec<(f32, f32)> {
    let mut gaps = Vec::new();
    let mut at = first;
    for &(a, b) in spans {
        if a > at {
            gaps.push((at, a));
        }
        at = b;
    }
    if at < last {
        gaps.push((at, last));
    }
    gaps
}

fn lines(tree: &LayoutTree, runs: &[GlyphRun], d: &Decoration, kind: TextDecorationLine, frag: &TextFragment, font_size: f32) -> Vec<(Rect, f32)> {
    let (top, t) = place(d, frag, font_size, kind);
    let y = frag.baseline + top;
    let (x0, x1) = (frag.x, frag.x + frag.w);
    let skips = !kind.line_through && d.skip_ink != TextDecorationSkipInk::None;
    let mut spans = if skips { minus(x0, x1, &ink_ranges(tree, runs, frag, y, y + t, t)) } else { vec![(x0, x1)] };
    spans.retain(|s| s.1 - s.0 > 0.0);
    let mut out = line(d, y, t, &spans);
    if d.style == TextDecorationStyle::Double {
        let step = if kind.overline { -(t + 1.0) } else { t + 1.0 };
        out.extend(line(d, y + step, t, &spans));
    }
    out
}

/// Pushes the lines of every decorating box for one layer of one text box.
pub(crate) fn paint(items: &mut Vec<DisplayItem>, tree: &LayoutTree, text: &TextLayout, font_size: f32, decorations: &[Decoration], layer: Layer) {
    let only = |underline, overline, line_through| TextDecorationLine { underline, overline, line_through };
    let kinds: &[TextDecorationLine] = if layer == Layer::UnderGlyphs { &[only(true, false, false), only(false, true, false)] } else { &[only(false, false, true)] };
    for d in decorations.iter().filter(|d| d.color.a > 0) {
        for kind in kinds.iter().filter(|k| (k.underline && d.line.underline) || (k.overline && d.line.overline) || (k.line_through && d.line.line_through)) {
            for frag in &text.fragments {
                for (rect, radius) in lines(tree, &text.runs, d, *kind, frag, font_size) {
                    let radii = if radius > 0.0 { CornerRadii::circular(radius) } else { CornerRadii::default() };
                    items.push(DisplayItem::FillRect { rect, radii, brush: Brush::Solid(d.color) });
                }
            }
        }
    }
}
