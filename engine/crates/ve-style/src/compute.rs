//! Shorthand expansion and computed values: declaration text in, typed `Value` out.
//!
//! Value forms by property: lengths are `Value::Length` (relative units already pixels, `%` kept for layout), colours are
//! `Value::Color` (`currentcolor` resolved), plain keywords are lowercase `Value::Keyword`, numbers are `Value::Number`,
//! and the structured text properties (transform, translate, rotate, scale, filter, box-shadow, clip-path, background-image,
//! grid templates, font-family) are `Value::Raw` with relative lengths rewritten to pixels. `none` is `Keyword("none")`.

use crate::property::Property;
use crate::sheet::weight_word;
use crate::text::{split_top, split_ws};
use crate::value::{LengthCtx, normalize_lengths, parse_color, parse_length, parse_number};
use crate::{ComputedStyle, Length, Rgba, Value};

pub(crate) struct Cx<'a> {
    pub len: LengthCtx,
    pub color: Rgba,
    pub parent: Option<&'a ComputedStyle>,
}

fn sides(v: &str) -> Option<[String; 4]> {
    let parts = split_ws(v);
    let g = |i: usize| parts.get(i).map(|s| s.to_string());
    match parts.len() {
        1 => Some([g(0)?, g(0)?, g(0)?, g(0)?]),
        2 => Some([g(0)?, g(1)?, g(0)?, g(1)?]),
        3 => Some([g(0)?, g(1)?, g(2)?, g(1)?]),
        4 => Some([g(0)?, g(1)?, g(2)?, g(3)?]),
        _ => None,
    }
}

fn four(out: &mut Vec<(Property, String)>, props: [Property; 4], v: &str) -> bool {
    match sides(v) {
        Some(s) => {
            out.extend(props.into_iter().zip(s));
            true
        }
        None => false,
    }
}

fn is_border_style(t: &str) -> bool {
    matches!(t, "none" | "hidden" | "dotted" | "dashed" | "solid" | "double" | "groove" | "ridge" | "inset" | "outset")
}

fn border_side(out: &mut Vec<(Property, String)>, props: [Property; 3], v: &str) {
    let (mut width, mut style, mut color) = ("medium".to_string(), "none".to_string(), "currentcolor".to_string());
    for t in split_ws(v) {
        let l = t.to_ascii_lowercase();
        if is_border_style(&l) {
            style = l;
        } else if matches!(l.as_str(), "thin" | "medium" | "thick") || l.starts_with(|c: char| c.is_ascii_digit() || c == '.') || l.starts_with("calc(") {
            width = t.to_string();
        } else {
            color = t.to_string();
        }
    }
    out.extend([(props[0], width), (props[1], style), (props[2], color)]);
}

pub(crate) fn is_css_wide(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "inherit" | "initial" | "unset" | "revert" | "revert-layer")
}

fn longhands(prop: Property) -> Vec<Property> {
    use Property as P;
    match prop {
        P::Margin => vec![P::MarginTop, P::MarginRight, P::MarginBottom, P::MarginLeft],
        P::Padding => vec![P::PaddingTop, P::PaddingRight, P::PaddingBottom, P::PaddingLeft],
        P::Inset => vec![P::Top, P::Right, P::Bottom, P::Left],
        P::InsetBlock => vec![P::Top, P::Bottom],
        P::InsetInline => vec![P::Left, P::Right],
        P::Gap => vec![P::RowGap, P::ColumnGap],
        P::BorderWidth => vec![P::BorderTopWidth, P::BorderRightWidth, P::BorderBottomWidth, P::BorderLeftWidth],
        P::BorderStyle => vec![P::BorderTopStyle, P::BorderRightStyle, P::BorderBottomStyle, P::BorderLeftStyle],
        P::BorderColor => vec![P::BorderTopColor, P::BorderRightColor, P::BorderBottomColor, P::BorderLeftColor],
        P::Border => [P::BorderTop, P::BorderRight, P::BorderBottom, P::BorderLeft].into_iter().flat_map(longhands).collect(),
        P::BorderTop => vec![P::BorderTopWidth, P::BorderTopStyle, P::BorderTopColor],
        P::BorderRight => vec![P::BorderRightWidth, P::BorderRightStyle, P::BorderRightColor],
        P::BorderBottom => vec![P::BorderBottomWidth, P::BorderBottomStyle, P::BorderBottomColor],
        P::BorderLeft => vec![P::BorderLeftWidth, P::BorderLeftStyle, P::BorderLeftColor],
        P::BorderRadius => vec![P::BorderTopLeftRadius, P::BorderTopRightRadius, P::BorderBottomRightRadius, P::BorderBottomLeftRadius],
        P::Overflow => vec![P::OverflowX, P::OverflowY],
        P::PlaceItems => vec![P::AlignItems, P::JustifyItems],
        P::PlaceContent => vec![P::AlignContent, P::JustifyContent],
        P::PlaceSelf => vec![P::AlignSelf, P::JustifySelf],
        P::FlexFlow => vec![P::FlexDirection, P::FlexWrap],
        P::Flex => vec![P::FlexGrow, P::FlexShrink, P::FlexBasis],
        P::Background => vec![P::BackgroundColor, P::BackgroundImage, P::BackgroundSize, P::BackgroundPosition, P::BackgroundRepeat],
        P::Font => vec![P::FontStyle, P::FontWeight, P::FontSize, P::LineHeight, P::FontFamily],
        _ => vec![prop],
    }
}

