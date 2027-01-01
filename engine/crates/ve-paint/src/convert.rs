//! Typed style values to display-list values. A value that cannot be drawn is recorded with `ve_dom::diag` and the caller draws
//! nothing for it.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::transform3d::Mat4;
use crate::{BlendMode, Brush, Clip, Corner, CornerRadii, Filter, GradientStop};
use lightningcss::properties::border_radius::BorderRadius;
use lightningcss::properties::masking::{ClipPath, GeometryBox};
use lightningcss::traits::ToCss;
use lightningcss::values::gradient::{
    Circle, ConicGradient, Ellipse, EndingShape, Gradient, GradientItem, LineDirection, LinearGradient, RadialGradient, ShapeExtent,
};
use lightningcss::values::percentage::DimensionPercentage;
use lightningcss::values::position::{HorizontalPositionKeyword, VerticalPositionKeyword};
use lightningcss::values::shape::{BasicShape, FillRule, ShapeRadius};
use lightningcss::values::size::Size2D;
use ve_layout::Rect;
use ve_style::typed::{self, BlendMode as StyleBlend, ClipPath as StyleClip, ComputedStyle, CornerRadius, FilterOp, TransformOp};
use ve_style::{LengthCtx, Rgba};

type Res<T> = Result<T, String>;

pub(crate) fn record(property: &str, value: &str, reason: &str) {
    ve_dom::diag::unsupported(property, value, reason);
}

pub(crate) fn css_text(v: &impl ToCss) -> String {
    v.to_css_string(Default::default()).unwrap_or_else(|_| "<unprintable>".to_string())
}

/// `translate`, `rotate`, `scale` and `transform` as one matrix about the box origin, in the order CSS applies them.
pub(crate) fn matrix(s: &ComputedStyle, rect: Rect) -> Mat4 {
    let mut m = Mat4::IDENTITY;
    if let Some((x, y, z)) = s.translate() {
        m = m.mul(&Mat4::translate(x.resolve(rect.w) as f64, y.resolve(rect.h) as f64, z as f64));
    }
    if let Some(r) = s.rotate() {
        m = m.mul(&Mat4::rotate3d(r.x as f64, r.y as f64, r.z as f64, r.angle as f64));
    }
    if let Some((sx, sy, sz)) = s.scale() {
        m = m.mul(&Mat4::scale(sx as f64, sy as f64, sz as f64));
    }
    m.mul(&functions_matrix(s.transform(), rect))
}

/// The functions of `transform` as one matrix; a percentage is of the border box `rect`.
pub(crate) fn functions_matrix(ops: &[TransformOp], rect: Rect) -> Mat4 {
    let mut m = Mat4::IDENTITY;
    for op in ops {
        let t = match *op {
            TransformOp::Translate { x, y } => Mat4::translate(x.resolve(rect.w) as f64, y.resolve(rect.h) as f64, 0.0),
            TransformOp::Translate3d { x, y, z } => Mat4::translate(x.resolve(rect.w) as f64, y.resolve(rect.h) as f64, z as f64),
            TransformOp::Scale { x, y } => Mat4::scale(x as f64, y as f64, 1.0),
            TransformOp::Scale3d { x, y, z } => Mat4::scale(x as f64, y as f64, z as f64),
            TransformOp::Rotate(a) => Mat4::rotate3d(0.0, 0.0, 1.0, a as f64),
            TransformOp::Rotate3d { x, y, z, angle } => Mat4::rotate3d(x as f64, y as f64, z as f64, angle as f64),
            TransformOp::Skew { x, y } => Mat4::affine([1.0, (y as f64).tan(), (x as f64).tan(), 1.0, 0.0, 0.0]),
            TransformOp::Matrix { a, b, c, d, e, f } => Mat4::affine([a, b, c, d, e, f].map(f64::from)),
            TransformOp::Perspective(d) => Mat4::perspective(d as f64),
            TransformOp::Matrix3d(m) => Mat4(m.map(f64::from)),
        };
        m = m.mul(&t);
    }
    m
}

/// The functions of `filter`; `svg` resolves a `url(#id)` to its filter, or says why it cannot.
pub(crate) fn filters(s: &ComputedStyle, svg: &dyn Fn(&str) -> Result<Filter, String>) -> Vec<Filter> {
    filter_list(s, s.filter(), svg)
}

