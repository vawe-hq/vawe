//! Interpolation of typed property values. A keyframe value is parsed once by lightningcss; two values of the same longhand
//! blend by their type and the result is a lightningcss property again, which the style system applies. A pair that has no
//! blend is discrete: the first value up to 50%, the second after.

use lightningcss::properties::Property as P;
use lightningcss::properties::align::GapValue;
use lightningcss::properties::background::BackgroundSize;
use lightningcss::properties::border::BorderSideWidth;
use lightningcss::properties::font::{AbsoluteFontWeight, FontSize, FontStretch, FontWeight, LineHeight, VerticalAlign};
use lightningcss::properties::masking::ClipPath;
use lightningcss::properties::position::ZIndex;
use lightningcss::properties::size::{MaxSize, Size};
use lightningcss::properties::svg::{SVGPaint, StrokeDasharray};
use lightningcss::properties::text::{Spacing, TextDecorationThickness};
use lightningcss::stylesheet::PrinterOptions;
use lightningcss::values::alpha::AlphaValue;
use lightningcss::values::color::RGBA;
use lightningcss::values::length::{Length, LengthPercentageOrAuto, LengthValue};
use lightningcss::values::percentage::Percentage;
use ve_style::registered::leading_zeros;
use ve_style::typed::{font_stretch_percent, font_variations};

use crate::color::lerp_color;
use crate::length::{lerp, lerp_len, lerp_lp};
use crate::shape::{lerp_clip, lerp_filters, lerp_origin, lerp_shadows, lerp_text_shadows};
use crate::transform::{lerp_rotate, lerp_scale, lerp_transform, lerp_translate};

/// One sampled value: a typed lightningcss property.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimValue(P<'static>);

impl AnimValue {
    pub fn new(property: P<'static>) -> AnimValue {
        AnimValue(property)
    }

    pub fn property(&self) -> &P<'static> {
        &self.0
    }

    pub fn into_property(self) -> P<'static> {
        self.0
    }

    /// The value as css text, for script reads such as `getComputedStyle`.
    pub fn css(&self) -> String {
        match self.0.value_to_css_string(PrinterOptions::default()) {
            Ok(text) => leading_zeros(&text),
            Err(e) => {
                ve_dom::diag::problem(format!("{}: the value cannot be printed ({e})", self.0.property_id().name()));
                String::new()
            }
        }
    }
}

pub fn camel_to_kebab(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_string();
    }
    if name == "cssFloat" {
        return "float".into();
    }
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 || name.starts_with("Webkit") {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The colour a `currentcolor` keyframe stands for, asked only when a pair needs it.
pub type CurrentColor<'a> = &'a dyn Fn() -> Option<RGBA>;

/// `a` to `b` at `t` (outside `0..=1` extrapolates where the type allows it).
pub fn interpolate(a: &P<'static>, b: &P<'static>, t: f64, current: CurrentColor) -> P<'static> {
    blend(a, b, t, current).unwrap_or_else(|| discrete(a, b, t))
}

fn discrete(a: &P<'static>, b: &P<'static>, t: f64) -> P<'static> {
    if let (P::Visibility(x), P::Visibility(y)) = (a, b) {
        let hidden = |v: &lightningcss::properties::display::Visibility| {
            matches!(v, lightningcss::properties::display::Visibility::Hidden | lightningcss::properties::display::Visibility::Collapse)
        };
        if hidden(x) != hidden(y) && t > 0.0 && t < 1.0 {
            return if hidden(x) { b.clone() } else { a.clone() };
        }
    }
    if let (P::Display(x), P::Display(y)) = (a, b) {
        let none = |v: &lightningcss::properties::display::Display| {
            matches!(v, lightningcss::properties::display::Display::Keyword(lightningcss::properties::display::DisplayKeyword::None))
        };
        if none(x) != none(y) && t > 0.0 && t < 1.0 {
            return if none(x) { b.clone() } else { a.clone() };
        }
    }
    if t < 0.5 { a.clone() } else { b.clone() }
}