/// Expands one declaration to longhand declarations (empty when the value does not fit the shorthand).
pub(crate) fn expand(prop: Property, v: &str) -> Vec<(Property, String)> {
    use Property as P;
    let mut out = Vec::new();
    if is_css_wide(v) {
        return longhands(prop).into_iter().map(|p| (p, v.trim().to_ascii_lowercase())).collect();
    }
    match prop {
        P::Margin => {
            four(&mut out, [P::MarginTop, P::MarginRight, P::MarginBottom, P::MarginLeft], v);
        }
        P::Padding => {
            four(&mut out, [P::PaddingTop, P::PaddingRight, P::PaddingBottom, P::PaddingLeft], v);
        }
        P::Inset => {
            four(&mut out, [P::Top, P::Right, P::Bottom, P::Left], v);
        }
        P::InsetBlock => {
            let parts = split_ws(v);
            if let Some(a) = parts.first() {
                out.push((P::Top, a.to_string()));
                out.push((P::Bottom, parts.get(1).unwrap_or(a).to_string()));
            }
        }
        P::InsetInline => {
            let parts = split_ws(v);
            if let Some(a) = parts.first() {
                out.push((P::Left, a.to_string()));
                out.push((P::Right, parts.get(1).unwrap_or(a).to_string()));
            }
        }
        P::Gap => {
            let parts = split_ws(v);
            if let Some(a) = parts.first() {
                out.push((P::RowGap, a.to_string()));
                out.push((P::ColumnGap, parts.get(1).unwrap_or(a).to_string()));
            }
        }
        P::BorderWidth => {
            four(&mut out, [P::BorderTopWidth, P::BorderRightWidth, P::BorderBottomWidth, P::BorderLeftWidth], v);
        }
        P::BorderStyle => {
            four(&mut out, [P::BorderTopStyle, P::BorderRightStyle, P::BorderBottomStyle, P::BorderLeftStyle], v);
        }
        P::BorderColor => {
            four(&mut out, [P::BorderTopColor, P::BorderRightColor, P::BorderBottomColor, P::BorderLeftColor], v);
        }
        P::Border => {
            border_side(&mut out, [P::BorderTopWidth, P::BorderTopStyle, P::BorderTopColor], v);
            border_side(&mut out, [P::BorderRightWidth, P::BorderRightStyle, P::BorderRightColor], v);
            border_side(&mut out, [P::BorderBottomWidth, P::BorderBottomStyle, P::BorderBottomColor], v);
            border_side(&mut out, [P::BorderLeftWidth, P::BorderLeftStyle, P::BorderLeftColor], v);
        }
        P::BorderTop => border_side(&mut out, [P::BorderTopWidth, P::BorderTopStyle, P::BorderTopColor], v),
        P::BorderRight => border_side(&mut out, [P::BorderRightWidth, P::BorderRightStyle, P::BorderRightColor], v),
        P::BorderBottom => border_side(&mut out, [P::BorderBottomWidth, P::BorderBottomStyle, P::BorderBottomColor], v),
        P::BorderLeft => border_side(&mut out, [P::BorderLeftWidth, P::BorderLeftStyle, P::BorderLeftColor], v),
        P::BorderRadius => {
            let first = v.split('/').next().unwrap_or(v);
            four(&mut out, [P::BorderTopLeftRadius, P::BorderTopRightRadius, P::BorderBottomRightRadius, P::BorderBottomLeftRadius], first);
        }
        P::Overflow => {
            let parts = split_ws(v);
            if let Some(a) = parts.first() {
                out.push((P::OverflowX, a.to_string()));
                out.push((P::OverflowY, parts.get(1).unwrap_or(a).to_string()));
            }
        }
        P::PlaceItems => place(&mut out, [P::AlignItems, P::JustifyItems], v),
        P::PlaceContent => place(&mut out, [P::AlignContent, P::JustifyContent], v),
        P::PlaceSelf => place(&mut out, [P::AlignSelf, P::JustifySelf], v),
        P::FlexFlow => {
            for t in split_ws(v) {
                let l = t.to_ascii_lowercase();
                let p = if l.starts_with("wrap") || l == "nowrap" { P::FlexWrap } else { P::FlexDirection };
                out.push((p, l));
            }
        }
        P::Flex => expand_flex(&mut out, v),
        P::Background => expand_background(&mut out, v),
        P::Font => expand_font(&mut out, v),
        _ => out.push((prop, v.to_string())),
    }
    out
}