pub(crate) fn filter_list(s: &ComputedStyle, list: &[FilterOp], svg: &dyn Fn(&str) -> Result<Filter, String>) -> Vec<Filter> {
    let mut out = Vec::new();
    for f in list {
        match *f {
            FilterOp::Blur(r) => out.push(Filter::Blur(r.max(0.0))),
            FilterOp::Color { function, amount } => out.push(Filter::Matrix(function.matrix(amount))),
            FilterOp::DropShadow { dx, dy, blur, color } => out.push(Filter::DropShadow { dx, dy, sigma: blur, color: s.resolve_color(color) }),
            FilterOp::Url(ref id) => match svg(id) {
                Ok(f) => out.push(f),
                Err(reason) => record("filter", &format!("url(#{id})"), &reason),
            },
        }
    }
    out
}

pub(crate) fn blend(b: StyleBlend) -> BlendMode {
    match b {
        StyleBlend::Normal => BlendMode::Normal,
        StyleBlend::Multiply => BlendMode::Multiply,
        StyleBlend::Screen => BlendMode::Screen,
        StyleBlend::Overlay => BlendMode::Overlay,
        StyleBlend::Darken => BlendMode::Darken,
        StyleBlend::Lighten => BlendMode::Lighten,
        StyleBlend::ColorDodge => BlendMode::ColorDodge,
        StyleBlend::ColorBurn => BlendMode::ColorBurn,
        StyleBlend::HardLight => BlendMode::HardLight,
        StyleBlend::SoftLight => BlendMode::SoftLight,
        StyleBlend::Difference => BlendMode::Difference,
        StyleBlend::Exclusion => BlendMode::Exclusion,
        StyleBlend::Hue => BlendMode::Hue,
        StyleBlend::Saturation => BlendMode::Saturation,
        StyleBlend::Color => BlendMode::Color,
        StyleBlend::Luminosity => BlendMode::Luminosity,
    }
}

fn corner(r: CornerRadius, w: f32, h: f32) -> Corner {
    Corner { x: r.x.resolve(w).max(0.0), y: r.y.resolve(h).max(0.0) }
}

/// The four corner radii of a box, scaled down together when two radii on one side exceed it.
pub(crate) fn radii(s: &ComputedStyle, w: f32, h: f32) -> CornerRadii {
    clamp_radii(
        CornerRadii {
            top_left: corner(s.border_top_left_radius(), w, h),
            top_right: corner(s.border_top_right_radius(), w, h),
            bottom_right: corner(s.border_bottom_right_radius(), w, h),
            bottom_left: corner(s.border_bottom_left_radius(), w, h),
        },
        w,
        h,
    )
}

fn clamp_radii(r: CornerRadii, w: f32, h: f32) -> CornerRadii {
    let ratio = |side: f32, a: f32, b: f32| if a + b > side && a + b > 0.0 { side / (a + b) } else { 1.0 };
    let f = ratio(w, r.top_left.x, r.top_right.x).min(ratio(w, r.bottom_left.x, r.bottom_right.x)).min(ratio(h, r.top_left.y, r.bottom_left.y)).min(ratio(
        h,
        r.top_right.y,
        r.bottom_right.y,
    ));
    let k = |c: Corner| Corner { x: c.x * f, y: c.y * f };
    CornerRadii { top_left: k(r.top_left), top_right: k(r.top_right), bottom_right: k(r.bottom_right), bottom_left: k(r.bottom_left) }
}

fn css_radius(v: &Size2D<lightningcss::values::length::LengthPercentage>, ctx: LengthCtx) -> Res<CornerRadius> {
    Ok(CornerRadius { x: typed::resolve_lp(&v.0, ctx)?, y: typed::resolve_lp(&v.1, ctx)? })
}

fn inset_radii(b: &BorderRadius, w: f32, h: f32, ctx: LengthCtx) -> Res<CornerRadii> {
    let r = CornerRadii {
        top_left: corner(css_radius(&b.top_left, ctx)?, w, h),
        top_right: corner(css_radius(&b.top_right, ctx)?, w, h),
        bottom_right: corner(css_radius(&b.bottom_right, ctx)?, w, h),
        bottom_left: corner(css_radius(&b.bottom_left, ctx)?, w, h),
    };
    Ok(clamp_radii(r, w, h))
}

