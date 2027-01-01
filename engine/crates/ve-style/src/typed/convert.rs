//! lightningcss typed longhand to a field of `ComputedStyle`. The only `_ =>` arm of this module is the fallback of
//! `apply_css`, whose match is over lightningcss's property enum (hundreds of variants): it is the "not supported" path.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::ColorFunction;
use lightningcss::printer::PrinterOptions;
use lightningcss::properties::Property as P;
use lightningcss::properties::effects::{Filter, FilterList};
use lightningcss::properties::font::{
    FontFamily, FontSize, FontStretch, FontStretchKeyword, FontWeight, LineHeight as CssLineHeight, VerticalAlign as CssVerticalAlign, VerticalAlignKeyword,
};
use lightningcss::properties::list::{CounterStyle, ListStyleType as CssListStyleType, PredefinedCounterStyle};
use lightningcss::properties::masking::ClipPath as CssClipPath;
use lightningcss::properties::position::ZIndex;
use lightningcss::properties::size::{MaxSize, Size as CssSize};
use lightningcss::properties::svg::{SVGPaint, StrokeDasharray};
use lightningcss::properties::text::TextDecorationLine as CssDecorationLine;
use lightningcss::properties::transform::{Rotate, Scale, Transform, Translate};
use lightningcss::traits::{Parse, ToCss};
use lightningcss::values::angle::Angle;
use lightningcss::values::color::CssColor;
use lightningcss::values::length::Length;
use lightningcss::values::length::LengthPercentage as CssLp;
use lightningcss::values::length::LengthPercentageOrAuto as CssLpa;
use lightningcss::values::percentage::NumberOrPercentage;
use lightningcss::values::time::Time;
use lightningcss::vendor_prefix::VendorPrefix;

use super::length::{resolve_length, resolve_lp};
use super::registry::ComputedStyle;
use super::types::*;
use crate::{LengthCtx, Rgba};

type Res<T> = Result<T, String>;

/// What the conversion needs besides the value: units, the parent's `color` (for `color: currentcolor`) and weight.
pub(crate) struct Cx {
    pub len: LengthCtx,
    pub parent_color: Rgba,
    pub parent_weight: f32,
}