fn place(out: &mut Vec<(Property, String)>, props: [Property; 2], v: &str) {
    let parts = split_ws(v);
    if let Some(a) = parts.first() {
        out.push((props[0], a.to_string()));
        out.push((props[1], parts.get(1).unwrap_or(a).to_string()));
    }
}

fn expand_flex(out: &mut Vec<(Property, String)>, v: &str) {
    use Property as P;
    let l = v.trim().to_ascii_lowercase();
    let (g, s, b) = match l.as_str() {
        "none" => ("0".to_string(), "0".to_string(), "auto".to_string()),
        "auto" => ("1".to_string(), "1".to_string(), "auto".to_string()),
        "initial" => ("0".to_string(), "1".to_string(), "auto".to_string()),
        _ => {
            let parts = split_ws(&l);
            let mut nums: Vec<String> = Vec::new();
            let mut basis = None;
            for p in &parts {
                if nums.len() < 2 && basis.is_none() && parse_number(p).is_some() {
                    nums.push(p.to_string());
                } else {
                    basis = Some(p.to_string());
                }
            }
            let g = nums.first().cloned().unwrap_or_else(|| "1".into());
            let s = nums.get(1).cloned().unwrap_or_else(|| "1".into());
            (g, s, basis.unwrap_or_else(|| "0%".into()))
        }
    };
    out.extend([(P::FlexGrow, g), (P::FlexShrink, s), (P::FlexBasis, b)]);
}

fn expand_background(out: &mut Vec<(Property, String)>, v: &str) {
    const REPEAT: [&str; 6] = ["repeat", "no-repeat", "repeat-x", "repeat-y", "space", "round"];
    let layers = split_top(v, ',');
    let (mut images, mut sizes, mut positions, mut repeats) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut color = "transparent".to_string();
    for (i, layer) in layers.iter().enumerate() {
        let mut image = None;
        let mut repeat: Vec<&str> = Vec::new();
        let mut placement: Vec<&str> = Vec::new();
        for t in split_ws(layer) {
            let l = t.to_ascii_lowercase();
            if l.contains("gradient(") || l.starts_with("url(") || l == "none" {
                image = Some(t.to_string());
            } else if REPEAT.contains(&l.as_str()) {
                repeat.push(t);
            } else if i + 1 == layers.len() && parse_color(t, Rgba::BLACK).is_some() {
                color = t.to_string();
            } else if !matches!(l.as_str(), "scroll" | "fixed" | "local" | "border-box" | "padding-box" | "content-box" | "text") {
                placement.push(t);
            }
        }
        let joined = placement.join(" ");
        let (pos, size) = joined.split_once('/').map_or((joined.as_str(), ""), |(p, s)| (p, s));
        images.push(image.unwrap_or_else(|| "none".to_string()));
        positions.push(if pos.trim().is_empty() { "0% 0%".to_string() } else { pos.trim().to_string() });
        sizes.push(if size.trim().is_empty() { "auto".to_string() } else { size.trim().to_string() });
        repeats.push(if repeat.is_empty() { "repeat".to_string() } else { repeat.join(" ") });
    }
    out.push((Property::BackgroundColor, color));
    out.push((Property::BackgroundImage, images.join(", ")));
    out.push((Property::BackgroundPosition, positions.join(", ")));
    out.push((Property::BackgroundSize, sizes.join(", ")));
    out.push((Property::BackgroundRepeat, repeats.join(", ")));
}