fn stop_offsets(
    items: &[GradientItem<lightningcss::values::length::LengthPercentage>],
    line_len: f32,
    current: Rgba,
    ctx: LengthCtx,
) -> Res<Vec<GradientStop>> {
    let mut raw: Vec<(Rgba, Option<f32>)> = Vec::new();
    for item in items {
        let GradientItem::ColorStop(stop) = item else { return Err("a gradient colour hint is not supported".into()) };
        let color = typed::resolve_css_color(&stop.color, current)?;
        let at = match &stop.position {
            Some(p) => Some(if line_len > 0.0 { typed::resolve_lp(p, ctx)?.resolve(line_len) / line_len } else { 0.0 }),
            None => None,
        };
        raw.push((color, at));
    }
    let Some(last) = raw.len().checked_sub(1) else { return Err("a gradient needs colour stops".into()) };
    raw[0].1.get_or_insert(0.0);
    raw[last].1.get_or_insert(1.0);
    let mut prev = 0usize;
    for i in 1..=last {
        if let Some(b) = raw[i].1 {
            let a = raw[prev].1.unwrap_or(0.0);
            for (k, stop) in raw.iter_mut().enumerate().take(i).skip(prev + 1) {
                stop.1 = Some(a + (b - a) * (k - prev) as f32 / (i - prev) as f32);
            }
            prev = i;
        }
    }
    let mut max = 0.0f32;
    Ok(raw
        .into_iter()
        .map(|(color, p)| {
            max = max.max(p.unwrap_or(0.0));
            GradientStop { offset: max, color }
        })
        .collect())
}

/// Most stops a repeating gradient may expand to; a finer period is refused.
const MAX_REPEAT_STOPS: usize = 4096;

fn color_at(stops: &[GradientStop], t: f32) -> Rgba {
    let Some(first) = stops.first() else { return Rgba::TRANSPARENT };
    if t <= first.offset {
        return first.color;
    }
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b.offset {
            let k = if b.offset > a.offset { (t - a.offset) / (b.offset - a.offset) } else { 1.0 };
            let (pa, pb) = (a.color.a as f32 / 255.0, b.color.a as f32 / 255.0);
            let alpha = pa + (pb - pa) * k;
            let ch = |x: u8, y: u8| {
                let (px, py) = (x as f32 * pa, y as f32 * pb);
                let v = px + (py - px) * k;
                if alpha > 0.0 { (v / alpha).round().clamp(0.0, 255.0) as u8 } else { 0 }
            };
            return Rgba::new(ch(a.color.r, b.color.r), ch(a.color.g, b.color.g), ch(a.color.b, b.color.b), (alpha * 255.0).round() as u8);
        }
    }
    stops.last().map_or(Rgba::TRANSPARENT, |s| s.color)
}

/// The stops of a repeating gradient laid over `[from, to]` of its line, as offsets of that span (0 to 1).
fn repeated(stops: &[GradientStop], from: f32, to: f32) -> Res<Vec<GradientStop>> {
    let (first, last) = match (stops.first(), stops.last()) {
        (Some(f), Some(l)) => (f.offset, l.offset),
        _ => return Err("a gradient needs colour stops".into()),
    };
    let period = last - first;
    if period <= 1e-6 {
        let c = stops.last().map_or(Rgba::TRANSPARENT, |s| s.color);
        return Ok(vec![GradientStop { offset: 0.0, color: c }, GradientStop { offset: 1.0, color: c }]);
    }
    let (k0, k1) = (((from - first) / period).floor() as i64, ((to - first) / period).ceil() as i64);
    if ((k1 - k0 + 1) as usize).saturating_mul(stops.len()) > MAX_REPEAT_STOPS {
        return Err("a repeating gradient with this fine a period is not supported".into());
    }
    let mut all = Vec::new();
    for k in k0..=k1 {
        for s in stops {
            all.push(GradientStop { offset: s.offset + k as f32 * period, color: s.color });
        }
    }
    let span = (to - from).max(1e-6);
    let mut out = vec![GradientStop { offset: 0.0, color: color_at(&all, from) }];
    out.extend(all.iter().filter(|s| s.offset > from && s.offset < to).map(|s| GradientStop { offset: (s.offset - from) / span, color: s.color }));
    out.push(GradientStop { offset: 1.0, color: color_at(&all, to) });
    Ok(out)
}

