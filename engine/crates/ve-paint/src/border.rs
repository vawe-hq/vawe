//! Borders and outlines as filled paths, split per side the way Chrome's `BoxBorderPainter` splits them.

use kurbo::{BezPath, Circle, ParamCurve, ParamCurveArclen, PathSeg, Point, Shape, Stroke, StrokeOpts};
use ve_style::Rgba;
use ve_style::typed::{BorderStyle, Shadow};

use crate::{Brush, Clip, CornerRadii, DisplayItem, Filter, LayerParams, Rect};

const TOLERANCE: f64 = 0.05;
const TOP: usize = 0;
const RIGHT: usize = 1;
const BOTTOM: usize = 2;
const LEFT: usize = 3;
/// A later side is painted over an earlier one, so an opaque corner has no seam.
const ORDER: [usize; 4] = [TOP, LEFT, RIGHT, BOTTOM];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Edge {
    pub width: f32,
    pub style: BorderStyle,
    pub color: Rgba,
}

impl Edge {
    fn shown(&self) -> bool {
        self.width > 0.0 && self.color.a > 0 && !matches!(self.style, BorderStyle::None | BorderStyle::Hidden)
    }

    fn solid(&self) -> bool {
        self.style == BorderStyle::Solid || (self.style == BorderStyle::Double && self.width < 3.0)
    }
}

/// `edges` and widths run top, right, bottom, left.
pub(crate) fn items(rect: Rect, radii: CornerRadii, edges: [Edge; 4]) -> Vec<DisplayItem> {
    let shown: Vec<&Edge> = edges.iter().filter(|e| e.shown()).collect();
    let Some(&&first) = shown.first() else { return vec![] };
    let widths = edges.map(|e| e.width);
    let brush = Brush::Solid(first.color);
    if edges.iter().all(|e| *e == first) {
        if first.solid() && strokes_cleanly(&radii, first.width) {
            return vec![DisplayItem::StrokeRect { rect, radii, width: first.width, brush }];
        }
        if !radii.is_square() || matches!(first.style, BorderStyle::Double) {
            let item = DisplayItem::FillPath { path: shape(rect, radii, widths, TOP, &first), brush };
            if matches!(first.style, BorderStyle::Dotted | BorderStyle::Dashed) {
                return vec![clip_to(&ring(rect, radii, [0.0; 4], widths)), item, DisplayItem::PopLayer];
            }
            return vec![item];
        }
    }
    let whole = shown.iter().all(|e| e.solid() && e.color == first.color) && edges.iter().all(|e| e.shown() || e.width <= 0.0);
    if whole && radii.is_square() && shown.len() == 1 {
        let side = edges.iter().position(Edge::shown).expect("one edge is shown");
        return vec![DisplayItem::FillRect { rect: strip(rect, widths, side), radii, brush }];
    }
    if whole {
        return vec![DisplayItem::FillPath { path: ring(rect, radii, [0.0; 4], widths), brush }];
    }
    ORDER
        .iter()
        .enumerate()
        .filter(|(_, side)| edges[**side].shown())
        .flat_map(|(turn, &side)| one_side(rect, radii, &edges, side, &ORDER[turn + 1..]))
        .collect()
}

/// A box shadow under corners that differ: the shape itself, blurred, where the box does not cover it (or, inset, inside it).
pub(crate) fn uneven_shadow(rect: Rect, radii: CornerRadii, sh: &Shadow, color: Rgba) -> Vec<DisplayItem> {
    let (shape, corners) = radii.outset(rect, if sh.inset { -sh.spread } else { sh.spread });
    let shape = Rect { x: shape.x + sh.dx, y: shape.y + sh.dy, ..shape };
    let reach = 2.0 * sh.blur + sh.spread.abs() + sh.dx.abs() + sh.dy.abs() + 2.0;
    let far = Rect { x: rect.x - reach, y: rect.y - reach, w: rect.w + 2.0 * reach, h: rect.h + 2.0 * reach };
    let around = |r: Rect, c: CornerRadii| {
        let mut path = outline(far, CornerRadii::default(), [0.0; 4]);
        path.extend(outline(r, c, [0.0; 4]).reverse_subpaths());
        path
    };
    let (clip, path) = if sh.inset {
        (Clip::Rect { rect, radii }, around(shape, corners))
    } else {
        (Clip::Path(around(rect, radii).to_svg()), outline(shape, corners, [0.0; 4]))
    };
    let blur = if sh.blur > 0.0 { vec![Filter::Blur(sh.blur / 2.0)] } else { vec![] };
    vec![
        DisplayItem::PushLayer(LayerParams { clip: Some(clip), ..LayerParams::default() }),
        DisplayItem::PushLayer(LayerParams { filters: blur, ..LayerParams::default() }),
        DisplayItem::FillPath { path, brush: Brush::Solid(color) },
        DisplayItem::PopLayer,
        DisplayItem::PopLayer,
    ]
}