fn weight(w: &FontWeight) -> Option<f32> {
    match w {
        FontWeight::Absolute(AbsoluteFontWeight::Weight(n)) => Some(*n),
        FontWeight::Absolute(AbsoluteFontWeight::Normal) => Some(400.0),
        FontWeight::Absolute(AbsoluteFontWeight::Bold) => Some(700.0),
        FontWeight::Bolder | FontWeight::Lighter => None,
    }
}

fn spacing(s: &Spacing) -> Length {
    match s {
        Spacing::Normal => Length::Value(LengthValue::Px(0.0)),
        Spacing::Length(l) => l.clone(),
    }
}

fn border_width(w: &BorderSideWidth) -> Length {
    Length::Value(LengthValue::Px(match w {
        BorderSideWidth::Thin => 1.0,
        BorderSideWidth::Medium => 3.0,
        BorderSideWidth::Thick => 5.0,
        BorderSideWidth::Length(Length::Value(v)) => return Length::Value(v.clone()),
        BorderSideWidth::Length(l @ Length::Calc(_)) => return l.clone(),
    }))
}

fn lpa(a: &LengthPercentageOrAuto, b: &LengthPercentageOrAuto, t: f64) -> Option<LengthPercentageOrAuto> {
    match (a, b) {
        (LengthPercentageOrAuto::LengthPercentage(x), LengthPercentageOrAuto::LengthPercentage(y)) => {
            Some(LengthPercentageOrAuto::LengthPercentage(lerp_lp(x, y, t)?))
        }
        _ => None,
    }
}

fn size(a: &Size, b: &Size, t: f64) -> Option<Size> {
    match (a, b) {
        (Size::LengthPercentage(x), Size::LengthPercentage(y)) => Some(Size::LengthPercentage(lerp_lp(x, y, t)?)),
        _ => None,
    }
}

fn max_size(a: &MaxSize, b: &MaxSize, t: f64) -> Option<MaxSize> {
    match (a, b) {
        (MaxSize::LengthPercentage(x), MaxSize::LengthPercentage(y)) => Some(MaxSize::LengthPercentage(lerp_lp(x, y, t)?)),
        _ => None,
    }
}

fn gap(a: &GapValue, b: &GapValue, t: f64) -> Option<GapValue> {
    match (a, b) {
        (GapValue::LengthPercentage(x), GapValue::LengthPercentage(y)) => Some(GapValue::LengthPercentage(lerp_lp(x, y, t)?)),
        _ => None,
    }
}

fn paint(a: &SVGPaint<'static>, b: &SVGPaint<'static>, t: f64, cur: CurrentColor) -> Option<SVGPaint<'static>> {
    match (a, b) {
        (SVGPaint::Color(x), SVGPaint::Color(y)) => Some(SVGPaint::Color(lerp_color(x, y, t, cur)?)),
        _ => None,
    }
}

/// Matches two properties of one variant and blends their payload; a failed blend leaves the pair discrete.
macro_rules! same {
    ($a:expr, $b:expr; $($v:ident)|+ => |$x:ident, $y:ident| $e:expr) => {
        match ($a, $b) {
            $((P::$v($x), P::$v($y)) => return Some(P::$v($e)),)+
            _ => {}
        }
    };
}

/// As `same!` for the variants that carry a vendor prefix.
macro_rules! prefixed {
    ($a:expr, $b:expr; $($v:ident)|+ => |$x:ident, $y:ident| $e:expr) => {
        match ($a, $b) {
            $((P::$v($x, p), P::$v($y, _)) => return Some(P::$v($e, *p)),)+
            _ => {}
        }
    };
}