fn linear(g: &LinearGradient, repeating: bool, rect: Rect, current: Rgba, ctx: LengthCtx) -> Res<Brush> {
    let (w, h) = (rect.w, rect.h);
    let (dx, dy) = match &g.direction {
        LineDirection::Angle(a) => {
            let a = a.to_radians();
            (a.sin(), -a.cos())
        }
        LineDirection::Horizontal(HorizontalPositionKeyword::Left) => (-1.0, 0.0),
        LineDirection::Horizontal(HorizontalPositionKeyword::Right) => (1.0, 0.0),
        LineDirection::Vertical(VerticalPositionKeyword::Top) => (0.0, -1.0),
        LineDirection::Vertical(VerticalPositionKeyword::Bottom) => (0.0, 1.0),
        LineDirection::Corner { horizontal, vertical } => {
            let sx = if *horizontal == HorizontalPositionKeyword::Right { 1.0 } else { -1.0 };
            let sy = if *vertical == VerticalPositionKeyword::Bottom { 1.0 } else { -1.0 };
            (sx * h, sy * w)
        }
    };
    let n = (dx * dx + dy * dy).sqrt().max(1e-6);
    let dir = (dx / n, dy / n);
    let len = (w * dir.0).abs() + (h * dir.1).abs();
    let mut stops = stop_offsets(&g.items, len, current, ctx)?;
    let (cx, cy) = (rect.x + w / 2.0, rect.y + h / 2.0);
    let mut start = (cx - dir.0 * len / 2.0, cy - dir.1 * len / 2.0);
    let mut end = (cx + dir.0 * len / 2.0, cy + dir.1 * len / 2.0);
    let mut repeat = false;
    if repeating {
        let (first, last) = (stops.first().map_or(0.0, |s| s.offset), stops.last().map_or(1.0, |s| s.offset));
        let period = last - first;
        if period > 1e-6 {
            start = (start.0 + dir.0 * len * first, start.1 + dir.1 * len * first);
            end = (cx - dir.0 * len / 2.0 + dir.0 * len * last, cy - dir.1 * len / 2.0 + dir.1 * len * last);
            for s in &mut stops {
                s.offset = (s.offset - first) / period;
            }
            repeat = true;
        } else {
            stops = repeated(&stops, 0.0, 1.0)?;
        }
    }
    Ok(Brush::Linear { start, end, stops, repeat })
}

fn radial(g: &RadialGradient, repeating: bool, rect: Rect, current: Rgba, ctx: LengthCtx) -> Res<Brush> {
    let (w, h) = (rect.w, rect.h);
    let at = typed::resolve_position(&g.position, ctx)?;
    let (ox, oy) = (at.x.resolve(w), at.y.resolve(h));
    let (dl, dr, dt, db) = (ox, w - ox, oy, h - oy);
    let extent = |e: ShapeExtent, circle: bool| match (e, circle) {
        (ShapeExtent::ClosestSide, false) => (dl.min(dr), dt.min(db)),
        (ShapeExtent::ClosestSide, true) => {
            let r = dl.min(dr).min(dt).min(db);
            (r, r)
        }
        (ShapeExtent::FarthestSide, false) => (dl.max(dr), dt.max(db)),
        (ShapeExtent::FarthestSide, true) => {
            let r = dl.max(dr).max(dt).max(db);
            (r, r)
        }
        (ShapeExtent::ClosestCorner, true) => {
            let r = dl.min(dr).hypot(dt.min(db));
            (r, r)
        }
        (ShapeExtent::ClosestCorner, false) => (dl.min(dr) * 2f32.sqrt(), dt.min(db) * 2f32.sqrt()),
        (ShapeExtent::FarthestCorner, true) => {
            let r = dl.max(dr).hypot(dt.max(db));
            (r, r)
        }
        (ShapeExtent::FarthestCorner, false) => (dl.max(dr) * 2f32.sqrt(), dt.max(db) * 2f32.sqrt()),
    };
    let (rx, ry) = match &g.shape {
        EndingShape::Circle(Circle::Radius(l)) => {
            let r = typed::resolve_length(l, ctx)?;
            (r, r)
        }
        EndingShape::Circle(Circle::Extent(e)) => extent(*e, true),
        EndingShape::Ellipse(Ellipse::Size { x, y }) => (typed::resolve_lp(x, ctx)?.resolve(w), typed::resolve_lp(y, ctx)?.resolve(h)),
        EndingShape::Ellipse(Ellipse::Extent(e)) => extent(*e, false),
    };
    let (rx, ry) = (rx.max(0.01), ry.max(0.01));
    let mut stops = stop_offsets(&g.items, rx, current, ctx)?;
    let mut radius = rx;
    let mut repeat = false;
    if repeating {
        let (first, last) = (stops.first().map_or(0.0, |s| s.offset), stops.last().map_or(1.0, |s| s.offset));
        let period = last - first;
        if first.abs() < 1e-6 && period > 1e-6 {
            radius = rx * last;
            for s in &mut stops {
                s.offset /= last;
            }
            repeat = true;
        } else {
            let reach = |x: f32, y: f32| ((x / rx).powi(2) + (y / ry).powi(2)).sqrt();
            let far = reach(dl.max(dr), dt.max(db));
            stops = repeated(&stops, 0.0, far.max(1e-3))?;
            radius = rx * far.max(1e-3);
        }
    }
    Ok(Brush::Radial { center: (rect.x + ox, rect.y + oy), radius, ratio: ry / rx, stops, repeat })
}