/// Whether a stroke along the middle of the border has the border's outline: a corner rounder than half the width, and circular.
fn strokes_cleanly(radii: &CornerRadii, width: f32) -> bool {
    radii.is_circular() && radii.corners().iter().all(|c| c.x <= 0.0 || c.x > width / 2.0)
}

fn clip_to(path: &BezPath) -> DisplayItem {
    DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Path(path.to_svg())), ..LayerParams::default() })
}

fn one_side(rect: Rect, radii: CornerRadii, edges: &[Edge; 4], side: usize, later: &[usize]) -> Vec<DisplayItem> {
    let edge = edges[side];
    let brush = Brush::Solid(edge.color);
    let widths = edges.map(|e| e.width);
    let joins = |other: usize| {
        let next = edges[other];
        let overdrawn = later.contains(&other) && next.shown() && next.solid() && next.color.a == 255;
        next.width <= 0.0 || overdrawn || (next.color == edge.color && next.style == edge.style && edge.style != BorderStyle::Double)
    };
    let (start, end) = (joins((side + 3) % 4), joins((side + 1) % 4));
    let square = radii.is_square();
    let area = side_area(rect, radii, widths, side, (start, end));
    if square && edge.solid() {
        return vec![DisplayItem::FillPath { path: area, brush }];
    }
    let path = shape(rect, radii, widths, side, &edge);
    if square && start && end {
        return vec![DisplayItem::FillPath { path, brush }];
    }
    vec![clip_to(&ring(rect, radii, [0.0; 4], widths)), clip_to(&area), DisplayItem::FillPath { path, brush }, DisplayItem::PopLayer, DisplayItem::PopLayer]
}

/// The strip one side takes of a square-cornered border whose other sides have no width.
fn strip(r: Rect, widths: [f32; 4], side: usize) -> Rect {
    let w = widths[side];
    match side {
        TOP => Rect { h: w, ..r },
        RIGHT => Rect { x: r.x + r.w - w, w, ..r },
        BOTTOM => Rect { y: r.y + r.h - w, h: w, ..r },
        _ => Rect { w, ..r },
    }
}

/// What the side at `side` paints, before it is cut to its own area.
fn shape(rect: Rect, radii: CornerRadii, widths: [f32; 4], side: usize, edge: &Edge) -> BezPath {
    match edge.style {
        BorderStyle::Double if edge.width >= 3.0 => {
            let (outer, inner) = (widths.map(|w| stripes(w).0), widths.map(|w| stripes(w).1));
            let mut path = ring(rect, radii, [0.0; 4], outer);
            path.extend(ring(rect, radii, inner, widths));
            path
        }
        BorderStyle::Dashed | BorderStyle::Dotted => {
            if radii.is_square() {
                return dashed(&middle_line(rect, widths, side), false, edge.style, edge.width as f64, edge.width as f64);
            }
            // Chrome halves the width in whole pixels, so an odd one is stroked wider and cut to the border.
            let line = outline(rect, radii, widths.map(|w| (w / 2.0).floor()));
            dashed(&line, true, edge.style, edge.width as f64, edge.width as f64 * 2.2)
        }
        _ => ring(rect, radii, [0.0; 4], widths),
    }
}

/// Where the outer line of a double border ends and the inner one starts, in whole pixels as Chrome counts them.
fn stripes(width: f32) -> (f32, f32) {
    let full = width.floor();
    let (outer, inner) = ((full / 3.0).floor(), (full * 2.0 / 3.0).floor());
    match full as i32 % 3 {
        1 => (outer, inner + 1.0),
        2 => (outer + 1.0, inner),
        _ => (outer, inner),
    }
}

fn outline(rect: Rect, radii: CornerRadii, by: [f32; 4]) -> BezPath {
    let (r, c) = radii.inset(rect, by);
    BezPath::from_svg(&c.svg_path(r)).expect("CornerRadii::svg_path writes a well formed path")
}

/// The area between two insets of the box. The inner outline runs backwards, so a nonzero fill leaves it empty.
fn ring(rect: Rect, radii: CornerRadii, from: [f32; 4], to: [f32; 4]) -> BezPath {
    let mut path = outline(rect, radii, from);
    let (hole, _) = radii.inset(rect, to);
    if hole.w > 0.0 && hole.h > 0.0 {
        path.extend(outline(rect, radii, to).reverse_subpaths());
    }
    path
}

