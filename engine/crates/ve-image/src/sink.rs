//! An svg tree drawn into a `vello_svg::RenderSink` with the two things vello_svg leaves out: raster `<image>`
//! (handed to a callback, so each compositor draws it with its own pixels) and pattern fills (drawn as clipped tiles).

use usvg::Node;
use vello_svg::kurbo::{Affine, Rect, Shape, Stroke};
use vello_svg::peniko::{BlendMode, Brush, Fill, InterpolationAlphaSpace, Mix};
use vello_svg::{RenderSink, util};

const MAX_TILES: i64 = 4096;

pub type ImageFn<'a, S> = &'a mut dyn FnMut(&mut S, &usvg::Image, Affine);

struct Based<'a, 'b, S> {
    sink: &'a mut S,
    base: Affine,
    on_image: ImageFn<'b, S>,
}

impl<S: RenderSink> RenderSink for Based<'_, '_, S> {
    fn push_layer(&mut self, blend: impl Into<BlendMode>, alpha: f32, transform: Affine, shape: &impl Shape) {
        self.sink.push_layer(blend, alpha, self.base * transform, shape);
    }

    fn pop_layer(&mut self) {
        self.sink.pop_layer();
    }

    fn fill(&mut self, fill: Fill, transform: Affine, brush: &Brush, brush_transform: Affine, shape: &impl Shape) {
        self.sink.fill(fill, self.base * transform, &as_chrome(brush), brush_transform, shape);
    }

    fn stroke(&mut self, stroke: &Stroke, transform: Affine, brush: &Brush, brush_transform: Affine, shape: &impl Shape) {
        self.sink.stroke(stroke, self.base * transform, &as_chrome(brush), brush_transform, shape);
    }

    fn draw_image(&mut self, image: &usvg::Image, transform: Affine) {
        (self.on_image)(self.sink, image, self.base * transform);
    }

    fn begin_group(&mut self, group: &usvg::Group) {
        self.sink.begin_group(group);
    }

    fn end_group(&mut self) {
        self.sink.end_group();
    }
}

/// Chrome blends svg gradient stops before premultiplying, unlike css gradients and the peniko default.
fn as_chrome(brush: &Brush) -> Brush {
    let mut brush = brush.clone();
    if let Brush::Gradient(g) = &mut brush {
        g.interpolation_alpha_space = InterpolationAlphaSpace::Unpremultiplied;
    }
    brush
}

/// Draws `tree` at `base`. `on_image` draws a raster `<image>` at the given transform, in the image's own size.
pub fn append_tree<S: RenderSink>(sink: &mut S, tree: &usvg::Tree, base: Affine, on_image: ImageFn<'_, S>) {
    let mut based = Based { sink, base, on_image };
    vello_svg::append_tree_with(&mut based, tree, &mut |sink, node| {
        match node {
            Node::Path(path) => {
                if let Some(fill) = path.fill()
                    && let usvg::Paint::Pattern(pattern) = fill.paint()
                {
                    draw_pattern(sink, path, pattern, fill);
                }
            }
            _ => util::default_error_handler(sink, node),
        }
    });
}

fn draw_pattern<S: RenderSink>(sink: &mut S, path: &usvg::Path, pattern: &usvg::Pattern, fill: &usvg::Fill) {
    let abs = util::to_affine(&path.abs_transform());
    let shape = util::to_bez_path(path);
    let tile = pattern.rect();
    let (tx, ty, tw, th) = (tile.x() as f64, tile.y() as f64, tile.width() as f64, tile.height() as f64);
    let pt = util::to_affine(&pattern.transform());
    let bounds = shape.bounding_box();
    let inv = pt.inverse();
    let corners = [(bounds.x0, bounds.y0), (bounds.x1, bounds.y0), (bounds.x0, bounds.y1), (bounds.x1, bounds.y1)].map(|(x, y)| inv * vello_svg::kurbo::Point::new(x, y));
    let (min_x, max_x) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.x), hi.max(p.x)));
    let (min_y, max_y) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
    let (i0, i1) = (((min_x - tx) / tw).floor() as i64, ((max_x - tx) / tw).ceil() as i64);
    let (j0, j1) = (((min_y - ty) / th).floor() as i64, ((max_y - ty) / th).ceil() as i64);
    if (i1 - i0).saturating_mul(j1 - j0) > MAX_TILES || i1 <= i0 || j1 <= j0 {
        return;
    }
    sink.push_layer(Mix::Normal, fill.opacity().get(), abs, &shape);
    for j in j0..j1 {
        for i in i0..i1 {
            let origin = pt * Affine::translate((tx + i as f64 * tw, ty + j as f64 * th));
            sink.push_layer(Mix::Normal, 1.0, abs * origin, &Rect::new(0.0, 0.0, tw, th));
            group(sink, pattern.root(), abs * origin);
            sink.pop_layer();
        }
    }
    sink.pop_layer();
}

fn group<S: RenderSink>(sink: &mut S, g: &usvg::Group, tf: Affine) {
    for node in g.children() {
        let at = tf * util::to_affine(&node.abs_transform());
        match node {
            Node::Group(inner) => {
                let alpha = inner.opacity().get();
                if alpha < 1.0 {
                    let b = inner.layer_bounding_box();
                    sink.push_layer(Mix::Normal, alpha, at, &Rect::new(b.x() as f64, b.y() as f64, (b.x() + b.width()) as f64, (b.y() + b.height()) as f64));
                    group(sink, inner, tf);
                    sink.pop_layer();
                } else {
                    group(sink, inner, tf);
                }
            }
            Node::Path(p) if p.is_visible() => {
                let shape = util::to_bez_path(p);
                if let Some(f) = p.fill()
                    && let Some((brush, bt)) = util::to_brush(f.paint(), f.opacity())
                {
                    let rule = if matches!(f.rule(), usvg::FillRule::EvenOdd) { Fill::EvenOdd } else { Fill::NonZero };
                    sink.fill(rule, at, &brush, bt, &shape);
                }
                if let Some(s) = p.stroke()
                    && let Some((brush, bt)) = util::to_brush(s.paint(), s.opacity())
                {
                    sink.stroke(&util::to_stroke(s), at, &brush, bt, &shape);
                }
            }
            Node::Image(img) if img.is_visible() => match img.kind() {
                usvg::ImageKind::SVG(svg) => group(sink, svg.root(), tf),
                _ => sink.draw_image(img, at),
            },
            Node::Text(t) => group(sink, t.flattened(), tf),
            _ => {}
        }
    }
}