fn blend(a: &P<'static>, b: &P<'static>, t: f64, cur: CurrentColor) -> Option<P<'static>> {
    same!(a, b; Opacity | FillOpacity | StrokeOpacity => |x, y| AlphaValue(lerp(x.0, y.0, t)));
    same!(a, b; StrokeMiterlimit => |x, y| lerp(*x, *y, t));
    prefixed!(a, b; FlexGrow | FlexShrink => |x, y| lerp(*x, *y, t));
    prefixed!(a, b; Order => |x, y| lerp(*x as f32, *y as f32, t).round() as i32);
    same!(a, b; Top | Right | Bottom | Left | MarginTop | MarginRight | MarginBottom | MarginLeft | PaddingTop | PaddingRight | PaddingBottom | PaddingLeft => |x, y| lpa(x, y, t)?);
    prefixed!(a, b; FlexBasis => |x, y| lpa(x, y, t)?);
    same!(a, b; Width | Height | MinWidth | MinHeight => |x, y| size(x, y, t)?);
    same!(a, b; MaxWidth | MaxHeight => |x, y| max_size(x, y, t)?);
    same!(a, b; RowGap | ColumnGap => |x, y| gap(x, y, t)?);
    same!(a, b; BorderTopWidth | BorderRightWidth | BorderBottomWidth | BorderLeftWidth | OutlineWidth => |x, y| BorderSideWidth::Length(lerp_len(&border_width(x), &border_width(y), t)?));
    prefixed!(a, b; BorderTopLeftRadius | BorderTopRightRadius | BorderBottomRightRadius | BorderBottomLeftRadius => |x, y| lightningcss::values::size::Size2D(lerp_lp(&x.0, &y.0, t)?, lerp_lp(&x.1, &y.1, t)?));
    same!(a, b; Color | BackgroundColor | BorderTopColor | BorderRightColor | BorderBottomColor | BorderLeftColor | OutlineColor => |x, y| lerp_color(x, y, t, cur)?);
    same!(a, b; Fill | Stroke => |x, y| paint(x, y, t, cur)?);
    same!(a, b; StrokeWidth | StrokeDashoffset => |x, y| lerp_lp(x, y, t)?);
    same!(a, b; StrokeDasharray => |x, y| dasharray(x, y, t)?);
    prefixed!(a, b; TextDecorationColor => |x, y| lerp_color(x, y, t, cur)?);
    same!(a, b; Translate => |x, y| lerp_translate(x, y, t)?);
    same!(a, b; Rotate => |x, y| lerp_rotate(x, y, t)?);
    same!(a, b; Scale => |x, y| lerp_scale(x, y, t)?);
    prefixed!(a, b; Transform => |x, y| lightningcss::properties::transform::TransformList(lerp_transform(&x.0, &y.0, t)?));
    prefixed!(a, b; TransformOrigin => |x, y| lerp_origin(x, y, t)?);
    prefixed!(a, b; MaskPosition => |x, y| mask_positions(x, y, t)?.into_iter().collect());
    prefixed!(a, b; MaskSize => |x, y| mask_sizes(x, y, t)?.into_iter().collect());
    prefixed!(a, b; Filter | BackdropFilter => |x, y| lerp_filters(x, y, t, cur)?);
    prefixed!(a, b; BoxShadow => |x, y| lerp_shadows(x, y, t, cur)?.into_iter().collect());
    same!(a, b; TextShadow => |x, y| lerp_text_shadows(x, y, t, cur)?.into_iter().collect());
    prefixed!(a, b; ClipPath => |x, y| clip(x, y, t)?);
    match (a, b) {
        (P::ZIndex(ZIndex::Integer(x)), P::ZIndex(ZIndex::Integer(y))) => Some(P::ZIndex(ZIndex::Integer(lerp(*x as f32, *y as f32, t).round() as i32))),
        (P::FontWeight(x), P::FontWeight(y)) => {
            let w = lerp(weight(x)?, weight(y)?, t).clamp(1.0, 1000.0);
            Some(P::FontWeight(FontWeight::Absolute(AbsoluteFontWeight::Weight(w))))
        }
        (P::FontSize(FontSize::Length(x)), P::FontSize(FontSize::Length(y))) => Some(P::FontSize(FontSize::Length(lerp_lp(x, y, t)?))),
        (P::LineHeight(LineHeight::Number(x)), P::LineHeight(LineHeight::Number(y))) => Some(P::LineHeight(LineHeight::Number(lerp(*x, *y, t)))),
        (P::LineHeight(LineHeight::Length(x)), P::LineHeight(LineHeight::Length(y))) => Some(P::LineHeight(LineHeight::Length(lerp_lp(x, y, t)?))),
        (P::LetterSpacing(x), P::LetterSpacing(y)) => Some(P::LetterSpacing(Spacing::Length(lerp_len(&spacing(x), &spacing(y), t)?))),
        (P::WordSpacing(x), P::WordSpacing(y)) => Some(P::WordSpacing(Spacing::Length(lerp_len(&spacing(x), &spacing(y), t)?))),
        (P::VerticalAlign(VerticalAlign::Length(x)), P::VerticalAlign(VerticalAlign::Length(y))) => {
            Some(P::VerticalAlign(VerticalAlign::Length(lerp_lp(x, y, t)?)))
        }
        (P::FontStretch(x), P::FontStretch(y)) => {
            Some(P::FontStretch(FontStretch::Percentage(Percentage(lerp(font_stretch_percent(x) / 100.0, font_stretch_percent(y) / 100.0, t)))))
        }
        (
            P::TextDecorationThickness(TextDecorationThickness::LengthPercentage(x)),
            P::TextDecorationThickness(TextDecorationThickness::LengthPercentage(y)),
        ) => Some(P::TextDecorationThickness(TextDecorationThickness::LengthPercentage(lerp_lp(x, y, t)?))),
        (P::Custom(x), P::Custom(y)) if x.name.as_ref() == "font-variation-settings" && y.name.as_ref() == "font-variation-settings" => variations(a, b, t),
        (P::Custom(x), P::Custom(y)) if x.name.as_ref() == "outline-offset" && y.name.as_ref() == "outline-offset" => outline_offset(a, b, t),
        (P::Custom(x), P::Custom(y)) if x.name == y.name && x.name.as_ref().starts_with("stop-") => stop(x.name.as_ref(), a, b, t, cur),
        (P::Unparsed(x), P::Unparsed(y)) if x.property_id.name() == "clip-path" && y.property_id.name() == "clip-path" => same_path(a, b),
        _ => None,
    }
}