fn middle_line(r: Rect, widths: [f32; 4], side: usize) -> BezPath {
    let half = widths[side] / 2.0;
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    let (a, b) = match side {
        TOP => ((x0, y0 + half), (x1, y0 + half)),
        RIGHT => ((x1 - half, y0), (x1 - half, y1)),
        BOTTOM => ((x0, y1 - half), (x1, y1 - half)),
        _ => ((x0 + half, y0), (x0 + half, y1)),
    };
    let mut path = BezPath::new();
    path.move_to((a.0 as f64, a.1 as f64));
    path.line_to((b.0 as f64, b.1 as f64));
    path
}

/// The part of the border that belongs to `side`: the quad between the two corner diagonals. A corner that `joins` keeps the
/// whole corner instead of its half.
fn side_area(rect: Rect, radii: CornerRadii, widths: [f32; 4], side: usize, joins: (bool, bool)) -> BezPath {
    let (inner, inner_radii) = radii.inset(rect, widths);
    let corners = |r: Rect| [(r.x, r.y), (r.x + r.w, r.y), (r.x + r.w, r.y + r.h), (r.x, r.y + r.h)].map(|(x, y)| Point::new(x as f64, y as f64));
    let (out, inn, round) = (corners(rect), corners(inner), inner_radii.corners());
    let inward = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    // The diagonal of a rounded corner runs on until the chord of its inner curve, so the whole curve is on one side or the other.
    let reach = |i: usize| {
        let (rx, ry, d) = (round[i].x as f64, round[i].y as f64, inn[i] - out[i]);
        let along = d.x.abs() * ry + d.y.abs() * rx;
        if rx <= 0.0 || ry <= 0.0 || along <= 0.0 {
            return inn[i];
        }
        let more = rx * ry / along;
        inn[i] + kurbo::Vec2::new(inward[i].0 * d.x.abs() * more, inward[i].1 * d.y.abs() * more)
    };
    let (a, b) = (side, (side + 1) % 4);
    let (mut p, mut q) = (reach(a), reach(b));
    let horizontal = side == TOP || side == BOTTOM;
    let crossed = if horizontal { (q.x - p.x) * (out[b].x - out[a].x) < 0.0 } else { (q.y - p.y) * (out[b].y - out[a].y) < 0.0 };
    if crossed && let Some(m) = kurbo::Line::new(out[a], p).crossing_point(kurbo::Line::new(out[b], q)) {
        (p, q) = (m, m);
    }
    let beside = |outer: Point, inner: Point| if horizontal { Point::new(outer.x, inner.y) } else { Point::new(inner.x, outer.y) };
    let mut path = BezPath::new();
    path.move_to(out[a]);
    path.line_to(out[b]);
    if joins.1 {
        path.line_to(beside(out[b], q));
    }
    path.line_to(q);
    path.line_to(p);
    if joins.0 {
        path.line_to(beside(out[a], p));
    }
    path.close_path();
    path
}

/// The gap that lets a whole number of dashes fill `length` with the least change to `gap`.
fn best_gap(length: f64, dash: f64, gap: f64, closed: bool) -> f64 {
    let available = if closed { length } else { length + gap };
    let fewest = (available / (dash + gap)).floor();
    let gaps = |dashes: f64| if closed { dashes } else { dashes - 1.0 };
    let wide = (length - fewest * dash) / gaps(fewest);
    let narrow = (length - (fewest + 1.0) * dash) / gaps(fewest + 1.0);
    if narrow <= 0.0 || (wide - gap).abs() < (narrow - gap).abs() { wide } else { narrow }
}