fn expand_font(out: &mut Vec<(Property, String)>, v: &str) {
    use Property as P;
    let parts = split_ws(v);
    let (mut style, mut weight) = ("normal".to_string(), "400".to_string());
    let mut idx = 0;
    while idx < parts.len() {
        let l = parts[idx].to_ascii_lowercase();
        if l == "normal" {
        } else if l == "italic" || l == "oblique" {
            style = l;
        } else if weight_word(&l).is_some() && (l.chars().all(|c| c.is_ascii_digit()) || l == "bold" || l == "bolder" || l == "lighter") {
            weight = l;
        } else if l == "small-caps" {
        } else {
            break;
        }
        idx += 1;
    }
    let Some(size_tok) = parts.get(idx) else { return };
    let mut rest = idx + 1;
    let mut size = size_tok.to_string();
    let mut lh: Option<String> = None;
    if let Some((a, b)) = size_tok.split_once('/') {
        size = a.to_string();
        if !b.is_empty() {
            lh = Some(b.to_string());
        } else if let Some(n) = parts.get(rest) {
            lh = Some(n.to_string());
            rest += 1;
        }
    } else if let Some(n) = parts.get(rest).filter(|n| n.starts_with('/')) {
        if n.len() > 1 {
            lh = Some(n[1..].to_string());
            rest += 1;
        } else {
            lh = parts.get(rest + 1).map(|s| s.to_string());
            rest += 2;
        }
    }
    let family = parts[rest.min(parts.len())..].join(" ");
    out.push((P::FontStyle, style));
    out.push((P::FontWeight, weight));
    out.push((P::FontSize, size));
    out.push((P::LineHeight, lh.unwrap_or_else(|| "normal".to_string())));
    if !family.is_empty() {
        out.push((P::FontFamily, family));
    }
}

fn font_size_keyword(l: &str, parent: f32) -> Option<f32> {
    Some(match l {
        "xx-small" => 9.0,
        "x-small" => 10.0,
        "small" => 13.0,
        "medium" => 16.0,
        "large" => 18.0,
        "x-large" => 24.0,
        "xx-large" => 32.0,
        "larger" => parent * 1.2,
        "smaller" => parent / 1.2,
        _ => return None,
    })
}

fn length_value(text: &str, cx: &Cx) -> Option<Value> {
    parse_length(text, cx.len).map(Value::Length)
}

fn keyword(text: &str) -> Value {
    Value::Keyword(text.trim().to_ascii_lowercase())
}

fn raw_or_none(text: &str, cx: &Cx) -> Value {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") { Value::Keyword("none".into()) } else { Value::Raw(normalize_lengths(t, cx.len)) }
}

fn border_width(text: &str, cx: &Cx) -> Option<Value> {
    match text.trim().to_ascii_lowercase().as_str() {
        "thin" => Some(Value::Length(Length::Px(1.0))),
        "medium" => Some(Value::Length(Length::Px(3.0))),
        "thick" => Some(Value::Length(Length::Px(5.0))),
        t => length_value(t, cx),
    }
}