fn stop(name: &str, a: &P<'static>, b: &P<'static>, t: f64, cur: CurrentColor) -> Option<P<'static>> {
    let text = |p: &P<'static>| p.value_to_css_string(PrinterOptions::default()).ok();
    let (x, y) = (text(a)?, text(b)?);
    let mixed = if name == "stop-color" {
        let colour = |v: &str| <lightningcss::values::color::CssColor as lightningcss::traits::Parse>::parse_string(v).ok();
        lightningcss::traits::ToCss::to_css_string(&lerp_color(&colour(&x)?, &colour(&y)?, t, cur)?, PrinterOptions::default()).ok()?
    } else {
        let number = |v: &str| v.strip_suffix('%').map_or_else(|| v.parse::<f32>().ok(), |p| p.parse::<f32>().ok().map(|n| n / 100.0));
        lerp(number(&x)?, number(&y)?, t).to_string()
    };
    ve_style::typed::parse_declaration(name, &mixed).ok()?.pop()
}

fn same_path(a: &P<'static>, b: &P<'static>) -> Option<P<'static>> {
    if a == b {
        return Some(a.clone());
    }
    ve_dom::diag::unsupported("clip-path", "path()", "two path() shapes cannot be blended yet; set the path for each time with window.seek");
    None
}

fn outline_offset(a: &P<'static>, b: &P<'static>, t: f64) -> Option<P<'static>> {
    use lightningcss::traits::{Parse, ToCss};
    let length = |p: &P<'static>| p.value_to_css_string(PrinterOptions::default()).ok().and_then(|v| Length::parse_string(&v).ok());
    let mixed = lerp_len(&length(a)?, &length(b)?, t)?.to_css_string(PrinterOptions::default()).ok()?;
    ve_style::typed::parse_declaration("outline-offset", &mixed).ok()?.pop()
}

/// Blink blends `font-variation-settings` axis by axis when both lists name the same axes in the same order.
fn variations(a: &P<'static>, b: &P<'static>, t: f64) -> Option<P<'static>> {
    let list = |p: &P<'static>| p.value_to_css_string(PrinterOptions::default()).ok().and_then(|text| font_variations(&text).ok());
    let (x, y) = (list(a)?, list(b)?);
    if x.len() != y.len() || x.iter().zip(&y).any(|(p, q)| p.tag != q.tag) {
        return None;
    }
    let text = x.iter().zip(&y).map(|(p, q)| format!("\"{}\" {}", String::from_utf8_lossy(&p.tag), lerp(p.value, q.value, t))).collect::<Vec<_>>().join(", ");
    let text = if text.is_empty() { "normal".to_string() } else { text };
    ve_style::typed::parse_declaration("font-variation-settings", &text).ok()?.pop()
}