fn conic(g: &ConicGradient, repeating: bool, rect: Rect, current: Rgba, ctx: LengthCtx) -> Res<Brush> {
    let at = typed::resolve_position(&g.position, ctx)?;
    let mut raw: Vec<(Rgba, Option<f32>)> = Vec::new();
    for item in &g.items {
        let GradientItem::ColorStop(stop) = item else { return Err("a gradient colour hint is not supported".into()) };
        let color = typed::resolve_css_color(&stop.color, current)?;
        let at = match &stop.position {
            None => None,
            Some(DimensionPercentage::Dimension(a)) => Some(a.to_radians() / std::f32::consts::TAU),
            Some(DimensionPercentage::Percentage(p)) => Some(p.0),
            Some(DimensionPercentage::Calc(_)) => return Err("calc() in a conic gradient stop is not supported".into()),
        };
        raw.push((color, at));
    }
    let Some(last) = raw.len().checked_sub(1) else { return Err("a gradient needs colour stops".into()) };
    raw[0].1.get_or_insert(0.0);
    raw[last].1.get_or_insert(1.0);
    let mut prev = 0usize;
    for i in 1..=last {
        if let Some(b) = raw[i].1 {
            let a = raw[prev].1.unwrap_or(0.0);
            for (k, stop) in raw.iter_mut().enumerate().take(i).skip(prev + 1) {
                stop.1 = Some(a + (b - a) * (k - prev) as f32 / (i - prev) as f32);
            }
            prev = i;
        }
    }
    let mut max = 0.0f32;
    let mut stops: Vec<GradientStop> = raw
        .into_iter()
        .map(|(color, p)| {
            max = max.max(p.unwrap_or(0.0));
            GradientStop { offset: max, color }
        })
        .collect();
    if repeating {
        stops = repeated(&stops, 0.0, 1.0)?;
    }
    Ok(Brush::Conic { center: (rect.x + at.x.resolve(rect.w), rect.y + at.y.resolve(rect.h)), from: g.angle.to_radians(), stops })
}

/// A gradient image resolved for a box in page pixels.
pub(crate) fn gradient(g: &Gradient, rect: Rect, current: Rgba, ctx: LengthCtx) -> Res<Brush> {
    match g {
        Gradient::Linear(l) => linear(l, false, rect, current, ctx),
        Gradient::Radial(r) => radial(r, false, rect, current, ctx),
        Gradient::RepeatingLinear(l) => linear(l, true, rect, current, ctx),
        Gradient::RepeatingRadial(r) => radial(r, true, rect, current, ctx),
        Gradient::Conic(c) => conic(c, false, rect, current, ctx),
        Gradient::RepeatingConic(c) => conic(c, true, rect, current, ctx),
        Gradient::WebKitGradient(_) => Err("-webkit-gradient() is not supported".into()),
    }
}

fn shape_radius(r: &ShapeRadius, ctx: LengthCtx, basis: f32, closest: f32, farthest: f32) -> Res<f32> {
    Ok(match r {
        ShapeRadius::LengthPercentage(lp) => typed::resolve_lp(lp, ctx)?.resolve(basis),
        ShapeRadius::ClosestSide => closest,
        ShapeRadius::FarthestSide => farthest,
    })
}

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> String {
    format!("M {} {} A {rx} {ry} 0 1 0 {} {} A {rx} {ry} 0 1 0 {} {} Z", cx - rx, cy, cx + rx, cy, cx - rx, cy)
}