/// The computed value of one longhand. `None`: the text is invalid for the property (the declaration is ignored).
pub(crate) fn compute(prop: Property, text: &str, cx: &Cx) -> Option<Value> {
    use Property as P;
    let t = text.trim();
    let lower = t.to_ascii_lowercase();
    match prop {
        P::FontSize => {
            let parent = cx.len.font_size;
            if let Some(px) = font_size_keyword(&lower, parent) {
                return Some(Value::Length(Length::Px(px)));
            }
            let d = crate::value::eval_dim(t, cx.len)?;
            Some(Value::Length(Length::Px(d.px + d.pct / 100.0 * parent)))
        }
        P::FontWeight => {
            let parent = cx.parent.and_then(|p| match p.get(P::FontWeight) {
                Some(Value::Number(n)) => Some(*n),
                _ => None,
            });
            let parent = parent.unwrap_or(400.0);
            match lower.as_str() {
                "bolder" => Some(Value::Number(if parent < 350.0 { 400.0 } else if parent < 550.0 { 700.0 } else { 900.0 })),
                "lighter" => Some(Value::Number(if parent < 550.0 { 100.0 } else if parent < 750.0 { 400.0 } else { 700.0 })),
                _ => weight_word(&lower).map(|w| Value::Number(w as f32)),
            }
        }
        P::LineHeight => {
            if lower == "normal" {
                return Some(Value::Keyword("normal".into()));
            }
            if let Some(n) = parse_number(t) {
                return Some(Value::Number(n));
            }
            let d = crate::value::eval_dim(t, cx.len)?;
            Some(Value::Length(Length::Px(d.px + d.pct / 100.0 * cx.len.font_size)))
        }
        P::LetterSpacing => {
            if lower == "normal" {
                return Some(Value::Length(Length::Px(0.0)));
            }
            let d = crate::value::eval_dim(t, cx.len)?;
            Some(Value::Length(Length::Px(d.px)))
        }
        P::Width | P::Height | P::MinWidth | P::MinHeight | P::Top | P::Right | P::Bottom | P::Left | P::MarginTop | P::MarginRight | P::MarginBottom | P::MarginLeft | P::PaddingTop | P::PaddingRight | P::PaddingBottom | P::PaddingLeft | P::FlexBasis => {
            if matches!(lower.as_str(), "min-content" | "max-content" | "fit-content" | "content") {
                return Some(Value::Keyword(lower));
            }
            length_value(t, cx)
        }
        P::MaxWidth | P::MaxHeight => {
            if lower == "none" || lower == "max-content" || lower == "min-content" || lower == "fit-content" {
                return Some(Value::Keyword(lower));
            }
            length_value(t, cx)
        }
        P::RowGap | P::ColumnGap => {
            if lower == "normal" {
                return Some(Value::Length(Length::Px(0.0)));
            }
            length_value(t, cx)
        }
        P::BorderTopWidth | P::BorderRightWidth | P::BorderBottomWidth | P::BorderLeftWidth => border_width(t, cx),
        P::BorderTopLeftRadius | P::BorderTopRightRadius | P::BorderBottomRightRadius | P::BorderBottomLeftRadius => {
            let first = split_ws(t).into_iter().next()?;
            length_value(first, cx)
        }
        P::StrokeWidth => length_value(t, cx).or_else(|| parse_number(t).map(|n| Value::Length(Length::Px(n)))),
        P::Opacity => {
            let n = match t.strip_suffix('%') {
                Some(p) => p.trim().parse::<f32>().ok()? / 100.0,
                None => parse_number(t)?,
            };
            Some(Value::Number(n.clamp(0.0, 1.0)))
        }
        P::FlexGrow | P::FlexShrink | P::Order => parse_number(t).map(Value::Number),
        P::ZIndex => {
            if lower == "auto" { Some(Value::Keyword("auto".into())) } else { parse_number(t).map(|n| Value::Number(n.round())) }
        }
        P::AspectRatio => {
            if lower == "auto" {
                return Some(Value::Keyword("auto".into()));
            }
            let nums: Vec<f32> = t.split('/').filter_map(|p| parse_number(p.trim())).collect();
            match nums.as_slice() {
                [a] => Some(Value::Number(*a)),
                [a, b] if *b != 0.0 => Some(Value::Number(a / b)),
                _ => None,
            }
        }
        P::Color | P::BackgroundColor | P::BorderTopColor | P::BorderRightColor | P::BorderBottomColor | P::BorderLeftColor => parse_color(t, cx.color).map(Value::Color),
        P::Fill | P::Stroke => {
            if let Some(c) = parse_color(t, cx.color) {
                Some(Value::Color(c))
            } else if lower == "none" {
                Some(Value::Keyword("none".into()))
            } else {
                Some(Value::Raw(t.to_string()))
            }
        }
        P::FontFamily => Some(Value::Raw(t.to_string())),
        P::Transform | P::Translate | P::Rotate | P::Scale | P::Filter | P::BoxShadow | P::ClipPath | P::BackgroundImage => Some(raw_or_none(t, cx)),
        P::TransformOrigin | P::GridTemplateColumns | P::GridTemplateRows | P::GridAutoColumns | P::GridAutoRows | P::GridColumn | P::GridRow => {
            if lower == "none" || lower == "auto" { Some(Value::Keyword(lower)) } else { Some(Value::Raw(normalize_lengths(t, cx.len))) }
        }
        P::FontVariantNumeric | P::UserSelect | P::TextRendering | P::ObjectFit | P::TextTransform | P::VerticalAlign | P::WordBreak | P::OverflowWrap => Some(keyword(t)),
        P::Animation | P::AnimationName | P::AnimationDuration | P::AnimationDelay | P::AnimationTimingFunction | P::AnimationIterationCount | P::AnimationDirection | P::AnimationFillMode | P::AnimationPlayState | P::Cursor | P::WillChange | P::Contain | P::ObjectPosition | P::BackgroundSize | P::BackgroundPosition | P::BackgroundRepeat => Some(Value::Raw(t.to_string())),
        P::Position | P::Display | P::BoxSizing | P::AlignItems | P::JustifyContent | P::JustifyItems | P::JustifySelf | P::AlignSelf | P::AlignContent | P::FlexDirection | P::FlexWrap | P::FontStyle | P::WhiteSpace | P::TextAlign | P::OverflowX | P::OverflowY | P::Isolation | P::MixBlendMode | P::PointerEvents | P::Visibility | P::BorderTopStyle | P::BorderRightStyle | P::BorderBottomStyle | P::BorderLeftStyle | P::StrokeLinecap | P::StrokeLinejoin | P::GridAutoFlow => Some(keyword(t)),
        _ => None,
    }
}