/// `mask-position` and `mask-size` are lists: they blend layer by layer once both are repeated to their common length.
fn mask_positions(
    a: &[lightningcss::values::position::Position],
    b: &[lightningcss::values::position::Position],
    t: f64,
) -> Option<Vec<lightningcss::values::position::Position>> {
    let len = lcm(a.len(), b.len());
    (0..len).map(|i| lerp_origin(&a[i % a.len()], &b[i % b.len()], t)).collect()
}

fn mask_sizes(a: &[BackgroundSize], b: &[BackgroundSize], t: f64) -> Option<Vec<BackgroundSize>> {
    let len = lcm(a.len(), b.len());
    (0..len)
        .map(|i| match (&a[i % a.len()], &b[i % b.len()]) {
            (BackgroundSize::Explicit { width: w1, height: h1 }, BackgroundSize::Explicit { width: w2, height: h2 }) => {
                Some(BackgroundSize::Explicit { width: lpa(w1, w2, t)?, height: lpa(h1, h2, t)? })
            }
            _ => None,
        })
        .collect()
}

/// Lists blend item by item once both are repeated to their common length; `none` is discrete.
fn dasharray(a: &StrokeDasharray, b: &StrokeDasharray, t: f64) -> Option<StrokeDasharray> {
    let (StrokeDasharray::Values(x), StrokeDasharray::Values(y)) = (a, b) else { return None };
    let len = lcm(x.len(), y.len());
    let items = (0..len).map(|i| lerp_lp(&x[i % x.len()], &y[i % y.len()], t)).collect::<Option<Vec<_>>>()?;
    Some(StrokeDasharray::Values(items))
}

fn lcm(a: usize, b: usize) -> usize {
    let gcd = |mut a: usize, mut b: usize| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    a / gcd(a, b) * b
}

fn clip(a: &ClipPath<'static>, b: &ClipPath<'static>, t: f64) -> Option<ClipPath<'static>> {
    lerp_clip(a, b, t)
}

#[cfg(test)]
mod tests {
    use crate::css::parse_keyframes_body;
    use crate::easing::Easing;
    use crate::effect::{Effect, NoContext};
    use crate::timing::Timing;

    fn sample(from: &str, to: &str, prop: &str, p: f64) -> Vec<(String, String)> {
        let body = format!("from {{ {prop}: {from} }} to {{ {prop}: {to} }}");
        let mut e = Effect::new(None, &parse_keyframes_body(&body), Timing::default(), Easing::Linear).unwrap();
        let mut out = Vec::new();
        e.sample(p, &NoContext, &mut out);
        out.into_iter().map(|(n, v)| (n, v.css())).collect()
    }

    fn at(prop: &str, from: &str, to: &str, p: f64) -> String {
        let out = sample(from, to, prop, p);
        assert_eq!(out.len(), 1, "{prop}: {from} to {to}: {out:?}");
        out[0].1.clone()
    }

    #[test]
    fn lengths_blend_per_unit_and_mix_into_calc() {
        assert_eq!(at("width", "10px", "30px", 0.25), "15px");
        assert_eq!(at("width", "10px", "50%", 0.5), "calc(25% + 5px)");
        assert_eq!(at("width", "1em", "3em", 0.5), "2em");
        assert_eq!(at("margin-left", "0", "100px", 0.5), "50px");
        assert_eq!(at("left", "auto", "100px", 0.25), "auto");
        assert_eq!(at("left", "auto", "100px", 0.75), "100px");
        assert_eq!(at("padding-top", "calc(10% + 4px)", "calc(30% + 8px)", 0.5), "calc(20% + 6px)");
        assert_eq!(at("row-gap", "10px", "20px", 0.5), "15px");
    }

