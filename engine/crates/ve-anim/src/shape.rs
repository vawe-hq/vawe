//! Lists and shapes: `filter`, `box-shadow`, `clip-path` and `transform-origin`.

use lightningcss::properties::border_radius::BorderRadius;
use lightningcss::properties::box_shadow::BoxShadow;
use lightningcss::properties::effects::{DropShadow, Filter, FilterList};
use lightningcss::properties::masking::ClipPath;
use lightningcss::properties::text::TextShadow;
use lightningcss::values::angle::Angle;
use lightningcss::values::color::{CssColor, RGBA};
use lightningcss::values::length::LengthPercentage;
use lightningcss::values::percentage::NumberOrPercentage;
use lightningcss::values::position::{Position, PositionComponent};
use lightningcss::values::rect::Rect;
use lightningcss::values::shape::{BasicShape, Circle, Ellipse, InsetRect, ShapeRadius};
use lightningcss::values::size::Size2D;

use crate::color::lerp_color;
use crate::length::{lerp, lerp_len, lerp_lp, zero_len};

type Current<'a> = &'a dyn Fn() -> Option<RGBA>;

fn num(n: &NumberOrPercentage) -> f32 {
    match n {
        NumberOrPercentage::Number(v) => *v,
        NumberOrPercentage::Percentage(p) => p.0,
    }
}

fn transparent() -> CssColor {
    CssColor::RGBA(RGBA::from_floats(0.0, 0.0, 0.0, 0.0))
}

// ---- box-shadow ----------------------------------------------------------------------------------------------------

fn lerp_shadow(a: &BoxShadow, b: &BoxShadow, t: f64, cur: Current) -> Option<BoxShadow> {
    if a.inset != b.inset {
        return None;
    }
    Some(BoxShadow {
        color: lerp_color(&a.color, &b.color, t, cur)?,
        x_offset: lerp_len(&a.x_offset, &b.x_offset, t)?,
        y_offset: lerp_len(&a.y_offset, &b.y_offset, t)?,
        blur: lerp_len(&a.blur, &b.blur, t)?,
        spread: lerp_len(&a.spread, &b.spread, t)?,
        inset: a.inset,
    })
}

fn no_shadow(like: &BoxShadow) -> BoxShadow {
    BoxShadow { color: transparent(), x_offset: zero_len(), y_offset: zero_len(), blur: zero_len(), spread: zero_len(), inset: like.inset }
}

pub(crate) fn lerp_shadows(a: &[BoxShadow], b: &[BoxShadow], t: f64, cur: Current) -> Option<Vec<BoxShadow>> {
    (0..a.len().max(b.len()))
        .map(|i| match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) => lerp_shadow(x, y, t, cur),
            (Some(x), None) => lerp_shadow(x, &no_shadow(x), t, cur),
            (None, Some(y)) => lerp_shadow(&no_shadow(y), y, t, cur),
            (None, None) => None,
        })
        .collect()
}

// ---- text-shadow ---------------------------------------------------------------------------------------------------

/// A text shadow is a box shadow without spread or inset, so it is blended as one.
pub(crate) fn lerp_text_shadows(a: &[TextShadow], b: &[TextShadow], t: f64, cur: Current) -> Option<Vec<TextShadow>> {
    let boxed = |s: &TextShadow| BoxShadow {
        color: s.color.clone(),
        x_offset: s.x_offset.clone(),
        y_offset: s.y_offset.clone(),
        blur: s.blur.clone(),
        spread: s.spread.clone(),
        inset: false,
    };
    let (a, b): (Vec<_>, Vec<_>) = (a.iter().map(boxed).collect(), b.iter().map(boxed).collect());
    Some(
        lerp_shadows(&a, &b, t, cur)?
            .into_iter()
            .map(|s| TextShadow { color: s.color, x_offset: s.x_offset, y_offset: s.y_offset, blur: s.blur, spread: s.spread })
            .collect(),
    )
}

// ---- filter --------------------------------------------------------------------------------------------------------