pub(crate) fn clip_text(c: &StyleClip) -> String {
    match c {
        StyleClip::Css(c) => css_text(c),
        StyleClip::Path(_) => "path()".into(),
    }
}

/// A `clip-path` basic shape as a clip in page pixels.
pub(crate) fn clip_path(c: &StyleClip, rect: Rect, ctx: LengthCtx) -> Res<Clip> {
    let c = match c {
        StyleClip::Css(c) => c,
        StyleClip::Path(d) => {
            let mut path = kurbo::BezPath::from_svg(d).map_err(|e| format!("path() data: {e}"))?;
            path.apply_affine(kurbo::Affine::translate((rect.x as f64, rect.y as f64)));
            return Ok(Clip::Path(path.to_svg()));
        }
    };
    let (w, h) = (rect.w, rect.h);
    let ClipPath::Shape { shape, reference_box } = c else { return Err(format!("clip-path {} is not supported", css_text(c))) };
    if *reference_box != GeometryBox::BorderBox {
        return Err(format!("clip-path reference box {} is not supported", css_text(reference_box)));
    }
    match &**shape {
        BasicShape::Inset(i) => {
            let v = |lp: &lightningcss::values::length::LengthPercentage, basis: f32| typed::resolve_lp(lp, ctx).map(|l| l.resolve(basis));
            let (t, r, b, l) = (v(&i.rect.0, h)?, v(&i.rect.1, w)?, v(&i.rect.2, h)?, v(&i.rect.3, w)?);
            let inner = Rect { x: rect.x + l, y: rect.y + t, w: (w - l - r).max(0.0), h: (h - t - b).max(0.0) };
            Ok(Clip::Rect { rect: inner, radii: inset_radii(&i.radius, inner.w, inner.h, ctx)? })
        }
        BasicShape::Circle(c) => {
            let at = typed::resolve_position(&c.position, ctx)?;
            let (ox, oy) = (at.x.resolve(w), at.y.resolve(h));
            let closest = ox.min(w - ox).min(oy).min(h - oy);
            let farthest = ox.max(w - ox).max(oy).max(h - oy);
            let diag = ((w * w + h * h) / 2.0).sqrt();
            let r = shape_radius(&c.radius, ctx, diag, closest, farthest)?;
            Ok(Clip::Path(ellipse_path(rect.x + ox, rect.y + oy, r, r)))
        }
        BasicShape::Ellipse(e) => {
            let at = typed::resolve_position(&e.position, ctx)?;
            let (ox, oy) = (at.x.resolve(w), at.y.resolve(h));
            let rx = shape_radius(&e.radius_x, ctx, w, ox.min(w - ox), ox.max(w - ox))?;
            let ry = shape_radius(&e.radius_y, ctx, h, oy.min(h - oy), oy.max(h - oy))?;
            Ok(Clip::Path(ellipse_path(rect.x + ox, rect.y + oy, rx, ry)))
        }
        BasicShape::Polygon(p) => {
            if p.fill_rule == FillRule::Evenodd {
                return Err("polygon() with evenodd is not supported".into());
            }
            let mut d = String::new();
            for (i, pt) in typed::polygon_points(p, ctx)?.iter().enumerate() {
                d.push_str(&format!("{} {} {} ", if i == 0 { "M" } else { "L" }, rect.x + pt.x.resolve(w), rect.y + pt.y.resolve(h)));
            }
            d.push('Z');
            Ok(Clip::Path(d))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::resolved;

    fn first(html: &str) -> (ve_dom::Document, ve_style::typed::StyleMap) {
        resolved(html)
    }

    #[test]
    fn transform_composes_left_to_right_and_percent_follows_the_box() {
        let (doc, styles) = first("<div id=a style='transform: translate(10px, 20px) scale(2)'></div><div id=b style='translate: 50% 0'></div>");
        let a = styles.get(doc.get_element_by_id("a").unwrap()).unwrap();
        assert_eq!(matrix(a, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }).flatten().as_affine(), Some([2.0, 0.0, 0.0, 2.0, 10.0, 20.0]));
        let b = styles.get(doc.get_element_by_id("b").unwrap()).unwrap();
        assert_eq!(matrix(b, Rect { x: 0.0, y: 0.0, w: 200.0, h: 100.0 }).0[12], 100.0);
    }

    #[test]
    fn radii_clamp_to_the_box() {
        let (doc, styles) = first("<div id=a style='border-radius: 10px 20px'></div><div id=b style='border-radius: 100px'></div>");
        let a = styles.get(doc.get_element_by_id("a").unwrap()).unwrap();
        let r = radii(a, 100.0, 100.0);
        assert_eq!(
            r,
            CornerRadii {
                top_left: Corner::circle(10.0),
                top_right: Corner::circle(20.0),
                bottom_right: Corner::circle(10.0),
                bottom_left: Corner::circle(20.0)
            }
        );
        let b = styles.get(doc.get_element_by_id("b").unwrap()).unwrap();
        assert_eq!(radii(b, 100.0, 40.0).top_left, Corner::circle(20.0));
        let (doc, styles) = first("<div id=e style='border-radius: 50% / 20%'></div>");
        let e = radii(styles.get(doc.get_element_by_id("e").unwrap()).unwrap(), 100.0, 50.0);
        assert_eq!(e.top_left, Corner { x: 50.0, y: 10.0 });
    }

    #[test]
    fn stops_fill_missing_positions_and_resolve_px() {
        let (doc, styles) = first(
            "<div id=a style='background-image: linear-gradient(red, blue, lime)'></div><div id=b style='background-image: linear-gradient(to right, red 10px, blue 50%)'></div>",
        );
        let rect = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let g = |id: &str| {
            let s = styles.get(doc.get_element_by_id(id).unwrap()).unwrap();
            let ve_style::typed::css::Image::Gradient(g) = &s.background_image()[0] else { panic!("no gradient") };
            gradient(g, rect, Rgba::BLACK, s.length_ctx()).unwrap()
        };
        let Brush::Linear { stops, .. } = g("a") else { panic!() };
        assert_eq!(stops.iter().map(|s| s.offset).collect::<Vec<_>>(), vec![0.0, 0.5, 1.0]);
        let Brush::Linear { stops, start, end, .. } = g("b") else { panic!() };
        assert_eq!(stops.iter().map(|s| s.offset).collect::<Vec<_>>(), vec![0.1, 0.5]);
        assert_eq!((start, end), ((0.0, 50.0), (100.0, 50.0)));
    }

    #[test]
    fn clip_path_shapes_resolve_against_the_box() {
        let (doc, styles) =
            first("<div id=a style='clip-path: inset(10px 20px round 5px)'></div><div id=b style='clip-path: polygon(0 0, 100% 0, 50% 100%)'></div>");
        let rect = Rect { x: 10.0, y: 10.0, w: 100.0, h: 50.0 };
        let clip = |id: &str| {
            let s = styles.get(doc.get_element_by_id(id).unwrap()).unwrap();
            clip_path(s.clip_path().as_ref().unwrap(), rect, s.length_ctx()).unwrap()
        };
        assert_eq!(clip("a"), Clip::Rect { rect: Rect { x: 30.0, y: 20.0, w: 60.0, h: 30.0 }, radii: CornerRadii::circular(5.0) });
        assert_eq!(clip("b"), Clip::Path("M 10 10 L 110 10 L 60 60 Z".into()));
    }

    #[test]
    fn a_clip_path_path_starts_at_the_corner_of_the_box() {
        let rect = Rect { x: 10.0, y: 20.0, w: 100.0, h: 50.0 };
        let (doc, styles) = first("<div id=a style='clip-path: path(\"M1 2h3V9z\")'></div>");
        let s = styles.get(doc.get_element_by_id("a").unwrap()).unwrap();
        let moved = clip_path(s.clip_path().as_ref().unwrap(), rect, s.length_ctx()).unwrap();
        assert_eq!(moved, Clip::Path(kurbo::BezPath::from_svg("M11 22 L14 22 L14 29 Z").unwrap().to_svg()));
    }

    #[test]
    fn filters_resolve_current_colour() {
        let (doc, styles) = first("<div id=a style='color: red; filter: blur(8px) drop-shadow(2px 3px 4px)'></div>");
        let f = filters(styles.get(doc.get_element_by_id("a").unwrap()).unwrap(), &|_| Err("no svg".into()));
        assert_eq!(f, vec![Filter::Blur(8.0), Filter::DropShadow { dx: 2.0, dy: 3.0, sigma: 4.0, color: Rgba::new(255, 0, 0, 255) }]);
    }
}