    #[test]
    fn shorthands_animate_their_longhands() {
        let out = sample("0 10px", "20px 30px", "padding", 0.5);
        let get = |n: &str| out.iter().find(|(k, _)| k == n).map(|(_, v)| v.as_str());
        assert_eq!(out.len(), 4);
        assert_eq!(get("padding-top"), Some("10px"));
        assert_eq!(get("padding-right"), Some("20px"));
        assert_eq!(get("padding-bottom"), Some("10px"));
        assert_eq!(get("padding-left"), Some("20px"));
        assert_eq!(sample("0", "8px", "border-radius", 0.5).len(), 4);
    }

    #[test]
    fn numbers_integers_and_weights() {
        assert_eq!(at("stop-color", "#000000", "#ffffff", 0.5), "gray");
        assert_eq!(at("stop-opacity", "0", "100%", 0.25), "0.25");
        assert_eq!(at("fill-opacity", "0", "1", 0.25), "0.25");
        assert_eq!(at("opacity", "0", "1", 0.25), "0.25");
        assert_eq!(at("opacity", "0", "100%", 0.5), "0.5");
        assert_eq!(at("flex-grow", "1", "3", 0.5), "2");
        assert_eq!(at("z-index", "0", "5", 0.5), "3");
        assert_eq!(at("font-weight", "100", "900", 0.5), "500");
        assert_eq!(at("font-weight", "normal", "bold", 0.5), "550");
        assert_eq!(at("letter-spacing", "-0.02em", "0.02em", 0.5), "0");
        assert_eq!(at("line-height", "1", "2", 0.5), "1.5");
        assert_eq!(at("border-top-width", "thin", "5px", 0.5), "3px");
    }

    #[test]
    fn colours_premultiply_in_srgb_for_legacy_syntax() {
        assert_eq!(at("color", "#000", "#fff", 0.5), "gray");
        assert_eq!(at("color", "rgba(255, 0, 0, 0)", "#0000ff", 0.5), "#0000ff80");
        assert_eq!(at("background-color", "hsl(0 100% 50%)", "hsl(240 100% 50%)", 0.5), "purple");
        assert_eq!(at("color", "red", "transparent", 0.5), "#ff000080");
    }

    #[test]
    fn colours_in_a_modern_space_blend_in_it() {
        let mid = at("color", "oklch(0.5 0.2 350)", "oklch(0.5 0.2 10)", 0.5);
        let reference = at("color", "oklch(0.5 0.2 0)", "oklch(0.5 0.2 0)", 0.5);
        assert_eq!(mid, reference, "the hue takes the short way round 360");
        let lab = at("color", "oklab(0.4 0.1 0.1)", "oklab(0.6 -0.1 0.1)", 0.5);
        assert_eq!(lab, at("color", "oklab(0.5 0 0.1)", "oklab(0.5 0 0.1)", 0.5));
    }

    #[test]
    fn transform_lists() {
        assert_eq!(at("transform", "translateX(10px)", "translateX(20px) rotate(90deg)", 0.5), "translate(15px) rotate(45deg)");
        assert_eq!(at("transform", "none", "translateX(20px) rotate(90deg)", 1.0), "translate(20px) rotate(90deg)");
        assert_eq!(at("transform", "scale(1)", "scale(3, 2)", 0.5), "scale(2, 1.5)");
        assert_eq!(at("transform", "translate(0, 0)", "translate(100%, 50px)", 0.5), "translate(50%, 25px)");
    }

    fn matrix3d_numbers(css: &str) -> Vec<f64> {
        assert!(css.starts_with("matrix3d("), "{css}");
        css.trim_start_matches("matrix3d(").trim_end_matches(')').split(", ").map(|n| n.parse().unwrap()).collect()
    }