/// `line` in the dashes or dots Chrome gives a border of `width`; dashes are `across` wide.
fn dashed(line: &BezPath, closed: bool, style: BorderStyle, width: f64, across: f64) -> BezPath {
    let length = line.perimeter(TOLERANCE);
    if style == BorderStyle::Dotted && width > 3.0 {
        let step = if length < width * 2.0 { length * 2.0 } else { best_gap(length, width, width, closed) + width };
        let first = if closed { 0.0 } else { width / 2.0 };
        let count = ((length - 2.0 * first) / step + if closed { 0.5 } else { 1.5 }).floor().max(1.0) as usize;
        return points_along(line, (0..count).map(|i| first + i as f64 * step)).into_iter().fold(BezPath::new(), |mut dots, at| {
            dots.extend(Circle::new(at, width / 2.0).path_elements(TOLERANCE));
            dots
        });
    }
    let stroke = Stroke::new(across).with_caps(kurbo::Cap::Butt);
    if style == BorderStyle::Dotted && !closed {
        let dots = narrow_dots(length.round() as i32, width.round().max(1.0) as i32);
        let ends = points_along(line, dots.iter().flat_map(|&(from, to)| [from as f64, to as f64]));
        let mut path = BezPath::new();
        for end in ends.chunks_exact(2) {
            path.move_to(end[0]);
            path.line_to(end[1]);
        }
        return kurbo::stroke(path, &stroke, &StrokeOpts::default(), TOLERANCE);
    }
    let (dash, gap) = match style {
        BorderStyle::Dashed if width >= 3.0 => (width * 2.0, width),
        BorderStyle::Dashed => (width * 3.0, width * 2.0),
        _ => (width, width),
    };
    let stroke = if length <= dash * 2.0 {
        stroke
    } else if length <= 2.0 * dash + gap {
        let fit = length / (2.0 * dash + gap);
        stroke.with_dashes(0.0, [dash * fit, gap * fit])
    } else if style == BorderStyle::Dotted {
        stroke.with_dashes(0.0, [dash, gap])
    } else {
        stroke.with_dashes(0.0, [dash, best_gap(length, dash, gap, closed)])
    };
    kurbo::stroke(line.elements().iter().copied(), &stroke, &StrokeOpts::default(), TOLERANCE)
}

/// The start and end of each square dot on a straight line of whole pixels. The pixels that are left over change the first
/// and last gap by one each, as in Chrome's `EnforceDotsAtEndpoints`.
fn narrow_dots(length: i32, width: i32) -> Vec<(i32, i32)> {
    let over = (length - width).rem_euclid(2 * width);
    let over = if over > width || (over, width) == (2, 2) { over - 2 * width } else { over };
    let count = (length - over) / width;
    if count < 3 {
        return vec![(0, length)];
    }
    let (first, gap, last) = match (over, width) {
        (1, 1) => (1, 0, 0),
        (3, 3) => (1, 0, 1),
        _ => (0, over.signum(), 0),
    };
    let dots = (count + 1) / 2;
    (0..dots)
        .map(|i| match i {
            0 => (0, width + first),
            i if i == dots - 1 => (length - width - last, length),
            i => (first + gap + 2 * width * i, first + gap + 2 * width * i + width),
        })
        .collect()
}

fn points_along(line: &BezPath, distances: impl Iterator<Item = f64>) -> Vec<Point> {
    let segments: Vec<(PathSeg, f64)> = line.segments().map(|s| (s, s.arclen(TOLERANCE))).collect();
    distances
        .filter_map(|mut at| {
            for (segment, length) in &segments {
                if at <= *length {
                    return Some(segment.eval(segment.inv_arclen(at, TOLERANCE)));
                }
                at -= length;
            }
            segments.last().map(|(s, _)| s.eval(1.0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(length: i32, width: i32) -> String {
        let mut line = vec!['.'; length as usize];
        for (from, to) in narrow_dots(length, width) {
            line[from as usize..to as usize].fill('#');
        }
        line.into_iter().collect()
    }

    /// Read off Chrome's pixels for `border-top: Npx dotted`.
    #[test]
    fn narrow_dots_end_in_whole_dots() {
        assert_eq!(line(9, 1), "#.#.#.#.#");
        assert_eq!(line(10, 1), "##.#.#.#.#");
        for (length, start, end) in [
            (97, "##.##..##..##", "##..##..##"),
            (98, "##..##..##..#", "##..##..##"),
            (100, "##.##..##..##", "..##..##.##"),
            (103, "##...##..##..", "##..##..##"),
        ] {
            let line = line(length, 2);
            assert!(line.starts_with(start) && line.ends_with(end), "2px in {length}px: {line}");
        }
        for (length, start, end) in
            [(97, "###..###...###", "###...###..###"), (98, "###..###...###", "###...###...###"), (100, "###....###...#", "###...###...###")]
        {
            let line = line(length, 3);
            assert!(line.starts_with(start) && line.ends_with(end), "3px in {length}px: {line}");
        }
    }

    #[test]
    fn a_triangle_made_of_borders_paints() {
        let edge = |width| Edge { width, style: BorderStyle::Solid, color: Rgba { r: 0, g: 0, b: 0, a: 255 } };
        let items = items(Rect { x: 0.0, y: 0.0, w: 40.0, h: 20.0 }, CornerRadii::default(), [edge(0.0), edge(20.0), edge(20.0), edge(20.0)]);
        assert!(!items.is_empty(), "a box with no content box still has borders");
    }
}
