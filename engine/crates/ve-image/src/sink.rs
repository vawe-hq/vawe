//! The one walk of an svg tree, drawn into a `vello_svg::RenderSink`. Raster `<image>` goes to a callback, so each compositor
//! draws it with its own pixels.
//!
//! Transforms add up from `Group::transform`: `abs_transform` is unset inside color glyphs, and the outlines of a text carry
//! it a second time.

use usvg::Node;
use vello_svg::kurbo::{Affine, BezPath, Point, Rect, Shape, StrokeOpts, stroke};
use vello_svg::peniko::{BlendMode, Brush, Fill, InterpolationAlphaSpace, Mix};
use vello_svg::{RenderSink, util};

const MAX_TILES: i64 = 4096;
/// How close a flattened stroke outline stays to the curve, in svg units.
const STROKE_TOLERANCE: f64 = 0.01;

pub type ImageFn<'a, S> = &'a mut dyn FnMut(&mut S, &usvg::Image, Affine);

/// Draws `tree` at `base`. `on_image` draws a raster `<image>` at the given transform, in the image's own size.
pub fn append_tree<S: RenderSink>(sink: &mut S, tree: &usvg::Tree, base: Affine, on_image: ImageFn<'_, S>) {
    draw_group(sink, tree.root(), base, on_image);
}

/// `parent` is the transform around `g`, without the group's own.
fn draw_group<S: RenderSink>(sink: &mut S, g: &usvg::Group, parent: Affine, on_image: ImageFn<'_, S>) {
    let at = parent * util::to_affine(&g.transform());
    let layers = open_layers(sink, g, at);
    for node in g.children() {
        match node {
            Node::Group(inner) => draw_group(sink, inner, at, on_image),
            Node::Path(path) if path.is_visible() => draw_path(sink, path, at, on_image),
            Node::Image(img) if img.is_visible() => match img.kind() {
                usvg::ImageKind::SVG(svg) => draw_group(sink, svg.root(), at, on_image),
                _ => on_image(sink, img, at),
            },
            Node::Text(text) => draw_group(sink, text.flattened(), at, on_image),
            _ => {}
        }
    }
    for _ in 0..layers {
        sink.pop_layer();
    }
}

/// Opens a layer for each clip path of `g`, then one for its opacity and blend mode. Returns how many it opened.
fn open_layers<S: RenderSink>(sink: &mut S, g: &usvg::Group, at: Affine) -> usize {
    let mut opened = 0;
    let mut clip = g.clip_path();
    while let Some(c) = clip {
        sink.push_layer(Mix::Normal, 1.0, at * util::to_affine(&c.transform()), &clip_shape(c.root()));
        opened += 1;
        clip = c.clip_path();
    }
    let alpha = g.opacity().get();
    let mix = mix(g.blend_mode());
    if alpha < 1.0 || mix != Mix::Normal || g.isolate() {
        let b = g.layer_bounding_box();
        // One unit of room, so the edge of the layer does not thin the antialiased edge of what it holds.
        let room = Rect::new(b.left() as f64, b.top() as f64, b.right() as f64, b.bottom() as f64).inflate(1.0, 1.0);
        sink.push_layer(BlendMode::from(mix), alpha, at, &room);
        opened += 1;
    }
    opened
}

/// The area of every shape in a clip path. All shapes turn the same way, so two that overlap add up under the nonzero rule.
fn clip_shape(g: &usvg::Group) -> BezPath {
    let mut out = BezPath::new();
    add_clip_shapes(g, Affine::IDENTITY, &mut out);
    out
}

fn add_clip_shapes(g: &usvg::Group, parent: Affine, out: &mut BezPath) {
    let at = parent * util::to_affine(&g.transform());
    for node in g.children() {
        match node {
            Node::Group(inner) => add_clip_shapes(inner, at, out),
            Node::Text(text) => add_clip_shapes(text.flattened(), at, out),
            Node::Path(path) if path.is_visible() => {
                let shape = at * util::to_bez_path(path);
                out.extend(if shape.area() < 0.0 { shape.reverse_subpaths() } else { shape });
            }
            _ => {}
        }
    }
}