/// The properties a descendant takes from its parent when it declares none.
pub(crate) fn is_inherited(p: Property) -> bool {
    use Property as P;
    matches!(
        p,
        P::FontFamily | P::FontSize | P::FontWeight | P::FontStyle | P::LetterSpacing | P::LineHeight | P::WhiteSpace | P::Color | P::TextAlign | P::TextTransform | P::WordBreak | P::OverflowWrap | P::Cursor | P::UserSelect | P::TextRendering | P::FontVariantNumeric | P::PointerEvents | P::Visibility | P::Stroke | P::Fill | P::StrokeWidth | P::StrokeLinecap | P::StrokeLinejoin
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx() -> Cx<'static> {
        Cx { len: LengthCtx { font_size: 10.0, root_font_size: 16.0, vw: 1000.0, vh: 500.0 }, color: Rgba::new(9, 9, 9, 255), parent: None }
    }

    fn exp(p: Property, v: &str) -> Vec<(&'static str, String)> {
        expand(p, v).into_iter().map(|(p, v)| (p.name(), v)).collect()
    }

    #[test]
    fn shorthands() {
        let m = exp(Property::Margin, "1px 2px");
        assert_eq!(m[2], ("margin-bottom", "1px".to_string()));
        assert_eq!(m[3], ("margin-left", "2px".to_string()));
        let f = exp(Property::Flex, "1");
        assert_eq!(f, vec![("flex-grow", "1".into()), ("flex-shrink", "1".into()), ("flex-basis", "0%".into())]);
        let f = exp(Property::Font, "italic 800 1.5em/1.1 \"Hanken Grotesk\", sans-serif");
        assert!(f.contains(&("font-weight", "800".to_string())));
        assert!(f.contains(&("line-height", "1.1".to_string())));
        assert!(f.contains(&("font-size", "1.5em".to_string())));
        assert!(f.contains(&("font-family", "\"Hanken Grotesk\", sans-serif".to_string())));
        let b = exp(Property::Background, "radial-gradient(closest-side, red, transparent), #102030");
        assert_eq!(b[0], ("background-color", "#102030".to_string()));
        assert!(b[1].1.starts_with("radial-gradient("));
        let o = exp(Property::PlaceItems, "center");
        assert_eq!(o.len(), 2);
    }

    #[test]
    fn computes() {
        let c = cx();
        assert_eq!(compute(Property::Width, "calc(50% - 2em)", &c), Some(Value::Length(Length::Calc { px: -20.0, pct: 50.0 })));
        assert_eq!(compute(Property::LineHeight, "1.1", &c), Some(Value::Number(1.1)));
        assert_eq!(compute(Property::Translate, "-50% 0.6em", &c), Some(Value::Raw("-50% 6px".into())));
        assert_eq!(compute(Property::BorderTopColor, "currentcolor", &c), Some(Value::Color(Rgba::new(9, 9, 9, 255))));
        assert_eq!(compute(Property::ZIndex, "-1", &c), Some(Value::Number(-1.0)));
        assert_eq!(compute(Property::Opacity, "40%", &c), Some(Value::Number(0.4)));
        assert_eq!(compute(Property::Width, "bogus", &c), None);
    }
}