fn identity(f: &Filter<'static>) -> Option<Filter<'static>> {
    let one = || NumberOrPercentage::Number(1.0);
    let zero = || NumberOrPercentage::Number(0.0);
    Some(match f {
        Filter::Blur(_) => Filter::Blur(zero_len()),
        Filter::Brightness(_) => Filter::Brightness(one()),
        Filter::Contrast(_) => Filter::Contrast(one()),
        Filter::Saturate(_) => Filter::Saturate(one()),
        Filter::Opacity(_) => Filter::Opacity(one()),
        Filter::Grayscale(_) => Filter::Grayscale(zero()),
        Filter::Invert(_) => Filter::Invert(zero()),
        Filter::Sepia(_) => Filter::Sepia(zero()),
        Filter::HueRotate(_) => Filter::HueRotate(Angle::Deg(0.0)),
        Filter::DropShadow(_) => Filter::DropShadow(DropShadow { color: transparent(), x_offset: zero_len(), y_offset: zero_len(), blur: zero_len() }),
        Filter::Url(_) => return None,
    })
}

fn lerp_filter(a: &Filter<'static>, b: &Filter<'static>, t: f64, cur: Current) -> Option<Filter<'static>> {
    let amount = |x: &NumberOrPercentage, y: &NumberOrPercentage| NumberOrPercentage::Number(lerp(num(x), num(y), t));
    Some(match (a, b) {
        (Filter::Blur(x), Filter::Blur(y)) => Filter::Blur(lerp_len(x, y, t)?),
        (Filter::Brightness(x), Filter::Brightness(y)) => Filter::Brightness(amount(x, y)),
        (Filter::Contrast(x), Filter::Contrast(y)) => Filter::Contrast(amount(x, y)),
        (Filter::Saturate(x), Filter::Saturate(y)) => Filter::Saturate(amount(x, y)),
        (Filter::Opacity(x), Filter::Opacity(y)) => Filter::Opacity(amount(x, y)),
        (Filter::Grayscale(x), Filter::Grayscale(y)) => Filter::Grayscale(amount(x, y)),
        (Filter::Invert(x), Filter::Invert(y)) => Filter::Invert(amount(x, y)),
        (Filter::Sepia(x), Filter::Sepia(y)) => Filter::Sepia(amount(x, y)),
        (Filter::HueRotate(x), Filter::HueRotate(y)) => Filter::HueRotate(Angle::Deg(lerp(x.to_degrees(), y.to_degrees(), t))),
        (Filter::DropShadow(x), Filter::DropShadow(y)) => Filter::DropShadow(DropShadow {
            color: lerp_color(&x.color, &y.color, t, cur)?,
            x_offset: lerp_len(&x.x_offset, &y.x_offset, t)?,
            y_offset: lerp_len(&x.y_offset, &y.y_offset, t)?,
            blur: lerp_len(&x.blur, &y.blur, t)?,
        }),
        _ => return None,
    })
}

fn items<'a>(list: &'a FilterList<'static>) -> &'a [Filter<'static>] {
    match list {
        FilterList::None => &[],
        FilterList::Filters(v) => v,
    }
}

pub(crate) fn lerp_filters(a: &FilterList<'static>, b: &FilterList<'static>, t: f64, cur: Current) -> Option<FilterList<'static>> {
    let (fa, fb) = (items(a), items(b));
    let out: Vec<Filter<'static>> = (0..fa.len().max(fb.len()))
        .map(|i| match (fa.get(i), fb.get(i)) {
            (Some(x), Some(y)) => lerp_filter(x, y, t, cur),
            (Some(x), None) => lerp_filter(x, &identity(x)?, t, cur),
            (None, Some(y)) => lerp_filter(&identity(y)?, y, t, cur),
            (None, None) => None,
        })
        .collect::<Option<_>>()?;
    Some(if out.is_empty() { FilterList::None } else { FilterList::Filters(out.into_iter().collect()) })
}

// ---- positions and clip-path ---------------------------------------------------------------------------------------

