//! Display list shapes, brushes and blend modes in the types of vello.

use crate::{Affine, BlendMode, Brush, Clip, CornerRadii};
use kurbo::{BezPath, PathEl, Point, Rect, RoundedRect, RoundedRectRadii, Shape};
use peniko::{BlendMode as PBlend, Color, Compose, Fill, Gradient, Mix};
use vello::Scene;

pub(crate) fn kaffine(a: Affine) -> kurbo::Affine {
    kurbo::Affine::new(a.0)
}

pub(crate) fn color(c: ve_style::Rgba, alpha: f32) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, (c.a as f32 * alpha).round().clamp(0.0, 255.0) as u8)
}

pub(crate) fn rect_of(r: ve_layout::Rect) -> Rect {
    Rect::new(r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64)
}

/// A rounded rectangle: kurbo's own for circular corners, a path for elliptical ones.
pub(crate) enum RRect {
    Round(RoundedRect),
    Path(BezPath),
}

impl Shape for RRect {
    type PathElementsIter<'iter> = std::vec::IntoIter<PathEl>;

    fn path_elements(&self, tolerance: f64) -> Self::PathElementsIter<'_> {
        match self {
            RRect::Round(r) => r.path_elements(tolerance).collect::<Vec<_>>().into_iter(),
            RRect::Path(p) => p.elements().to_vec().into_iter(),
        }
    }

    fn area(&self) -> f64 {
        match self {
            RRect::Round(r) => r.area(),
            RRect::Path(p) => p.area(),
        }
    }

    fn perimeter(&self, accuracy: f64) -> f64 {
        match self {
            RRect::Round(r) => r.perimeter(accuracy),
            RRect::Path(p) => p.perimeter(accuracy),
        }
    }

    fn winding(&self, pt: Point) -> i32 {
        match self {
            RRect::Round(r) => r.winding(pt),
            RRect::Path(p) => p.winding(pt),
        }
    }

    fn bounding_box(&self) -> Rect {
        match self {
            RRect::Round(r) => r.bounding_box(),
            RRect::Path(p) => p.bounding_box(),
        }
    }
}

pub(crate) fn rrect(r: Rect, c: CornerRadii) -> RRect {
    if c.is_circular() {
        let radius = |c: crate::Corner| c.x.min(c.y) as f64;
        return RRect::Round(RoundedRect::from_rect(
            r,
            RoundedRectRadii::new(radius(c.top_left), radius(c.top_right), radius(c.bottom_right), radius(c.bottom_left)),
        ));
    }
    let svg = c.svg_path(crate::Rect { x: r.x0 as f32, y: r.y0 as f32, w: r.width() as f32, h: r.height() as f32 });
    RRect::Path(BezPath::from_svg(&svg).expect("CornerRadii::svg_path writes a well formed path"))
}

pub(crate) fn blend(b: BlendMode) -> PBlend {
    let mix = match b {
        BlendMode::Normal | BlendMode::PlusLighter => Mix::Normal,
        BlendMode::Multiply => Mix::Multiply,
        BlendMode::Screen => Mix::Screen,
        BlendMode::Overlay => Mix::Overlay,
        BlendMode::Darken => Mix::Darken,
        BlendMode::Lighten => Mix::Lighten,
        BlendMode::ColorDodge => Mix::ColorDodge,
        BlendMode::ColorBurn => Mix::ColorBurn,
        BlendMode::HardLight => Mix::HardLight,
        BlendMode::SoftLight => Mix::SoftLight,
        BlendMode::Difference => Mix::Difference,
        BlendMode::Exclusion => Mix::Exclusion,
        BlendMode::Hue => Mix::Hue,
        BlendMode::Saturation => Mix::Saturation,
        BlendMode::Color => Mix::Color,
        BlendMode::Luminosity => Mix::Luminosity,
        BlendMode::SourceIn | BlendMode::SourceOut | BlendMode::Xor | BlendMode::DestinationIn => Mix::Normal,
    };
    let compose = match b {
        BlendMode::PlusLighter => Compose::PlusLighter,
        BlendMode::SourceIn => Compose::SrcIn,
        BlendMode::SourceOut => Compose::SrcOut,
        BlendMode::Xor => Compose::Xor,
        BlendMode::DestinationIn => Compose::DestIn,
        BlendMode::Normal
        | BlendMode::Multiply
        | BlendMode::Screen
        | BlendMode::Overlay
        | BlendMode::Darken
        | BlendMode::Lighten
        | BlendMode::ColorDodge
        | BlendMode::ColorBurn
        | BlendMode::HardLight
        | BlendMode::SoftLight
        | BlendMode::Difference
        | BlendMode::Exclusion
        | BlendMode::Hue
        | BlendMode::Saturation
        | BlendMode::Color
        | BlendMode::Luminosity => Compose::SrcOver,
    };
    PBlend::new(mix, compose)
}