/// A parsed declaration: lightningcss's typed longhand, or one of the few keywords lightningcss has no type for.
#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
pub(crate) enum Decl {
    Css(P<'static>),
    Isolation(Isolation),
    PointerEvents(PointerEvents),
    TransformStyle(TransformStyle),
    ObjectFit(ObjectFit),
    ImageRendering(ImageRendering),
    ObjectPosition(lightningcss::values::position::Position),
    TransformOrigin3d(lightningcss::values::position::Position, lightningcss::values::length::Length),
    Numeric(NumericFeatures),
    Variations(Vec<FontVariation>),
    UnderlineOffset(Option<CssLp>),
    StrokeWidth(lightningcss::values::length::Length),
    OutlineOffset(lightningcss::values::length::Length),
    StrokeColor(CssColor),
    StopColor(CssColor),
    StopOpacity(f32),
    PaintOrder(PaintOrder),
    TextFillColor(CssColor),
    Ligatures(Ligatures),
    Features(Vec<FontFeature>),
    Quotes(Quotes),
    Content(Content),
    Timing(Vec<TimingFunction>),
    WhiteSpaceCollapse(WhiteSpaceCollapse),
    TextWrapMode(TextWrapMode),
    TextWrapStyle(TextWrapStyle),
    Contain(Containment),
    WillChange(Vec<String>),
    TextAnchor(TextAnchor),
    DominantBaseline(DominantBaseline),
    ClipPath(String),
    Inert,
}

fn text<T: ToCss>(v: &T) -> Res<String> {
    v.to_css_string(PrinterOptions::default()).map_err(|e| e.to_string())
}

fn key<T: ToCss, E>(v: &T, from: fn(&str) -> Option<E>, what: &str) -> Res<E> {
    let t = text(v)?;
    from(&t).ok_or_else(|| format!("{what} `{t}` is not supported"))
}

fn color(c: &CssColor) -> Res<ColorValue> {
    if matches!(c, CssColor::CurrentColor) {
        return Ok(ColorValue::Current);
    }
    crate::value::to_rgba(c).map(ColorValue::Rgba).ok_or_else(|| format!("colour `{}` cannot be converted to sRGB", text(c).unwrap_or_default()))
}

fn lpa(v: &CssLpa, c: LengthCtx) -> Res<LengthPercentageAuto> {
    match v {
        CssLpa::Auto => Ok(LengthPercentageAuto::Auto),
        CssLpa::LengthPercentage(lp) => Ok(LengthPercentageAuto::Lp(resolve_lp(lp, c)?)),
    }
}

fn padding(v: &CssLpa, c: LengthCtx) -> Res<LengthPercentage> {
    match lpa(v, c)? {
        LengthPercentageAuto::Auto => Err("padding cannot be auto".into()),
        LengthPercentageAuto::Lp(lp) => Ok(lp),
    }
}

fn size(v: &CssSize, c: LengthCtx) -> Res<Size> {
    Ok(match v {
        CssSize::Auto => Size::Auto,
        CssSize::LengthPercentage(lp) => Size::Lp(resolve_lp(lp, c)?),
        CssSize::MinContent(_) => Size::MinContent,
        CssSize::MaxContent(_) => Size::MaxContent,
        CssSize::FitContent(_) => Size::FitContent,
        CssSize::FitContentFunction(_) => return Err("fit-content(<length>) is not supported".into()),
        CssSize::Stretch(_) => return Err("stretch is not supported".into()),
        CssSize::Contain => return Err("contain is not supported".into()),
    })
}

fn max_size(v: &MaxSize, c: LengthCtx) -> Res<Size> {
    Ok(match v {
        MaxSize::None => Size::None,
        MaxSize::LengthPercentage(lp) => Size::Lp(resolve_lp(lp, c)?),
        MaxSize::MinContent(_) => Size::MinContent,
        MaxSize::MaxContent(_) => Size::MaxContent,
        MaxSize::FitContent(_) => Size::FitContent,
        MaxSize::FitContentFunction(_) => return Err("fit-content(<length>) is not supported".into()),
        MaxSize::Stretch(_) => return Err("stretch is not supported".into()),
        MaxSize::Contain => return Err("contain is not supported".into()),
    })
}

fn border_width(v: &lightningcss::properties::border::BorderSideWidth, c: LengthCtx) -> Res<f32> {
    use lightningcss::properties::border::BorderSideWidth as W;
    match v {
        W::Thin => Ok(1.0),
        W::Medium => Ok(3.0),
        W::Thick => Ok(5.0),
        W::Length(l) => resolve_length(l, c),
    }
}

fn radius(v: &lightningcss::values::size::Size2D<lightningcss::values::length::LengthPercentage>, c: LengthCtx) -> Res<CornerRadius> {
    Ok(CornerRadius { x: resolve_lp(&v.0, c)?, y: resolve_lp(&v.1, c)? })
}

fn number_or_percent(v: &NumberOrPercentage) -> f32 {
    match v {
        NumberOrPercentage::Number(n) => *n,
        NumberOrPercentage::Percentage(p) => p.0,
    }
}

fn angle(a: &Angle) -> f32 {
    a.to_radians()
}

fn transform_ops(list: &[Transform], c: LengthCtx) -> Res<Vec<TransformOp>> {
    let zero = LengthPercentage::ZERO;
    let mut out = Vec::with_capacity(list.len());
    for t in list {
        out.push(match t {
            Transform::Translate(x, y) => TransformOp::Translate { x: resolve_lp(x, c)?, y: resolve_lp(y, c)? },
            Transform::TranslateX(x) => TransformOp::Translate { x: resolve_lp(x, c)?, y: zero },
            Transform::TranslateY(y) => TransformOp::Translate { x: zero, y: resolve_lp(y, c)? },
            Transform::TranslateZ(z) => TransformOp::Translate3d { x: zero, y: zero, z: resolve_length(z, c)? },
            Transform::Translate3d(x, y, z) => TransformOp::Translate3d { x: resolve_lp(x, c)?, y: resolve_lp(y, c)?, z: resolve_length(z, c)? },
            Transform::Scale(x, y) => TransformOp::Scale { x: number_or_percent(x), y: number_or_percent(y) },
            Transform::ScaleX(x) => TransformOp::Scale { x: number_or_percent(x), y: 1.0 },
            Transform::ScaleY(y) => TransformOp::Scale { x: 1.0, y: number_or_percent(y) },
            Transform::ScaleZ(z) => TransformOp::Scale3d { x: 1.0, y: 1.0, z: number_or_percent(z) },
            Transform::Scale3d(x, y, z) => TransformOp::Scale3d { x: number_or_percent(x), y: number_or_percent(y), z: number_or_percent(z) },
            Transform::Rotate(a) | Transform::RotateZ(a) => TransformOp::Rotate(angle(a)),
            Transform::RotateX(a) => TransformOp::Rotate3d { x: 1.0, y: 0.0, z: 0.0, angle: angle(a) },
            Transform::RotateY(a) => TransformOp::Rotate3d { x: 0.0, y: 1.0, z: 0.0, angle: angle(a) },
            Transform::Rotate3d(x, y, z, a) => TransformOp::Rotate3d { x: *x, y: *y, z: *z, angle: angle(a) },
            Transform::Skew(x, y) => TransformOp::Skew { x: angle(x), y: angle(y) },
            Transform::SkewX(x) => TransformOp::Skew { x: angle(x), y: 0.0 },
            Transform::SkewY(y) => TransformOp::Skew { x: 0.0, y: angle(y) },
            Transform::Perspective(d) => TransformOp::Perspective(resolve_length(d, c)?),
            Transform::Matrix(m) => TransformOp::Matrix { a: m.a, b: m.b, c: m.c, d: m.d, e: m.e, f: m.f },
            Transform::Matrix3d(m) => {
                TransformOp::Matrix3d([m.m11, m.m12, m.m13, m.m14, m.m21, m.m22, m.m23, m.m24, m.m31, m.m32, m.m33, m.m34, m.m41, m.m42, m.m43, m.m44])
            }
        });
    }
    Ok(out)
}

pub(crate) fn origin_component<S: ToCss>(v: &lightningcss::values::position::PositionComponent<S>, c: LengthCtx) -> Res<LengthPercentage> {
    use lightningcss::values::position::PositionComponent as C;
    match v {
        C::Center => Ok(LengthPercentage::percent(50.0)),
        C::Length(lp) => resolve_lp(lp, c),
        C::Side { side, offset } => {
            let offset = match offset {
                Some(o) => resolve_lp(o, c)?,
                None => LengthPercentage::ZERO,
            };
            match text(side)?.as_str() {
                "left" | "top" => Ok(offset),
                "right" | "bottom" => Ok(LengthPercentage::percent(100.0).add(offset, -1.0)),
                other => Err(format!("position keyword `{other}` is not supported")),
            }
        }
    }
}

fn size_side(v: &CssLpa, c: LengthCtx) -> Res<SizeSide> {
    Ok(match lpa(v, c)? {
        LengthPercentageAuto::Auto => SizeSide::Auto,
        LengthPercentageAuto::Lp(lp) => SizeSide::Lp(lp),
    })
}

fn background_size(v: &lightningcss::properties::background::BackgroundSize, c: LengthCtx) -> Res<BackgroundSize> {
    use lightningcss::properties::background::BackgroundSize as B;
    Ok(match v {
        B::Cover => BackgroundSize::Cover,
        B::Contain => BackgroundSize::Contain,
        B::Explicit { width, height } => BackgroundSize::Explicit(size_side(width, c)?, size_side(height, c)?),
    })
}

fn repeat_axis(v: &lightningcss::properties::background::BackgroundRepeatKeyword) -> Res<RepeatAxis> {
    use lightningcss::properties::background::BackgroundRepeatKeyword as K;
    Ok(match v {
        K::Repeat => RepeatAxis::Repeat,
        K::NoRepeat => RepeatAxis::NoRepeat,
        K::Round => RepeatAxis::Round,
        K::Space => return Err("background-repeat: space is not supported".into()),
    })
}

fn background_repeat(v: &lightningcss::properties::background::BackgroundRepeat) -> Res<BackgroundRepeat> {
    Ok(BackgroundRepeat { x: repeat_axis(&v.x)?, y: repeat_axis(&v.y)? })
}

fn filters(list: &FilterList<'static>, c: LengthCtx) -> Res<Vec<FilterOp>> {
    let FilterList::Filters(items) = list else { return Ok(Vec::new()) };
    let mut out = Vec::new();
    for f in items {
        out.push(match f {
            Filter::Blur(l) => FilterOp::Blur(resolve_length(l, c)?),
            Filter::DropShadow(d) => FilterOp::DropShadow {
                dx: resolve_length(&d.x_offset, c)?,
                dy: resolve_length(&d.y_offset, c)?,
                blur: resolve_length(&d.blur, c)?,
                color: color(&d.color)?,
            },
            Filter::Brightness(v) => color_function(ColorFunction::Brightness, v)?,
            Filter::Contrast(v) => color_function(ColorFunction::Contrast, v)?,
            Filter::Grayscale(v) => color_function(ColorFunction::Grayscale, v)?,
            Filter::Invert(v) => color_function(ColorFunction::Invert, v)?,
            Filter::Opacity(v) => color_function(ColorFunction::Opacity, v)?,
            Filter::Saturate(v) => color_function(ColorFunction::Saturate, v)?,
            Filter::Sepia(v) => color_function(ColorFunction::Sepia, v)?,
            Filter::HueRotate(a) => FilterOp::Color { function: ColorFunction::HueRotate, amount: a.to_degrees() },
            Filter::Url(u) => {
                let url = u.url.to_string();
                let Some(id) = url.strip_prefix('#') else { return Err("filter url() of a file is not supported (use `url(#id)` of an svg filter)".into()) };
                FilterOp::Url(id.to_string())
            }
        });
    }
    Ok(out)
}

fn backdrop_filters(list: &FilterList<'static>, c: LengthCtx) -> Res<Vec<FilterOp>> {
    let ops = filters(list, c)?;
    if ops.iter().any(|f| matches!(f, FilterOp::DropShadow { .. } | FilterOp::Url(_))) {
        return Err("backdrop-filter draws blur and colour functions only".into());
    }
    Ok(ops)
}

fn color_function(function: ColorFunction, v: &NumberOrPercentage) -> Res<FilterOp> {
    let amount = match v {
        NumberOrPercentage::Number(n) => *n,
        NumberOrPercentage::Percentage(p) => p.0,
    };
    if amount < 0.0 {
        return Err(format!("filter {}() of a negative amount is not valid css", function.name()));
    }
    Ok(FilterOp::Color { function, amount })
}

fn paint(v: &SVGPaint<'static>) -> Res<Paint> {
    Ok(match v {
        SVGPaint::None => Paint::None,
        SVGPaint::Color(c) => Paint::Color(color(c)?),
        SVGPaint::Url { url, fallback } => {
            if fallback.is_some() {
                return Err("paint fallback is not supported".into());
            }
            Paint::Url(url.url.to_string())
        }
        SVGPaint::ContextFill | SVGPaint::ContextStroke => return Err("context-fill and context-stroke are not supported".into()),
    })
}

fn font_size(v: &FontSize, c: LengthCtx) -> Res<f32> {
    let parent = c.font_size;
    match v {
        FontSize::Length(lp) => {
            let lp = resolve_lp(lp, c)?;
            Ok(lp.px + lp.percent / 100.0 * parent)
        }
        FontSize::Absolute(a) => match text(a)?.as_str() {
            "xx-small" => Ok(9.0),
            "x-small" => Ok(10.0),
            "small" => Ok(13.0),
            "medium" => Ok(16.0),
            "large" => Ok(18.0),
            "x-large" => Ok(24.0),
            "xx-large" => Ok(32.0),
            other => Err(format!("font-size `{other}` is not supported")),
        },
        FontSize::Relative(r) => match text(r)?.as_str() {
            "larger" => Ok(parent * 1.2),
            "smaller" => Ok(parent / 1.2),
            other => Err(format!("font-size `{other}` is not supported")),
        },
    }
}

fn font_weight(v: &FontWeight, parent: f32) -> Res<f32> {
    use lightningcss::properties::font::AbsoluteFontWeight as A;
    Ok(match v {
        FontWeight::Absolute(A::Weight(n)) => *n,
        FontWeight::Absolute(A::Normal) => 400.0,
        FontWeight::Absolute(A::Bold) => 700.0,
        FontWeight::Bolder => {
            if parent < 350.0 {
                400.0
            } else if parent < 550.0 {
                700.0
            } else {
                900.0
            }
        }
        FontWeight::Lighter => {
            if parent < 550.0 {
                100.0
            } else if parent < 750.0 {
                400.0
            } else {
                700.0
            }
        }
    })
}

fn family_names(v: &[FontFamily<'static>]) -> Res<Vec<String>> {
    v.iter()
        .map(|f| {
            let t = match f {
                FontFamily::Generic(g) => text(g)?,
                FontFamily::FamilyName(n) => text(n)?,
            };
            Ok(t.trim_matches(['"', '\'']).to_string())
        })
        .collect()
}

fn time_ms(t: &Time) -> f32 {
    t.to_ms()
}

#[allow(clippy::wildcard_enum_match_arm, reason = "the fallback arm is the Unsupported path")]
fn list_style_type(v: &CssListStyleType) -> Res<ListStyleType> {
    use PredefinedCounterStyle as P;
    Ok(match v {
        CssListStyleType::None => ListStyleType::None,
        CssListStyleType::String(s) if s.contains(['\n', '\r']) => return Err("list-style-type with a line break is not supported".into()),
        CssListStyleType::String(s) => ListStyleType::Text(s.to_string()),
        CssListStyleType::CounterStyle(CounterStyle::Predefined(style)) => match style {
            P::Disc => ListStyleType::Disc,
            P::Circle => ListStyleType::Circle,
            P::Square => ListStyleType::Square,
            P::Decimal => ListStyleType::Decimal,
            P::DecimalLeadingZero => ListStyleType::DecimalLeadingZero,
            P::LowerAlpha => ListStyleType::LowerAlpha,
            P::LowerLatin => ListStyleType::LowerLatin,
            P::UpperAlpha => ListStyleType::UpperAlpha,
            P::UpperLatin => ListStyleType::UpperLatin,
            P::LowerRoman => ListStyleType::LowerRoman,
            P::UpperRoman => ListStyleType::UpperRoman,
            _ => return Err(format!("list-style-type `{}` is not supported", text(v)?)),
        },
        CssListStyleType::CounterStyle(_) => return Err(format!("list-style-type `{}` is not supported", text(v)?)),
    })
}

fn require_initial<T: ToCss>(name: &str, items: &[T], initial: &str) -> Res<()> {
    for i in items {
        let t = text(i)?;
        if t != initial {
            return Err(format!("{name} `{t}` is not supported (only the initial value `{initial}`)"));
        }
    }
    Ok(())
}

/// `font-variation-settings`: `normal`, or a list of a quoted four-letter axis tag and a number. A tag given twice keeps its
/// first place and its last value.
pub fn font_variations(text: &str) -> Res<Vec<FontVariation>> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("normal") {
        return Ok(Vec::new());
    }
    let bad = || format!("font-variation-settings `{text}` is not supported");
    let mut out: Vec<FontVariation> = Vec::new();
    for item in text.split(',') {
        let item = item.trim();
        let quote = item.chars().next().filter(|c| *c == '"' || *c == '\'').ok_or_else(bad)?;
        let end = item[1..].find(quote).ok_or_else(bad)? + 1;
        let tag: [u8; 4] = item.as_bytes()[1..end].try_into().map_err(|_| bad())?;
        if !tag.iter().all(|b| (0x20..=0x7e).contains(b)) {
            return Err(bad());
        }
        let value: f32 = item[end + 1..].trim().parse().map_err(|_| bad())?;
        if !value.is_finite() {
            return Err(bad());
        }
        match out.iter_mut().find(|v| v.tag == tag) {
            Some(v) => v.value = value,
            None => out.push(FontVariation { tag, value }),
        }
    }
    Ok(out)
}

fn numeric_features(t: &str) -> Res<NumericFeatures> {
    let mut f = NumericFeatures::default();
    for w in t.split_whitespace() {
        match w {
            "normal" => {}
            "tabular-nums" => f.tabular = true,
            "proportional-nums" => f.proportional = true,
            "lining-nums" => f.lining = true,
            "oldstyle-nums" => f.oldstyle = true,
            "slashed-zero" => f.slashed_zero = true,
            other => return Err(format!("font-variant-numeric `{other}` is not supported")),
        }
    }
    Ok(f)
}

/// The words of a value split on spaces outside parentheses.
fn ligatures(v: &str) -> Res<Ligatures> {
    let refused = || format!("font-variant-ligatures `{v}` is not supported");
    let mut l = Ligatures::default();
    match v {
        "normal" => return Ok(l),
        "none" => return Ok(Ligatures { common: Some(false), discretionary: Some(false), historical: Some(false), contextual: Some(false) }),
        _ => {}
    }
    for w in v.split_ascii_whitespace() {
        let (kind, on) = match w {
            "common-ligatures" => (&mut l.common, true),
            "no-common-ligatures" => (&mut l.common, false),
            "discretionary-ligatures" => (&mut l.discretionary, true),
            "no-discretionary-ligatures" => (&mut l.discretionary, false),
            "historical-ligatures" => (&mut l.historical, true),
            "no-historical-ligatures" => (&mut l.historical, false),
            "contextual" => (&mut l.contextual, true),
            "no-contextual" => (&mut l.contextual, false),
            _ => return Err(refused()),
        };
        if kind.replace(on).is_some() {
            return Err(refused());
        }
    }
    if l == Ligatures::default() { Err(refused()) } else { Ok(l) }
}

fn font_features(v: &str) -> Res<Vec<FontFeature>> {
    if v.eq_ignore_ascii_case("normal") {
        return Ok(Vec::new());
    }
    let refused = || format!("font-feature-settings `{v}` is not supported");
    v.split(',')
        .map(|entry| {
            let entry = entry.trim();
            let quote = entry.chars().next().filter(|c| matches!(c, '"' | '\'')).ok_or_else(refused)?;
            let (tag, rest) = entry[1..].split_once(quote).ok_or_else(refused)?;
            let tag: [u8; 4] = tag.as_bytes().try_into().map_err(|_| refused())?;
            if !tag.iter().all(|b| b.is_ascii_alphanumeric()) {
                return Err(refused());
            }
            let value = match rest.trim().to_ascii_lowercase().as_str() {
                "" | "on" => 1,
                "off" => 0,
                n => n.parse().map_err(|_| refused())?,
            };
            Ok(FontFeature { tag, value })
        })
        .collect()
}

/// Blink reads the keywords as 1, 3 and 5 forty-eighths of an em, not as pixels.
fn stroke_width(v: &str) -> Res<Length> {
    let v = match v {
        "thin" => "0.020833333em",
        "medium" => "0.0625em",
        "thick" => "0.104166667em",
        other => other,
    };
    Length::parse_string(v).map_err(|e| format!("-webkit-text-stroke-width `{v}` is not supported ({})", e.kind))
}

/// Text only asks whether the stroke is painted under the fill; markers do not exist there.
fn paint_order(v: &str) -> Res<PaintOrder> {
    let words: Vec<&str> = v.split_ascii_whitespace().collect();
    if words == ["normal"] {
        return Ok(PaintOrder::Normal);
    }
    let known = !words.is_empty() && words.iter().enumerate().all(|(i, w)| ["fill", "stroke", "markers"].contains(w) && !words[..i].contains(w));
    if !known {
        return Err(format!("paint-order `{v}` is not supported"));
    }
    let stroke_first = words.iter().find(|w| **w != "markers") == Some(&"stroke");
    Ok(if stroke_first { PaintOrder::Stroke } else { PaintOrder::Normal })
}

/// `-webkit-text-stroke` as its width and colour longhands, a missing one at its initial value.
pub(crate) fn text_stroke(value: &str) -> Res<[(&'static str, String); 2]> {
    let lower = value.trim().to_ascii_lowercase();
    let words = top_level_words(&lower);
    let is_width = |w: &&str| stroke_width(w).is_ok();
    let widths: Vec<&str> = words.iter().copied().filter(is_width).collect();
    let colors: Vec<&str> = words.iter().copied().filter(|w| !is_width(w)).collect();
    if words.is_empty() || widths.len() > 1 || colors.len() > 1 {
        return Err(format!("-webkit-text-stroke `{lower}` is not supported"));
    }
    let pick = |v: &[&str], initial: &str| v.first().map_or(initial, |w| w).to_string();
    Ok([("-webkit-text-stroke-width", pick(&widths, "0px")), ("-webkit-text-stroke-color", pick(&colors, "currentcolor"))])
}

pub(crate) fn top_level_words(v: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (Vec::new(), 0i32, None);
    for (i, ch) in v.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if ch.is_whitespace() && depth == 0 {
            if let Some(s) = start.take() {
                out.push(&v[s..i]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        out.push(&v[s..]);
    }
    out
}

fn origin_with_z(parts: &[&str]) -> Res<Decl> {
    let xy = format!("{} {}", parts[0], parts[1]);
    let bad = |e: String| format!("transform-origin `{}` is not supported ({e})", parts.join(" "));
    let pos = lightningcss::values::position::Position::parse_string(&xy).map_err(|e| bad(e.kind.to_string()))?;
    let z = lightningcss::values::length::Length::parse_string(parts[2]).map_err(|e| bad(e.kind.to_string()))?;
    Ok(Decl::TransformOrigin3d(pos, z))
}

/// Parses the keyword properties lightningcss has no type for. `None`: `name` is not one of them.
pub(crate) fn extra(name: &str, value: &str) -> Option<Res<Decl>> {
    let v = value.trim().to_ascii_lowercase();
    let keyword = |from: fn(&str) -> Option<Decl>| from(&v).ok_or_else(|| format!("{name} `{v}` is not supported"));
    Some(match name {
        "isolation" => keyword(|t| Isolation::from_css(t).map(Decl::Isolation)),
        "pointer-events" => keyword(|t| PointerEvents::from_css(t).map(Decl::PointerEvents)),
        // lightningcss spells the keyword `preserve3d`.
        "transform-style" => keyword(|t| TransformStyle::from_css(t).map(Decl::TransformStyle)),
        // lightningcss rejects the z offset of `transform-origin`, so three components are read here.
        "transform-origin" => {
            let parts = top_level_words(&v);
            if parts.len() != 3 {
                return None;
            }
            origin_with_z(&parts)
        }
        "white-space-collapse" => keyword(|t| WhiteSpaceCollapse::from_css(t).map(Decl::WhiteSpaceCollapse)),
        "text-wrap-mode" => keyword(|t| TextWrapMode::from_css(t).map(Decl::TextWrapMode)),
        "text-wrap-style" => keyword(|t| TextWrapStyle::from_css(t).map(Decl::TextWrapStyle)),
        "contain" => containment(&v).map(Decl::Contain),
        "will-change" => Ok(Decl::WillChange(v.split(',').map(|w| w.trim().to_string()).filter(|w| w != "auto").collect())),
        "text-anchor" => keyword(|t| TextAnchor::from_css(t).map(Decl::TextAnchor)),
        "dominant-baseline" => keyword(|t| DominantBaseline::from_css(t).map(Decl::DominantBaseline)),
        "image-rendering" => keyword(|t| ImageRendering::from_css(t).map(Decl::ImageRendering)),
        "outline-offset" => lightningcss::values::length::Length::parse_string(&v)
            .map(Decl::OutlineOffset)
            .map_err(|e| format!("outline-offset `{v}` is not supported ({})", e.kind)),
        "-webkit-text-stroke-width" => stroke_width(&v).map(Decl::StrokeWidth),
        "-webkit-text-stroke-color" => CssColor::parse_string(&v).map(Decl::StrokeColor).map_err(|e| format!("{name} `{v}` is not supported ({})", e.kind)),
        "-webkit-text-fill-color" => CssColor::parse_string(&v).map(Decl::TextFillColor).map_err(|e| format!("{name} `{v}` is not supported ({})", e.kind)),
        "stop-color" => CssColor::parse_string(&v).map(Decl::StopColor).map_err(|e| format!("{name} `{v}` is not supported ({})", e.kind)),
        "stop-opacity" => {
            let number = v.strip_suffix('%').map_or_else(|| v.parse::<f32>().ok(), |p| p.parse::<f32>().ok().map(|n| n / 100.0));
            number.map(|n| Decl::StopOpacity(n.clamp(0.0, 1.0))).ok_or_else(|| format!("{name} `{v}` is not supported"))
        }
        "paint-order" => paint_order(&v).map(Decl::PaintOrder),
        "object-fit" => keyword(|t| ObjectFit::from_css(t).map(Decl::ObjectFit)),
        "object-position" => lightningcss::values::position::Position::parse_string(&v)
            .map(Decl::ObjectPosition)
            .map_err(|e| format!("object-position `{v}` is not supported ({})", e.kind)),
        "font-variant-numeric" => numeric_features(&v).map(Decl::Numeric),
        "font-variation-settings" => font_variations(value).map(Decl::Variations),
        "text-underline-offset" => match v.as_str() {
            "auto" => Ok(Decl::UnderlineOffset(None)),
            _ => CssLp::parse_string(&v)
                .map(|lp| Decl::UnderlineOffset(Some(lp)))
                .map_err(|e| format!("text-underline-offset `{v}` is not supported ({})", e.kind)),
        },
        "clip-path" => return clip_path_data(value).map(|d| d.map(Decl::ClipPath)),
        n if super::registry::INERT.contains(&n) => Ok(Decl::Inert),
        "content" => content(value.trim()).map(Decl::Content),
        "quotes" => keyword(|t| Quotes::from_css(t).map(Decl::Quotes)),
        "font-variant-ligatures" => ligatures(&v).map(Decl::Ligatures),
        // Tags are case-sensitive, so this one reads the value as written.
        "font-feature-settings" => font_features(value.trim()).map(Decl::Features),
        "font-optical-sizing" | "text-underline-position" => super::noop::untyped(name, &v).map(|()| Decl::Inert),
        _ => return None,
    })
}

/// The path data of `path([nonzero | evenodd,]? <string>)`; `None` for any other value.
fn clip_path_data(value: &str) -> Option<Res<String>> {
    use lightningcss::values::string::CSSString;
    let v = value.trim();
    let args = v.get(..5).filter(|f| f.eq_ignore_ascii_case("path(")).and_then(|_| v[5..].strip_suffix(')'))?.trim();
    let data = match args.split_once(',') {
        Some((rule, rest)) if rule.trim().eq_ignore_ascii_case("nonzero") => rest,
        Some((rule, _)) if rule.trim().eq_ignore_ascii_case("evenodd") => return Some(Err("path() with evenodd is not supported".into())),
        _ => args,
    };
    let Ok(CSSString(data)) = CSSString::parse_string(data.trim()) else {
        return Some(Err("invalid value: path() takes one string".into()));
    };
    let mut segments = svgtypes::PathParser::from(data.as_ref()).peekable();
    if segments.peek().is_none() {
        return Some(Err("invalid value: path() has no path data".into()));
    }
    Some(match segments.find_map(Result::err) {
        Some(e) => Err(format!("invalid value: path() data: {e}")),
        None => Ok(data.to_string()),
    })
}

fn containment(v: &str) -> Res<Containment> {
    let mut c = Containment::default();
    for word in v.split_whitespace() {
        match word {
            "none" => {}
            "strict" => c = Containment { size: true, inline_size: false, layout: true, style: true, paint: true },
            "content" => c = Containment { size: false, inline_size: false, layout: true, style: true, paint: true },
            "size" => c.size = true,
            "inline-size" => c.inline_size = true,
            "layout" => c.layout = true,
            "style" => c.style = true,
            "paint" => c.paint = true,
            _ => return Err(format!("contain `{v}` is not supported")),
        }
    }
    Ok(c)
}

/// `normal`, `none`, or a list of strings, `attr()` and quote marks. Text after `/` is spoken, not drawn.
#[allow(clippy::wildcard_enum_match_arm, reason = "the match is over css tokens; the fallback arm is the Unsupported path")]
fn content(value: &str) -> Res<Content> {
    let refuse = || format!("content `{value}` is not supported (strings, attr() and quote marks only)");
    let mut p = cssparser::Parser::new(value);
    let mut items = Vec::new();
    loop {
        let Ok(token) = p.next().cloned() else { break };
        match token {
            cssparser::Token::QuotedString(s) => items.push(ContentItem::Text(s.to_string())),
            cssparser::Token::Ident(word) => match word.to_ascii_lowercase().as_str() {
                "normal" if items.is_empty() && p.is_exhausted() => return Ok(Content::Normal),
                "none" if items.is_empty() && p.is_exhausted() => return Ok(Content::None),
                word => items.push(ContentItem::Quote(QuoteMark::from_css(word).ok_or_else(refuse)?)),
            },
            cssparser::Token::Delim('/') => break,
            cssparser::Token::Function(f) if f.eq_ignore_ascii_case("attr") => {
                let (name, fallback) = p
                    .parse_nested_block(|p| {
                        let name = p.expect_ident()?.to_string();
                        let fallback = if p.try_parse(|p| p.expect_comma()).is_ok() { p.expect_string()?.to_string() } else { String::new() };
                        Ok::<_, cssparser::ParseError<()>>((name, fallback))
                    })
                    .map_err(|_| refuse())?;
                items.push(ContentItem::Attr(name, fallback));
            }
            _ => return Err(refuse()),
        }
    }
    if items.is_empty() { Err(refuse()) } else { Ok(Content::Items(items)) }
}

pub(crate) fn apply(style: &mut ComputedStyle, d: &Decl, cx: &Cx) -> Res<()> {
    match d {
        Decl::Css(p) => apply_css(style, p, cx),
        Decl::WhiteSpaceCollapse(v) => {
            style.white_space_collapse = *v;
            Ok(())
        }
        Decl::TextWrapMode(v) => {
            style.text_wrap_mode = *v;
            Ok(())
        }
        Decl::TextWrapStyle(v) => {
            style.text_wrap_style = *v;
            Ok(())
        }
        Decl::Contain(v) => {
            style.contain = *v;
            Ok(())
        }
        Decl::WillChange(v) => {
            style.will_change.clone_from(v);
            Ok(())
        }
        Decl::TextAnchor(v) => {
            style.text_anchor = *v;
            Ok(())
        }
        Decl::DominantBaseline(v) => {
            style.dominant_baseline = *v;
            Ok(())
        }
        Decl::Timing(v) => {
            style.animation_timing_function = v.clone();
            Ok(())
        }
        Decl::Isolation(v) => {
            style.isolation = *v;
            Ok(())
        }
        Decl::PointerEvents(v) => {
            style.pointer_events = *v;
            Ok(())
        }
        Decl::TransformStyle(v) => {
            style.transform_style = *v;
            Ok(())
        }
        Decl::TransformOrigin3d(xy, z) => {
            style.transform_origin = Origin { x: origin_component(&xy.x, cx.len)?, y: origin_component(&xy.y, cx.len)?, z: resolve_length(z, cx.len)? };
            Ok(())
        }
        Decl::ImageRendering(v) => {
            style.image_rendering = *v;
            Ok(())
        }
        Decl::ObjectFit(v) => {
            style.object_fit = *v;
            Ok(())
        }
        Decl::ObjectPosition(v) => {
            style.object_position = Offset2 { x: origin_component(&v.x, cx.len)?, y: origin_component(&v.y, cx.len)? };
            Ok(())
        }
        Decl::Variations(v) => {
            style.font_variation_settings = v.clone();
            Ok(())
        }
        Decl::Numeric(v) => {
            style.font_variant_numeric = *v;
            Ok(())
        }
        Decl::UnderlineOffset(v) => {
            s_offset(style, v, cx)?;
            Ok(())
        }
        Decl::OutlineOffset(v) => {
            style.outline_offset = resolve_length(v, cx.len)?;
            Ok(())
        }
        Decl::StrokeWidth(v) => {
            style.text_stroke_width = resolve_length(v, cx.len)?.max(0.0);
            Ok(())
        }
        Decl::StrokeColor(v) => {
            style.text_stroke_color = color(v)?;
            Ok(())
        }
        Decl::StopColor(v) => {
            style.stop_color = color(v)?;
            Ok(())
        }
        Decl::StopOpacity(v) => {
            style.stop_opacity = *v;
            Ok(())
        }
        Decl::PaintOrder(v) => {
            style.paint_order = *v;
            Ok(())
        }
        Decl::TextFillColor(v) => {
            style.text_fill_color = color(v)?;
            Ok(())
        }
        Decl::Ligatures(v) => {
            style.font_variant_ligatures = *v;
            Ok(())
        }
        Decl::Features(v) => {
            style.font_feature_settings = v.clone();
            Ok(())
        }
        Decl::Content(v) => {
            style.content = v.clone();
            Ok(())
        }
        Decl::Quotes(v) => {
            style.quotes = *v;
            Ok(())
        }
        Decl::ClipPath(v) => {
            style.clip_path = Some(ClipPath::Path(v.clone()));
            Ok(())
        }
        Decl::Inert => Ok(()),
    }
}

fn s_offset(style: &mut ComputedStyle, v: &Option<CssLp>, cx: &Cx) -> Res<()> {
    style.text_underline_offset = match v {
        None => UnderlineOffset::Auto,
        Some(lp) => UnderlineOffset::Px(px_of_em(resolve_lp(lp, cx.len)?, cx.len.font_size)),
    };
    Ok(())
}

/// A length whose percentage is of the font size.
fn px_of_em(lp: LengthPercentage, font_size: f32) -> f32 {
    lp.px + lp.percent / 100.0 * font_size
}

/// A `font-stretch` value as a percentage of normal width.
pub fn font_stretch_percent(v: &FontStretch) -> f32 {
    match v {
        FontStretch::Percentage(p) => p.0 * 100.0,
        FontStretch::Keyword(k) => match k {
            FontStretchKeyword::UltraCondensed => 50.0,
            FontStretchKeyword::ExtraCondensed => 62.5,
            FontStretchKeyword::Condensed => 75.0,
            FontStretchKeyword::SemiCondensed => 87.5,
            FontStretchKeyword::Normal => 100.0,
            FontStretchKeyword::SemiExpanded => 112.5,
            FontStretchKeyword::Expanded => 125.0,
            FontStretchKeyword::ExtraExpanded => 150.0,
            FontStretchKeyword::UltraExpanded => 200.0,
        },
    }
}

fn vertical_align(v: &CssVerticalAlign, c: LengthCtx) -> Res<VerticalAlign> {
    Ok(match v {
        CssVerticalAlign::Length(lp) => VerticalAlign::Shift(resolve_lp(lp, c)?),
        CssVerticalAlign::Keyword(k) => match k {
            VerticalAlignKeyword::Baseline => VerticalAlign::Baseline,
            VerticalAlignKeyword::Sub => VerticalAlign::Sub,
            VerticalAlignKeyword::Super => VerticalAlign::Super,
            VerticalAlignKeyword::TextTop => VerticalAlign::TextTop,
            VerticalAlignKeyword::TextBottom => VerticalAlign::TextBottom,
            VerticalAlignKeyword::Middle => VerticalAlign::Middle,
            VerticalAlignKeyword::Top => VerticalAlign::Top,
            VerticalAlignKeyword::Bottom => VerticalAlign::Bottom,
        },
    })
}

fn decoration_line(v: &CssDecorationLine) -> Res<TextDecorationLine> {
    if v.intersects(CssDecorationLine::Blink | CssDecorationLine::SpellingError | CssDecorationLine::GrammarError) {
        return Err("blink, spelling-error and grammar-error are not supported".into());
    }
    Ok(TextDecorationLine {
        underline: v.contains(CssDecorationLine::Underline),
        overline: v.contains(CssDecorationLine::Overline),
        line_through: v.contains(CssDecorationLine::LineThrough),
    })
}

fn dash_length(lp: &CssLp, c: LengthCtx, what: &str) -> Res<f32> {
    let lp = resolve_lp(lp, c)?;
    if lp.is_px_only() { Ok(lp.px) } else { Err(format!("a percentage {what} is not supported")) }
}

fn dasharray(v: &StrokeDasharray, c: LengthCtx) -> Res<Vec<f32>> {
    match v {
        StrokeDasharray::None => Ok(Vec::new()),
        StrokeDasharray::Values(items) => items.iter().map(|lp| dash_length(lp, c, "stroke-dasharray")).collect(),
    }
}

#[allow(clippy::wildcard_enum_match_arm, reason = "the match is over lightningcss's property enum; the fallback arm is the Unsupported path")]
fn apply_css(s: &mut ComputedStyle, p: &P<'static>, cx: &Cx) -> Res<()> {
    let c = cx.len;
    match p {
        P::Display(v) => s.display = key(v, Display::from_css, "display")?,
        P::Position(v) => s.position = key(v, Position::from_css, "position")?,
        P::BoxSizing(v, _) => s.box_sizing = key(v, BoxSizing::from_css, "box-sizing")?,
        P::OverflowX(v) => s.overflow_x = key(v, Overflow::from_css, "overflow")?,
        P::OverflowY(v) => s.overflow_y = key(v, Overflow::from_css, "overflow")?,
        P::Top(v) => s.top = lpa(v, c)?,
        P::Right(v) => s.right = lpa(v, c)?,
        P::Bottom(v) => s.bottom = lpa(v, c)?,
        P::Left(v) => s.left = lpa(v, c)?,
        P::Width(v) => s.width = size(v, c)?,
        P::Height(v) => s.height = size(v, c)?,
        P::MinWidth(v) => s.min_width = size(v, c)?,
        P::MinHeight(v) => s.min_height = size(v, c)?,
        P::MaxWidth(v) => s.max_width = max_size(v, c)?,
        P::MaxHeight(v) => s.max_height = max_size(v, c)?,
        P::MarginTop(v) => s.margin_top = lpa(v, c)?,
        P::MarginRight(v) => s.margin_right = lpa(v, c)?,
        P::MarginBottom(v) => s.margin_bottom = lpa(v, c)?,
        P::MarginLeft(v) => s.margin_left = lpa(v, c)?,
        P::PaddingTop(v) => s.padding_top = padding(v, c)?,
        P::PaddingRight(v) => s.padding_right = padding(v, c)?,
        P::PaddingBottom(v) => s.padding_bottom = padding(v, c)?,
        P::PaddingLeft(v) => s.padding_left = padding(v, c)?,
        P::BorderTopWidth(v) => s.border_top_width = border_width(v, c)?,
        P::BorderRightWidth(v) => s.border_right_width = border_width(v, c)?,
        P::BorderBottomWidth(v) => s.border_bottom_width = border_width(v, c)?,
        P::BorderLeftWidth(v) => s.border_left_width = border_width(v, c)?,
        P::BorderTopStyle(v) => s.border_top_style = key(v, BorderStyle::from_css, "border-style")?,
        P::BorderRightStyle(v) => s.border_right_style = key(v, BorderStyle::from_css, "border-style")?,
        P::BorderBottomStyle(v) => s.border_bottom_style = key(v, BorderStyle::from_css, "border-style")?,
        P::BorderLeftStyle(v) => s.border_left_style = key(v, BorderStyle::from_css, "border-style")?,
        P::BorderTopColor(v) => s.border_top_color = color(v)?,
        P::BorderRightColor(v) => s.border_right_color = color(v)?,
        P::BorderBottomColor(v) => s.border_bottom_color = color(v)?,
        P::BorderLeftColor(v) => s.border_left_color = color(v)?,
        P::OutlineWidth(v) => s.outline_width = border_width(v, c)?,
        P::OutlineStyle(v) => s.outline_style = key(v, BorderStyle::from_css, "outline-style")?,
        P::OutlineColor(v) => s.outline_color = color(v)?,
        P::BorderTopLeftRadius(v, _) => s.border_top_left_radius = radius(v, c)?,
        P::BorderTopRightRadius(v, _) => s.border_top_right_radius = radius(v, c)?,
        P::BorderBottomRightRadius(v, _) => s.border_bottom_right_radius = radius(v, c)?,
        P::BorderBottomLeftRadius(v, _) => s.border_bottom_left_radius = radius(v, c)?,
        P::RowGap(v) => s.row_gap = gap(v, c)?,
        P::ColumnGap(v) => s.column_gap = gap(v, c)?,
        P::FlexDirection(v, _) => s.flex_direction = key(v, FlexDirection::from_css, "flex-direction")?,
        P::FlexWrap(v, _) => s.flex_wrap = key(v, FlexWrap::from_css, "flex-wrap")?,
        P::FlexGrow(v, _) => s.flex_grow = *v,
        P::FlexShrink(v, _) => s.flex_shrink = *v,
        P::FlexBasis(v, _) => {
            s.flex_basis = match lpa(v, c)? {
                LengthPercentageAuto::Auto => Size::Auto,
                LengthPercentageAuto::Lp(lp) => Size::Lp(lp),
            }
        }
        P::Order(v, _) => s.order = *v,
        P::AlignItems(v, _) => s.align_items = key(v, Align::from_css, "align-items")?,
        P::AlignSelf(v, _) => s.align_self = key(v, Align::from_css, "align-self")?,
        P::AlignContent(v, _) => s.align_content = key(v, Align::from_css, "align-content")?,
        P::JustifyItems(v) => s.justify_items = key(v, Align::from_css, "justify-items")?,
        P::JustifySelf(v) => s.justify_self = key(v, Align::from_css, "justify-self")?,
        P::JustifyContent(v, _) => s.justify_content = key(v, Align::from_css, "justify-content")?,
        P::AspectRatio(v) => s.aspect_ratio = v.ratio.as_ref().map(|r| r.0 / r.1),
        P::GridTemplateColumns(v) => s.grid_template_columns = text(v)?,
        P::GridTemplateRows(v) => s.grid_template_rows = text(v)?,
        P::GridAutoColumns(v) => s.grid_auto_columns = text(v)?,
        P::GridAutoRows(v) => s.grid_auto_rows = text(v)?,
        P::GridAutoFlow(v) => s.grid_auto_flow = key(v, GridAutoFlow::from_css, "grid-auto-flow")?,
        P::GridRowStart(v) => s.grid_row_start = text(v)?,
        P::GridRowEnd(v) => s.grid_row_end = text(v)?,
        P::GridColumnStart(v) => s.grid_column_start = text(v)?,
        P::GridColumnEnd(v) => s.grid_column_end = text(v)?,
        P::FontFamily(v) => s.font_family = family_names(v)?,
        P::FontSize(v) => s.font_size = font_size(v, c)?,
        P::FontWeight(v) => s.font_weight = font_weight(v, cx.parent_weight)?,
        P::FontStyle(v) => {
            let t = text(v)?;
            let word = t.split_whitespace().next().unwrap_or_default();
            s.font_style = FontStyle::from_css(word).ok_or_else(|| format!("font-style `{t}` is not supported"))?;
        }
        P::WordSpacing(v) => {
            use lightningcss::properties::text::Spacing;
            s.word_spacing = match v {
                Spacing::Normal => 0.0,
                Spacing::Length(l) => resolve_length(l, c)?,
            }
        }
        P::FontStretch(v) => s.font_stretch = font_stretch_percent(v),
        P::VerticalAlign(v) => s.vertical_align = vertical_align(v, c)?,
        P::TextDecorationLine(v, _) => s.text_decoration_line = decoration_line(v)?,
        P::TextDecorationStyle(v, _) => s.text_decoration_style = key(v, TextDecorationStyle::from_css, "text-decoration-style")?,
        P::TextDecorationColor(v, _) => s.text_decoration_color = color(v)?,
        P::TextDecorationThickness(v) => {
            use lightningcss::properties::text::TextDecorationThickness as T;
            s.text_decoration_thickness = match v {
                T::Auto => DecorationThickness::Auto,
                T::FromFont => DecorationThickness::FromFont,
                T::LengthPercentage(lp) => DecorationThickness::Px(px_of_em(resolve_lp(lp, c)?, c.font_size)),
            }
        }
        P::TextDecorationSkipInk(v, _) => s.text_decoration_skip_ink = key(v, TextDecorationSkipInk::from_css, "text-decoration-skip-ink")?,
        P::StrokeDasharray(v) => s.stroke_dasharray = dasharray(v, c)?,
        P::StrokeDashoffset(v) => s.stroke_dashoffset = dash_length(v, c, "stroke-dashoffset")?,
        P::LetterSpacing(v) => {
            use lightningcss::properties::text::Spacing;
            s.letter_spacing = match v {
                Spacing::Normal => 0.0,
                Spacing::Length(l) => resolve_length(l, c)?,
            }
        }
        P::LineHeight(v) => {
            s.line_height = match v {
                CssLineHeight::Normal => LineHeight::Normal,
                CssLineHeight::Number(n) => LineHeight::Number(*n),
                CssLineHeight::Length(lp) => {
                    let lp = resolve_lp(lp, c)?;
                    LineHeight::Px(lp.px + lp.percent / 100.0 * c.font_size)
                }
            }
        }
        P::TextAlign(v) => s.text_align = key(v, TextAlign::from_css, "text-align")?,
        P::ListStyleType(v) => s.list_style_type = list_style_type(v)?,
        P::ListStylePosition(v) => s.list_style_position = key(v, ListStylePosition::from_css, "list-style-position")?,
        P::TextTransform(v) => s.text_transform = key(v, TextTransform::from_css, "text-transform")?,
        P::WordBreak(v) => s.word_break = key(v, WordBreak::from_css, "word-break")?,
        P::OverflowWrap(v) => s.overflow_wrap = key(v, OverflowWrap::from_css, "overflow-wrap")?,
        P::Color(v) => {
            s.color = match color(v)? {
                ColorValue::Current => cx.parent_color,
                ColorValue::Rgba(r) => r,
            }
        }
        P::Opacity(v) => s.opacity = v.0.clamp(0.0, 1.0),
        P::Transform(v, _) => s.transform = transform_ops(&v.0, c)?,
        P::Translate(v) => {
            s.translate = match v {
                Translate::None => None,
                Translate::XYZ { x, y, z } => Some((resolve_lp(x, c)?, resolve_lp(y, c)?, resolve_length(z, c)?)),
            }
        }
        P::Rotate(v) => {
            s.rotate = match v {
                Rotate::None => None,
                Rotate::XYZ { x, y, z, angle: a } => Some(AxisAngle { x: *x, y: *y, z: *z, angle: angle(a) }),
            }
        }
        P::Scale(v) => {
            s.scale = match v {
                Scale::None => None,
                Scale::XYZ { x, y, z } => Some((number_or_percent(x), number_or_percent(y), number_or_percent(z))),
            }
        }
        P::Perspective(v, _) => {
            s.perspective = match v {
                lightningcss::properties::transform::Perspective::None => None,
                lightningcss::properties::transform::Perspective::Length(l) => Some(resolve_length(l, c)?),
            }
        }
        P::PerspectiveOrigin(v, _) => s.perspective_origin = Origin { x: origin_component(&v.x, c)?, y: origin_component(&v.y, c)?, z: 0.0 },
        P::BackfaceVisibility(v, _) => s.backface_visibility = key(v, BackfaceVisibility::from_css, "backface-visibility")?,
        P::TransformOrigin(v, _) => s.transform_origin = Origin { x: origin_component(&v.x, c)?, y: origin_component(&v.y, c)?, z: 0.0 },
        P::Filter(v, _) => s.filter = filters(v, c)?,
        // Chrome knows no `-webkit-backdrop-filter`: it draws nothing for it.
        P::BackdropFilter(v, prefix) if prefix.contains(VendorPrefix::None) => s.backdrop_filter = backdrop_filters(v, c)?,
        P::BackdropFilter(..) => {}
        P::BoxShadow(v, _) => {
            let mut out = Vec::new();
            for b in v {
                out.push(Shadow {
                    dx: resolve_length(&b.x_offset, c)?,
                    dy: resolve_length(&b.y_offset, c)?,
                    blur: resolve_length(&b.blur, c)?,
                    spread: resolve_length(&b.spread, c)?,
                    color: color(&b.color)?,
                    inset: b.inset,
                });
            }
            s.box_shadow = out;
        }
        P::TextShadow(v) => {
            let mut out = Vec::new();
            for t in v {
                if resolve_length(&t.spread, c)? != 0.0 {
                    return Err("text-shadow takes no spread".into());
                }
                out.push(Shadow {
                    dx: resolve_length(&t.x_offset, c)?,
                    dy: resolve_length(&t.y_offset, c)?,
                    blur: resolve_length(&t.blur, c)?,
                    spread: 0.0,
                    color: color(&t.color)?,
                    inset: false,
                });
            }
            s.text_shadow = out;
        }
        P::ClipPath(v, _) => {
            s.clip_path = match v {
                CssClipPath::None => None,
                CssClipPath::Url(_) | CssClipPath::Shape { .. } | CssClipPath::Box(_) => Some(ClipPath::Css(v.clone())),
            }
        }
        P::Unparsed(v) if v.property_id.name() == "clip-path" => {
            let text = p.value_to_css_string(PrinterOptions::default()).map_err(|e| e.to_string())?;
            let path = clip_path_data(&text).ok_or_else(|| format!("clip-path `{text}` is not supported"))??;
            s.clip_path = Some(ClipPath::Path(path));
        }
        P::MixBlendMode(v) => s.mix_blend_mode = key(v, BlendMode::from_css, "mix-blend-mode")?,
        P::ZIndex(v) => {
            s.z_index = match v {
                ZIndex::Auto => None,
                ZIndex::Integer(n) => Some(*n),
            }
        }
        P::Visibility(v) => s.visibility = key(v, Visibility::from_css, "visibility")?,
        P::BackgroundColor(v) => s.background_color = color(v)?,
        P::BackgroundImage(v) => s.background_image = v.iter().cloned().collect(),
        P::MaskImage(v, _) => s.mask_image = v.iter().cloned().collect(),
        P::MaskPosition(v, _) => s.mask_position = v.iter().map(|p| resolve_position(p, c)).collect::<Res<_>>()?,
        P::MaskSize(v, _) => s.mask_size = v.iter().map(|b| background_size(b, c)).collect::<Res<_>>()?,
        P::MaskRepeat(v, _) => s.mask_repeat = v.iter().map(background_repeat).collect::<Res<_>>()?,
        P::MaskMode(v) => s.mask_mode = v.iter().map(|m| key(m, MaskMode::from_css, "mask-mode")).collect::<Res<_>>()?,
        P::MaskComposite(v) => s.mask_composite = v.iter().map(|m| key(m, MaskComposite::from_css, "mask-composite")).collect::<Res<_>>()?,
        P::MaskClip(v, _) => s.mask_clip = v.iter().map(|m| key(m, MaskBox::from_css, "mask-clip")).collect::<Res<_>>()?,
        P::MaskOrigin(v, _) => s.mask_origin = v.iter().map(|m| key(m, MaskBox::from_css, "mask-origin")).collect::<Res<_>>()?,
        P::Fill(v) => s.fill = paint(v)?,
        P::Stroke(v) => s.stroke = paint(v)?,
        P::StrokeWidth(v) => {
            let lp = resolve_lp(v, c)?;
            if !lp.is_px_only() {
                return Err("a percentage stroke-width is not supported".into());
            }
            s.stroke_width = lp.px;
        }
        P::FillOpacity(v) => s.fill_opacity = v.0.clamp(0.0, 1.0),
        P::StrokeOpacity(v) => s.stroke_opacity = v.0.clamp(0.0, 1.0),
        P::FillRule(v) => s.fill_rule = key(v, FillRule::from_css, "fill-rule")?,
        P::StrokeMiterlimit(v) if *v >= 1.0 => s.stroke_miterlimit = *v,
        P::StrokeMiterlimit(v) => return Err(format!("stroke-miterlimit {v} is below 1")),
        P::StrokeLinecap(v) => s.stroke_linecap = key(v, StrokeLinecap::from_css, "stroke-linecap")?,
        P::StrokeLinejoin(v) => s.stroke_linejoin = key(v, StrokeLinejoin::from_css, "stroke-linejoin")?,
        P::AnimationName(v, _) => {
            use lightningcss::properties::animation::AnimationName as N;
            s.animation_name = v
                .iter()
                .map(|n| match n {
                    N::None => Ok("none".to_string()),
                    N::Ident(_) | N::String(_) => text(n).map(|t| t.trim_matches(['"', '\'']).to_string()),
                })
                .collect::<Res<_>>()?;
        }
        P::AnimationDuration(v, _) => s.animation_duration = v.iter().map(time_ms).collect(),
        P::AnimationDelay(v, _) => s.animation_delay = v.iter().map(time_ms).collect(),
        P::AnimationTimingFunction(v, _) => s.animation_timing_function = v.iter().cloned().map(TimingFunction::Css).collect(),
        P::AnimationIterationCount(v, _) => {
            use lightningcss::properties::animation::AnimationIterationCount as I;
            s.animation_iteration_count = v
                .iter()
                .map(|i| match i {
                    I::Number(n) => *n,
                    I::Infinite => f32::INFINITY,
                })
                .collect();
        }
        P::AnimationDirection(v, _) => {
            s.animation_direction = v.iter().map(|d| key(d, AnimationDirection::from_css, "animation-direction")).collect::<Res<_>>()?
        }
        P::AnimationFillMode(v, _) => {
            s.animation_fill_mode = v.iter().map(|d| key(d, AnimationFillMode::from_css, "animation-fill-mode")).collect::<Res<_>>()?
        }
        P::AnimationPlayState(v, _) => {
            s.animation_play_state = v.iter().map(|d| key(d, AnimationPlayState::from_css, "animation-play-state")).collect::<Res<_>>()?
        }
        // Longhands of shorthands that the engine draws only at their initial value.
        P::BackgroundPositionX(v) => s.background_position_x = v.iter().map(|p| origin_component(p, c)).collect::<Res<_>>()?,
        P::BackgroundPositionY(v) => s.background_position_y = v.iter().map(|p| origin_component(p, c)).collect::<Res<_>>()?,
        P::BackgroundSize(v) => s.background_size = v.iter().map(|b| background_size(b, c)).collect::<Res<_>>()?,
        P::BackgroundRepeat(v) => s.background_repeat = v.iter().map(background_repeat).collect::<Res<_>>()?,
        P::BackgroundAttachment(v) => require_initial("background-attachment", v, "scroll")?,
        P::TextOverflow(v, _) => s.text_overflow = key(v, TextOverflow::from_css, "text-overflow")?,
        P::BackgroundClip(v, _) => s.background_clip = v.iter().map(|b| key(b, BackgroundClip::from_css, "background-clip")).collect::<Res<_>>()?,
        P::BackgroundOrigin(v) => require_initial("background-origin", v, "padding-box")?,
        P::FontVariantCaps(v) => require_initial("font-variant-caps", std::slice::from_ref(v), "normal")?,
        P::AnimationComposition(v) => require_initial("animation-composition", v, "replace")?,
        P::AnimationTimeline(v) => require_initial("animation-timeline", v, "auto")?,
        P::Custom(v) if v.name.as_ref() == "font-variation-settings" => {
            s.font_variation_settings = font_variations(&p.value_to_css_string(PrinterOptions::default()).map_err(|e| e.to_string())?)?
        }
        P::Custom(v) if matches!(v.name.as_ref(), "stop-color" | "stop-opacity") => {
            let text = p.value_to_css_string(PrinterOptions::default()).map_err(|e| e.to_string())?;
            match extra(v.name.as_ref(), &text) {
                Some(Ok(Decl::StopColor(c))) => s.stop_color = color(&c)?,
                Some(Ok(Decl::StopOpacity(n))) => s.stop_opacity = n,
                Some(Err(why)) => return Err(why),
                _ => return Err(format!("{} `{text}` is not supported", v.name.as_ref())),
            }
        }
        other => match super::noop::check(other) {
            Some(r) => r?,
            None => return Err(format!("{} is not supported", other.property_id().name())),
        },
    }
    Ok(())
}

fn gap(v: &lightningcss::properties::align::GapValue, c: LengthCtx) -> Res<LengthPercentage> {
    use lightningcss::properties::align::GapValue as G;
    match v {
        G::Normal => Ok(LengthPercentage::ZERO),
        G::LengthPercentage(lp) => resolve_lp(lp, c),
    }
}

/// A lightningcss colour as sRGB; `currentcolor` becomes `current`.
pub fn resolve_css_color(c: &CssColor, current: Rgba) -> Res<Rgba> {
    Ok(match color(c)? {
        ColorValue::Current => current,
        ColorValue::Rgba(r) => r,
    })
}

/// A lightningcss `<position>` (gradient centre, `clip-path` circle centre) as offsets against the box it sits in.
pub fn resolve_position(p: &lightningcss::values::position::Position, c: LengthCtx) -> Res<Offset2> {
    Ok(Offset2 { x: origin_component(&p.x, c)?, y: origin_component(&p.y, c)? })
}

/// The vertices of a `polygon()` (a lightningcss `Point` has private fields, so a pair is read back through its text form).
pub fn polygon_points(poly: &lightningcss::values::shape::Polygon, c: LengthCtx) -> Res<Vec<Offset2>> {
    poly.points
        .iter()
        .map(|pt| {
            let t = text(pt)?;
            let pos = lightningcss::values::position::Position::parse_string(&t).map_err(|e| format!("polygon point `{t}`: {}", e.kind))?;
            resolve_position(&pos, c)
        })
        .collect()
}