fn component<S: Into<LengthPercentage> + Clone>(c: &PositionComponent<S>) -> Option<LengthPercentage> {
    match c {
        PositionComponent::Center => Some(lightningcss::values::percentage::DimensionPercentage::Percentage(lightningcss::values::percentage::Percentage(0.5))),
        PositionComponent::Length(l) => Some(l.clone()),
        PositionComponent::Side { side, offset: None } => Some(side.clone().into()),
        PositionComponent::Side { offset: Some(_), .. } => None,
    }
}

fn lerp_position(a: &Position, b: &Position, t: f64) -> Option<Position> {
    Some(Position {
        x: PositionComponent::Length(lerp_lp(&component(&a.x)?, &component(&b.x)?, t)?),
        y: PositionComponent::Length(lerp_lp(&component(&a.y)?, &component(&b.y)?, t)?),
    })
}

pub(crate) fn lerp_origin(a: &Position, b: &Position, t: f64) -> Option<Position> {
    lerp_position(a, b, t)
}

fn lerp_pair(a: &Size2D<LengthPercentage>, b: &Size2D<LengthPercentage>, t: f64) -> Option<Size2D<LengthPercentage>> {
    Some(Size2D(lerp_lp(&a.0, &b.0, t)?, lerp_lp(&a.1, &b.1, t)?))
}

fn lerp_radius(a: &BorderRadius, b: &BorderRadius, t: f64) -> Option<BorderRadius> {
    Some(BorderRadius {
        top_left: lerp_pair(&a.top_left, &b.top_left, t)?,
        top_right: lerp_pair(&a.top_right, &b.top_right, t)?,
        bottom_right: lerp_pair(&a.bottom_right, &b.bottom_right, t)?,
        bottom_left: lerp_pair(&a.bottom_left, &b.bottom_left, t)?,
    })
}

fn lerp_shape_radius(a: &ShapeRadius, b: &ShapeRadius, t: f64) -> Option<ShapeRadius> {
    match (a, b) {
        (ShapeRadius::LengthPercentage(x), ShapeRadius::LengthPercentage(y)) => Some(ShapeRadius::LengthPercentage(lerp_lp(x, y, t)?)),
        _ => None,
    }
}

fn lerp_shape(a: &BasicShape, b: &BasicShape, t: f64) -> Option<BasicShape> {
    Some(match (a, b) {
        (BasicShape::Inset(x), BasicShape::Inset(y)) => BasicShape::Inset(InsetRect {
            rect: Rect(
                lerp_lp(&x.rect.0, &y.rect.0, t)?,
                lerp_lp(&x.rect.1, &y.rect.1, t)?,
                lerp_lp(&x.rect.2, &y.rect.2, t)?,
                lerp_lp(&x.rect.3, &y.rect.3, t)?,
            ),
            radius: lerp_radius(&x.radius, &y.radius, t)?,
        }),
        (BasicShape::Circle(x), BasicShape::Circle(y)) => {
            BasicShape::Circle(Circle { radius: lerp_shape_radius(&x.radius, &y.radius, t)?, position: lerp_position(&x.position, &y.position, t)? })
        }
        (BasicShape::Ellipse(x), BasicShape::Ellipse(y)) => BasicShape::Ellipse(Ellipse {
            radius_x: lerp_shape_radius(&x.radius_x, &y.radius_x, t)?,
            radius_y: lerp_shape_radius(&x.radius_y, &y.radius_y, t)?,
            position: lerp_position(&x.position, &y.position, t)?,
        }),
        _ => return None,
    })
}

pub(crate) fn lerp_clip(a: &ClipPath<'static>, b: &ClipPath<'static>, t: f64) -> Option<ClipPath<'static>> {
    match (a, b) {
        (ClipPath::Shape { shape: x, reference_box: rx }, ClipPath::Shape { shape: y, reference_box: ry }) if rx == ry => {
            Some(ClipPath::Shape { shape: Box::new(lerp_shape(x, y, t)?), reference_box: *rx })
        }
        _ => None,
    }
}