pub(crate) fn gradient_brush(b: &Brush, alpha: f32) -> (peniko::Brush, Option<kurbo::Affine>) {
    let stops = |s: &[crate::GradientStop]| -> Vec<(f32, Color)> {
        let mut out: Vec<(f32, Color)> = s.iter().map(|g| (g.offset, color(g.color, alpha))).collect();
        if let Some(&(off, col)) = out.first()
            && off > 0.0
        {
            out.insert(0, (0.0, col));
        }
        if let Some(&(off, col)) = out.last()
            && off < 1.0
        {
            out.push((1.0, col));
        }
        out
    };
    match b {
        Brush::Solid(c) => (peniko::Brush::Solid(color(*c, alpha)), None),
        Brush::Linear { start, end, stops: s, repeat } => {
            let g = Gradient::new_linear((start.0 as f64, start.1 as f64), (end.0 as f64, end.1 as f64))
                .with_interpolation_alpha_space(peniko::InterpolationAlphaSpace::Premultiplied)
                .with_extend(if *repeat { peniko::Extend::Repeat } else { peniko::Extend::Pad })
                .with_stops(stops(s).as_slice());
            (peniko::Brush::Gradient(g), None)
        }
        Brush::Radial { center, radius, ratio, stops: s, repeat } => {
            let (cx, cy) = (center.0 as f64, center.1 as f64);
            let g = Gradient::new_radial((cx, cy), *radius)
                .with_interpolation_alpha_space(peniko::InterpolationAlphaSpace::Premultiplied)
                .with_extend(if *repeat { peniko::Extend::Repeat } else { peniko::Extend::Pad })
                .with_stops(stops(s).as_slice());
            let tf = kurbo::Affine::translate((cx, cy)) * kurbo::Affine::scale_non_uniform(1.0, *ratio as f64) * kurbo::Affine::translate((-cx, -cy));
            (peniko::Brush::Gradient(g), Some(tf))
        }
        Brush::Conic { center, from, stops: s } => {
            let (cx, cy) = (center.0 as f64, center.1 as f64);
            let g = Gradient::new_sweep((cx, cy), 0.0, std::f32::consts::TAU)
                .with_interpolation_alpha_space(peniko::InterpolationAlphaSpace::Premultiplied)
                .with_stops(stops(s).as_slice());
            let angle = (*from - std::f32::consts::FRAC_PI_2) as f64;
            let tf = kurbo::Affine::translate((cx, cy)) * kurbo::Affine::rotate(angle) * kurbo::Affine::translate((-cx, -cy));
            (peniko::Brush::Gradient(g), Some(tf))
        }
    }
}

pub(crate) fn union(a: Option<Rect>, b: Rect) -> Option<Rect> {
    Some(a.map_or(b, |a| a.union(b)))
}

pub(crate) fn push_clip_with<S: Shape>(scene: &mut Scene, fill: Fill, tf: kurbo::Affine, shape: &S, params: Option<(PBlend, f32)>) {
    match params {
        Some((b, a)) => scene.push_layer(fill, b, a, tf, shape),
        None => scene.push_clip_layer(fill, tf, shape),
    }
}

pub(crate) fn push_clip(scene: &mut Scene, tf: kurbo::Affine, clip: &Clip, canvas: Rect, params: Option<(PBlend, f32)>) {
    match clip {
        Clip::Rect { rect, radii } if radii.is_square() => push_clip_with(scene, Fill::NonZero, tf, &rect_of(*rect), params),
        Clip::Rect { rect, radii } => push_clip_with(scene, Fill::NonZero, tf, &rrect(rect_of(*rect), *radii), params),
        Clip::Path(d) => match BezPath::from_svg(d) {
            Ok(p) => push_clip_with(scene, Fill::NonZero, tf, &p, params),
            Err(_) => push_clip_with(scene, Fill::NonZero, kurbo::Affine::IDENTITY, &canvas, params),
        },
    }
}