    #[test]
    fn transform_lists_with_3d_functions_blend_as_a_3d_matrix() {
        let (s, c) = (std::f64::consts::FRAC_PI_4.sin() * 1.5, std::f64::consts::FRAC_PI_4.cos() * 1.5);
        let mid = matrix3d_numbers(&at("transform", "translate(0, 0) rotateY(0deg)", "rotateY(90deg) scale(2)", 0.5));
        let (z, w) = (s / 1.5, c / 1.5);
        let want = [c, 0.0, -s, 0.0, 0.0, 1.5, 0.0, 0.0, z, 0.0, w, 0.0, 0.0, 0.0, 0.0, 1.0];
        for (got, want) in mid.iter().zip(want) {
            assert!((got - want).abs() < 1e-3, "{mid:?}");
        }
        let from = "perspective(900px) translate(-110px, 60px) scale(2.2) rotateX(10deg) rotateY(14deg) rotateZ(-9deg)";
        let to = "translate(40px, 20px) scale(1.5) rotateZ(-5deg)";
        let start = matrix3d_numbers(&at("transform", from, to, 0.0));
        let end = matrix3d_numbers(&at("transform", from, to, 1.0));
        assert!((start[0] - 2.2 * 14f64.to_radians().cos() * (-9f64).to_radians().cos()).abs() < 1e-2, "{start:?}");
        assert!(end[11].abs() < 1e-6 && (end[12] - 40.0).abs() < 1e-3 && (end[13] - 20.0).abs() < 1e-3, "{end:?}");
    }

    #[test]
    fn transform_lists_of_other_shapes_blend_as_a_matrix() {
        let m = at("transform", "translateX(100px)", "rotate(90deg)", 0.5);
        assert!(m.starts_with("matrix("), "{m}");
        let end = at("transform", "translateX(100px)", "rotate(90deg)", 1.0);
        assert!(end.starts_with("matrix(-4.37114e-8, 1, -1, -4.37114e-8, 0, 0"), "{end}");
        let start = at("transform", "translateX(100px)", "rotate(90deg)", 0.0);
        assert_eq!(start, "matrix(1, 0, 0, 1, 100, 0)");
        let short = at("transform", "rotate(350deg)", "scale(2) rotate(10deg)", 0.5);
        let numbers: Vec<f64> = short.trim_start_matches("matrix(").trim_end_matches(')').split(", ").map(|n| n.parse().unwrap()).collect();
        for (got, want) in numbers.iter().zip([1.5, 0.0, 0.0, 1.5, 0.0, 0.0]) {
            assert!((got - want).abs() < 1e-3, "{short}");
        }
    }

    #[test]
    fn individual_transform_properties() {
        assert_eq!(at("translate", "0 0", "calc(1920px * 0.05) 10%", 0.5), "48px 5%");
        assert_eq!(at("scale", "1", "2", 0.5), "1.5");
        assert_eq!(at("scale", "none", "2 4", 0.5), "1.5 2.5");
        assert_eq!(at("rotate", "0deg", "0.5turn", 0.5), "90deg");
        assert_eq!(at("rotate", "none", "90deg", 0.5), "45deg");
        assert_eq!(at("transform-origin", "left top", "100% 50%", 0.5), "50% 25%");
    }

    #[test]
    fn filters_and_shadows() {
        assert_eq!(at("filter", "blur(10px)", "blur(0px)", 0.3), "blur(7px)");
        assert_eq!(at("filter", "none", "blur(10px)", 0.5), "blur(5px)");
        assert_eq!(at("filter", "blur(4px)", "blur(0) brightness(2)", 0.5), "blur(2px) brightness(1.5)");
        assert_eq!(at("filter", "blur(4px)", "brightness(2)", 0.5), "brightness(2)");
        assert_eq!(at("box-shadow", "none", "0 10px 20px #000", 0.5), "0 5px 10px #00000080");
        assert_eq!(at("box-shadow", "0 0 0 #fff", "0 10px 20px 4px #000", 0.5), "0 5px 10px 2px gray");
        assert_eq!(at("box-shadow", "inset 0 0 4px #000", "0 0 8px #000", 0.25), "inset 0 0 4px #000");
        assert_eq!(at("box-shadow", "inset 0 0 4px #000", "0 0 8px #000", 0.75), "0 0 8px #000");
    }