fn mix(mode: usvg::BlendMode) -> Mix {
    use usvg::BlendMode as B;
    match mode {
        B::Normal => Mix::Normal,
        B::Multiply => Mix::Multiply,
        B::Screen => Mix::Screen,
        B::Overlay => Mix::Overlay,
        B::Darken => Mix::Darken,
        B::Lighten => Mix::Lighten,
        B::ColorDodge => Mix::ColorDodge,
        B::ColorBurn => Mix::ColorBurn,
        B::HardLight => Mix::HardLight,
        B::SoftLight => Mix::SoftLight,
        B::Difference => Mix::Difference,
        B::Exclusion => Mix::Exclusion,
        B::Hue => Mix::Hue,
        B::Saturation => Mix::Saturation,
        B::Color => Mix::Color,
        B::Luminosity => Mix::Luminosity,
    }
}

fn draw_path<S: RenderSink>(sink: &mut S, path: &usvg::Path, at: Affine, on_image: ImageFn<'_, S>) {
    let shape = util::to_bez_path(path);
    match path.paint_order() {
        usvg::PaintOrder::FillAndStroke => {
            draw_fill(sink, path, &shape, at, on_image);
            draw_stroke(sink, path, &shape, at, on_image);
        }
        usvg::PaintOrder::StrokeAndFill => {
            draw_stroke(sink, path, &shape, at, on_image);
            draw_fill(sink, path, &shape, at, on_image);
        }
    }
}

fn draw_fill<S: RenderSink>(sink: &mut S, path: &usvg::Path, shape: &BezPath, at: Affine, on_image: ImageFn<'_, S>) {
    let Some(fill) = path.fill() else { return };
    if let usvg::Paint::Pattern(pattern) = fill.paint() {
        draw_pattern(sink, shape, pattern, fill.opacity(), at, on_image);
    } else if let Some((brush, brush_at)) = util::to_brush(fill.paint(), fill.opacity()) {
        let rule = match fill.rule() {
            usvg::FillRule::NonZero => Fill::NonZero,
            usvg::FillRule::EvenOdd => Fill::EvenOdd,
        };
        sink.fill(rule, at, &as_chrome(brush), brush_at, shape);
    }
}

fn draw_stroke<S: RenderSink>(sink: &mut S, path: &usvg::Path, shape: &BezPath, at: Affine, on_image: ImageFn<'_, S>) {
    let Some(line) = path.stroke() else { return };
    let style = util::to_stroke(line);
    if let usvg::Paint::Pattern(pattern) = line.paint() {
        let outline = stroke(shape.iter(), &style, &StrokeOpts::default(), STROKE_TOLERANCE);
        draw_pattern(sink, &outline, pattern, line.opacity(), at, on_image);
    } else if let Some((brush, brush_at)) = util::to_brush(line.paint(), line.opacity()) {
        sink.stroke(&style, at, &as_chrome(brush), brush_at, shape);
    }
}

/// Chrome blends svg gradient stops before premultiplying, unlike css gradients and the peniko default.
fn as_chrome(mut brush: Brush) -> Brush {
    if let Brush::Gradient(g) = &mut brush {
        g.interpolation_alpha_space = InterpolationAlphaSpace::Unpremultiplied;
    }
    brush
}

fn draw_pattern<S: RenderSink>(sink: &mut S, shape: &BezPath, pattern: &usvg::Pattern, opacity: usvg::Opacity, at: Affine, on_image: ImageFn<'_, S>) {
    let tile = pattern.rect();
    let (tx, ty, tw, th) = (tile.x() as f64, tile.y() as f64, tile.width() as f64, tile.height() as f64);
    let pt = util::to_affine(&pattern.transform());
    let bounds = shape.bounding_box();
    let inv = pt.inverse();
    let corners = [(bounds.x0, bounds.y0), (bounds.x1, bounds.y0), (bounds.x0, bounds.y1), (bounds.x1, bounds.y1)].map(|(x, y)| inv * Point::new(x, y));
    let (min_x, max_x) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
    let (min_y, max_y) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let (i0, i1) = (((min_x - tx) / tw).floor() as i64, ((max_x - tx) / tw).ceil() as i64);
    let (j0, j1) = (((min_y - ty) / th).floor() as i64, ((max_y - ty) / th).ceil() as i64);
    if (i1 - i0).saturating_mul(j1 - j0) > MAX_TILES || i1 <= i0 || j1 <= j0 {
        return;
    }
    sink.push_layer(Mix::Normal, opacity.get(), at, shape);
    for j in j0..j1 {
        for i in i0..i1 {
            let origin = at * pt * Affine::translate((tx + i as f64 * tw, ty + j as f64 * th));
            sink.push_layer(Mix::Normal, 1.0, origin, &Rect::new(0.0, 0.0, tw, th));
            draw_group(sink, pattern.root(), origin, on_image);
            sink.pop_layer();
        }
    }
    sink.pop_layer();
}