    #[test]
    fn clip_paths() {
        assert_eq!(at("clip-path", "inset(0 100% 0 0)", "inset(0 0% 0 0)", 0.25), "inset(0 75% 0 0)");
        assert_eq!(at("clip-path", "inset(10px round 4px)", "inset(20px round 8px)", 0.5), "inset(15px round 6px)");
        assert_eq!(at("clip-path", "circle(0% at 50% 50%)", "circle(100% at 50% 50%)", 0.5), "circle(50%)");
        assert_eq!(at("clip-path", "inset(0)", "circle(50%)", 0.25), "inset(0)");
    }

    #[test]
    fn two_different_path_clips_are_refused_between_the_keys() {
        let (a, b) = ("path(\"M0 0h9v9z\")", "path(\"M0 0h5v5z\")");
        ve_dom::diag::take();
        assert_eq!(at("clip-path", a, a, 0.25), a);
        assert!(ve_dom::diag::take().is_empty());
        at("clip-path", a, b, 0.25);
        assert_eq!(ve_dom::diag::take().iter().map(|u| u.property.as_str()).collect::<Vec<_>>(), ["clip-path"]);
    }

    #[test]
    fn discrete_properties_flip_at_the_midpoint() {
        assert_eq!(at("display", "block", "none", 0.49), "block");
        assert_eq!(at("display", "block", "none", 0.5), "block");
        assert_eq!(at("display", "block", "none", 1.0), "none");
        assert_eq!(at("visibility", "hidden", "visible", 0.0), "hidden");
        assert_eq!(at("visibility", "hidden", "visible", 0.01), "visible");
        assert_eq!(at("visibility", "visible", "hidden", 0.99), "visible");
        assert_eq!(at("visibility", "visible", "hidden", 1.0), "hidden");
        assert_eq!(at("text-align", "left", "right", 0.4), "left");
        assert_eq!(at("font-weight", "bolder", "900", 0.6), "900");
    }

    #[test]
    fn what_the_engine_cannot_hold_is_recorded_not_defaulted() {
        let _ = ve_dom::diag::take_problems();
        assert!(sample("0px", "10px", "offset-distance", 0.5).is_empty());
        assert_eq!(sample("wide", "10px", "width", 0.5), vec![("width".to_string(), "10px".to_string())]);
        assert_eq!(sample("block", "revert", "display", 0.5), vec![("display".to_string(), "block".to_string())]);
        let problems = ve_dom::diag::take_problems().join("\n");
        for want in ["offset-distance", "wide", "revert"] {
            assert!(problems.contains(want), "{want} missing in {problems}");
        }
    }

    #[test]
    fn font_variation_settings_blend_axis_by_axis_when_the_axes_match() {
        assert_eq!(at("font-variation-settings", "\"wght\" 100, \"wdth\" 50", "\"wght\" 900, \"wdth\" 150", 0.25), "\"wght\" 300, \"wdth\" 75");
        assert_eq!(at("font-variation-settings", "\"wght\" 100", "\"wdth\" 150", 0.4), "\"wght\" 100");
        assert_eq!(at("font-variation-settings", "\"wght\" 100", "\"wdth\" 150", 0.6), "\"wdth\" 150");
    }

    #[test]
    fn dashes_and_text_spacing_blend() {
        assert_eq!(at("stroke-dashoffset", "1", "0", 0.25), "0.75px");
        assert_eq!(at("stroke-dashoffset", "300px", "0px", 0.5), "150px");
        assert_eq!(at("stroke-dasharray", "10 20", "20 40", 0.5), "15 30");
        assert_eq!(at("stroke-dasharray", "10", "20 40", 0.5), "15 25");
        assert_eq!(at("stroke-dasharray", "none", "20 40", 0.25), "none");
        assert_eq!(at("word-spacing", "0px", "10px", 0.5), "5px");
        assert_eq!(at("font-stretch", "75%", "125%", 0.5), "100%");
        assert_eq!(at("vertical-align", "0px", "10px", 0.5), "5px");
        assert_eq!(at("text-decoration-color", "#000", "#fff", 0.5), "gray");
    }

    #[test]
    fn camel_case_names() {
        assert_eq!(super::camel_to_kebab("letterSpacing"), "letter-spacing");
        assert_eq!(super::camel_to_kebab("backgroundColor"), "background-color");
        assert_eq!(super::camel_to_kebab("--x"), "--x");
    }
}
