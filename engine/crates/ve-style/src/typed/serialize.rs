//! Typed values back to text, the way `getComputedStyle` prints them in Chrome: lengths in px, colours as `rgb()` or `rgba()`,
//! a unitless `line-height` as px, a 2D `transform` as a matrix, minimal shorthands.

use lightningcss::stylesheet::PrinterOptions;
use lightningcss::traits::{Parse, ToCss};
use lightningcss::values::color::CssColor;

use super::convert::resolve_css_color;
use super::registry::{ComputedStyle, Longhand};
use super::types::*;
use crate::Rgba;

/// Six significant digits, as Chrome prints a number.
fn num(v: f32) -> String {
    let v = v as f64;
    let decimals = if v == 0.0 { 0 } else { (5 - v.abs().log10().floor() as i32).clamp(0, 12) as usize };
    let text = format!("{v:.decimals$}");
    if !text.contains('.') {
        return if text == "-0" { "0".to_string() } else { text };
    }
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" { "0".to_string() } else { trimmed.to_string() }
}

fn px(v: f32) -> String {
    format!("{}px", num(v))
}

fn lp(v: LengthPercentage) -> String {
    match (v.px == 0.0, v.percent == 0.0) {
        (_, true) => px(v.px),
        (true, false) => format!("{}%", num(v.percent)),
        (false, false) => format!("calc({}% {} {}px)", num(v.percent), if v.px < 0.0 { "-" } else { "+" }, num(v.px.abs())),
    }
}

fn lpa(v: LengthPercentageAuto) -> String {
    match v {
        LengthPercentageAuto::Auto => "auto".into(),
        LengthPercentageAuto::Lp(l) => lp(l),
    }
}

fn size(v: Size) -> String {
    match v {
        Size::Auto => "auto".into(),
        Size::None => "none".into(),
        Size::Lp(l) => lp(l),
        Size::MinContent => "min-content".into(),
        Size::MaxContent => "max-content".into(),
        Size::FitContent => "fit-content".into(),
    }
}

/// The shortest alpha text that reads back as the same 8-bit value.
fn alpha(a: u8) -> String {
    for digits in 0..=3 {
        let text = format!("{:.*}", digits, a as f32 / 255.0);
        if text.parse::<f32>().is_ok_and(|v| (v * 255.0).round() as u8 == a) {
            return text;
        }
    }
    num(a as f32 / 255.0)
}

pub fn rgba_text(c: Rgba) -> String {
    if c.a == 255 { format!("rgb({}, {}, {})", c.r, c.g, c.b) } else { format!("rgba({}, {}, {}, {})", c.r, c.g, c.b, alpha(c.a)) }
}

/// `text` with each colour outside a `url()` or a string written as `rgb()` or `rgba()`.
fn with_rgb_colors(text: &str, current: Rgba) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '#' | '.' | '%');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let literal = match first {
            '"' | '\'' => Some(rest[1..].find(first).map_or(rest.len(), |i| i + 2)),
            _ if rest.starts_with("url(") => Some(rest.find(')').map_or(rest.len(), |i| i + 1)),
            c if !word(c) => Some(c.len_utf8()),
            _ => None,
        };
        let end = literal.unwrap_or_else(|| rest.find(|c| !word(c)).unwrap_or(rest.len()));
        let (token, after) = rest.split_at(end);
        let colour = if literal.is_none() && !after.starts_with('(') { color_of(token, current) } else { None };
        out.push_str(&colour.map_or_else(|| token.to_string(), rgba_text));
        rest = after;
    }
    out
}

/// The colour a hex or a colour name stands for.
fn color_of(token: &str, current: Rgba) -> Option<Rgba> {
    let letters = token.starts_with(|c: char| c.is_ascii_alphabetic());
    if !letters && !token.starts_with('#') {
        return None;
    }
    resolve_css_color(&CssColor::parse_string(token).ok()?, current).ok()
}

fn degrees(rad: f32) -> String {
    format!("{}deg", num(rad.to_degrees()))
}

fn family(name: &str) -> String {
    const GENERIC: [&str; 9] = ["serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui", "ui-serif", "ui-sans-serif", "ui-monospace"];
    let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit());
    if plain || GENERIC.contains(&name) { name.to_string() } else { format!("\"{}\"", name.replace('"', "\\\"")) }
}

fn shadow(s: &Shadow, cx: Rgba) -> String {
    let c = match s.color {
        ColorValue::Current => cx,
        ColorValue::Rgba(c) => c,
    };
    let mut out = format!("{} {} {} {} {}", rgba_text(c), px(s.dx), px(s.dy), px(s.blur), px(s.spread));
    if s.inset {
        out.push_str(" inset");
    }
    out
}

fn text_shadow(s: &Shadow, cx: Rgba) -> String {
    let c = match s.color {
        ColorValue::Current => cx,
        ColorValue::Rgba(c) => c,
    };
    format!("{} {} {} {}", rgba_text(c), px(s.dx), px(s.dy), px(s.blur))
}

fn filters(ops: &[FilterOp], cx: Rgba) -> String {
    if ops.is_empty() {
        return "none".into();
    }
    let parts: Vec<String> = ops
        .iter()
        .map(|f| match *f {
            FilterOp::Blur(r) => format!("blur({})", px(r)),
            FilterOp::Color { function, amount } => {
                let unit = if function == crate::ColorFunction::HueRotate { "deg" } else { "" };
                format!("{}({}{unit})", function.name(), num(amount))
            }
            FilterOp::Url(ref id) => format!("url(\"#{id}\")"),
            FilterOp::DropShadow { dx, dy, blur, color } => {
                let c = match color {
                    ColorValue::Current => cx,
                    ColorValue::Rgba(c) => c,
                };
                format!("drop-shadow({} {} {} {})", rgba_text(c), px(dx), px(dy), px(blur))
            }
        })
        .collect();
    parts.join(" ")
}

fn op_matrix(op: &TransformOp) -> Option<[f32; 6]> {
    Some(match *op {
        TransformOp::Translate { x, y } if x.is_px_only() && y.is_px_only() => [1.0, 0.0, 0.0, 1.0, x.px, y.px],
        TransformOp::Translate { .. } => return None,
        TransformOp::Scale { x, y } => [x, 0.0, 0.0, y, 0.0, 0.0],
        TransformOp::Rotate(a) => [a.cos(), a.sin(), -a.sin(), a.cos(), 0.0, 0.0],
        TransformOp::Skew { x, y } => [1.0, y.tan(), x.tan(), 1.0, 0.0, 0.0],
        TransformOp::Matrix { a, b, c, d, e, f } => [a, b, c, d, e, f],
        TransformOp::Translate3d { .. }
        | TransformOp::Scale3d { .. }
        | TransformOp::Rotate3d { .. }
        | TransformOp::Perspective(_)
        | TransformOp::Matrix3d(_) => return None,
    })
}

fn mul(l: [f32; 6], r: [f32; 6]) -> [f32; 6] {
    [
        l[0] * r[0] + l[2] * r[1],
        l[1] * r[0] + l[3] * r[1],
        l[0] * r[2] + l[2] * r[3],
        l[1] * r[2] + l[3] * r[3],
        l[0] * r[4] + l[2] * r[5] + l[4],
        l[1] * r[4] + l[3] * r[5] + l[5],
    ]
}

fn op_text(op: &TransformOp) -> String {
    match *op {
        TransformOp::Translate { x, y } => format!("translate({}, {})", lp(x), lp(y)),
        TransformOp::Scale { x, y } => format!("scale({}, {})", num(x), num(y)),
        TransformOp::Rotate(a) => format!("rotate({})", degrees(a)),
        TransformOp::Skew { x, y } => format!("skew({}, {})", degrees(x), degrees(y)),
        TransformOp::Matrix { a, b, c, d, e, f } => format!("matrix({}, {}, {}, {}, {}, {})", num(a), num(b), num(c), num(d), num(e), num(f)),
        TransformOp::Translate3d { x, y, z } => format!("translate3d({}, {}, {})", lp(x), lp(y), px(z)),
        TransformOp::Scale3d { x, y, z } => format!("scale3d({}, {}, {})", num(x), num(y), num(z)),
        TransformOp::Rotate3d { x, y, z, angle } => format!("rotate3d({}, {}, {}, {})", num(x), num(y), num(z), degrees(angle)),
        TransformOp::Perspective(d) => format!("perspective({})", px(d)),
        TransformOp::Matrix3d(m) => format!("matrix3d({})", m.iter().map(|v| num(*v)).collect::<Vec<_>>().join(", ")),
    }
}

/// The function list as written (what an animation interpolates from), `none` when empty.
fn transform_list(ops: &[TransformOp]) -> String {
    if ops.is_empty() { "none".into() } else { ops.iter().map(op_text).collect::<Vec<_>>().join(" ") }
}

/// The matrix of the whole list; a percentage in a translate needs the box, so it stays a function (`ve_paint::resolved_text` has the box).
pub fn transform_text(ops: &[TransformOp]) -> String {
    if ops.is_empty() {
        return "none".into();
    }
    let mut acc = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for op in ops {
        match op_matrix(op) {
            Some(m) => acc = mul(acc, m),
            None => return transform_list(ops),
        }
    }
    format!("matrix({})", acc.iter().map(|v| num(*v)).collect::<Vec<_>>().join(", "))
}

pub fn origin_text(o: Origin) -> String {
    let depth = if o.z == 0.0 { String::new() } else { format!(" {}", px(o.z)) };
    format!("{} {}{depth}", lp(o.x), lp(o.y))
}

fn decoration_line(l: TextDecorationLine) -> String {
    let words: Vec<&str> =
        [(l.underline, "underline"), (l.overline, "overline"), (l.line_through, "line-through")].iter().filter(|(on, _)| *on).map(|(_, w)| *w).collect();
    if words.is_empty() { "none".into() } else { words.join(" ") }
}

fn numeric_features(f: NumericFeatures) -> String {
    let names = [
        (f.lining, "lining-nums"),
        (f.oldstyle, "oldstyle-nums"),
        (f.proportional, "proportional-nums"),
        (f.tabular, "tabular-nums"),
        (f.slashed_zero, "slashed-zero"),
    ];
    let on: Vec<&str> = names.iter().filter(|(set, _)| *set).map(|(_, n)| *n).collect();
    if on.is_empty() { "normal".into() } else { on.join(" ") }
}

fn ligatures(l: Ligatures) -> String {
    let kinds =
        [(l.common, "common-ligatures"), (l.discretionary, "discretionary-ligatures"), (l.historical, "historical-ligatures"), (l.contextual, "contextual")];
    if kinds.iter().all(|(on, _)| *on == Some(false)) {
        return "none".into();
    }
    let set: Vec<String> = kinds.iter().filter_map(|(on, name)| on.map(|on| if on { name.to_string() } else { format!("no-{name}") })).collect();
    if set.is_empty() { "normal".into() } else { set.join(" ") }
}

fn css<T: ToCss>(v: &T) -> String {
    v.to_css_string(PrinterOptions::default()).unwrap_or_default()
}

fn list<T>(items: &[T], one: impl Fn(&T) -> String) -> String {
    items.iter().map(one).collect::<Vec<_>>().join(", ")
}

fn seconds(ms: f32) -> String {
    format!("{}s", num(ms / 1000.0))
}

fn repeat_axis(a: RepeatAxis) -> &'static str {
    match a {
        RepeatAxis::Repeat => "repeat",
        RepeatAxis::NoRepeat => "no-repeat",
        RepeatAxis::Round => "round",
    }
}

fn size_side(s: SizeSide) -> String {
    match s {
        SizeSide::Auto => "auto".into(),
        SizeSide::Lp(l) => lp(l),
    }
}

/// Minimal box shorthand: top right bottom left to the shortest equal form.
fn four(t: String, r: String, b: String, l: String) -> String {
    if l == r && t == b && t == r {
        t
    } else if l == r && t == b {
        format!("{t} {r}")
    } else if l == r {
        format!("{t} {r} {b}")
    } else {
        format!("{t} {r} {b} {l}")
    }
}

impl ComputedStyle {
    /// The value of one longhand as `getComputedStyle` prints it, except a transform, which keeps its function list.
    pub fn longhand_text(&self, l: Longhand) -> String {
        match l {
            Longhand::Transform => transform_list(&self.transform),
            other => self.computed_longhand(other),
        }
    }

    fn computed_longhand(&self, l: Longhand) -> String {
        let cx = self.color;
        match l {
            Longhand::Display => self.display.as_css().into(),
            Longhand::Position => self.position.as_css().into(),
            Longhand::BoxSizing => self.box_sizing.as_css().into(),
            Longhand::OverflowX => self.overflow_x.as_css().into(),
            Longhand::OverflowY => self.overflow_y.as_css().into(),
            Longhand::Top => lpa(self.top),
            Longhand::Right => lpa(self.right),
            Longhand::Bottom => lpa(self.bottom),
            Longhand::Left => lpa(self.left),
            Longhand::Width => size(self.width),
            Longhand::Height => size(self.height),
            Longhand::MinWidth => size(self.min_width),
            Longhand::MinHeight => size(self.min_height),
            Longhand::MaxWidth => size(self.max_width),
            Longhand::MaxHeight => size(self.max_height),
            Longhand::MarginTop => lpa(self.margin_top),
            Longhand::MarginRight => lpa(self.margin_right),
            Longhand::MarginBottom => lpa(self.margin_bottom),
            Longhand::MarginLeft => lpa(self.margin_left),
            Longhand::PaddingTop => lp(self.padding_top),
            Longhand::PaddingRight => lp(self.padding_right),
            Longhand::PaddingBottom => lp(self.padding_bottom),
            Longhand::PaddingLeft => lp(self.padding_left),
            Longhand::BorderTopWidth => px(self.border_top_width),
            Longhand::BorderRightWidth => px(self.border_right_width),
            Longhand::BorderBottomWidth => px(self.border_bottom_width),
            Longhand::BorderLeftWidth => px(self.border_left_width),
            Longhand::BorderTopStyle => self.border_top_style.as_css().into(),
            Longhand::BorderRightStyle => self.border_right_style.as_css().into(),
            Longhand::BorderBottomStyle => self.border_bottom_style.as_css().into(),
            Longhand::BorderLeftStyle => self.border_left_style.as_css().into(),
            Longhand::BorderTopColor => rgba_text(self.resolve_color(self.border_top_color)),
            Longhand::BorderRightColor => rgba_text(self.resolve_color(self.border_right_color)),
            Longhand::BorderBottomColor => rgba_text(self.resolve_color(self.border_bottom_color)),
            Longhand::BorderLeftColor => rgba_text(self.resolve_color(self.border_left_color)),
            Longhand::OutlineWidth => px(self.outline_width),
            Longhand::OutlineStyle => self.outline_style.as_css().into(),
            Longhand::OutlineColor => rgba_text(self.resolve_color(self.outline_color)),
            Longhand::OutlineOffset => px(self.outline_offset),
            Longhand::BorderTopLeftRadius => corner(self.border_top_left_radius),
            Longhand::BorderTopRightRadius => corner(self.border_top_right_radius),
            Longhand::BorderBottomRightRadius => corner(self.border_bottom_right_radius),
            Longhand::BorderBottomLeftRadius => corner(self.border_bottom_left_radius),
            Longhand::RowGap => gap(self.row_gap),
            Longhand::ColumnGap => gap(self.column_gap),
            Longhand::FlexDirection => self.flex_direction.as_css().into(),
            Longhand::FlexWrap => self.flex_wrap.as_css().into(),
            Longhand::FlexGrow => num(self.flex_grow),
            Longhand::FlexShrink => num(self.flex_shrink),
            Longhand::FlexBasis => size(self.flex_basis),
            Longhand::Order => self.order.to_string(),
            Longhand::AlignItems => self.align_items.as_css().into(),
            Longhand::AlignSelf => self.align_self.as_css().into(),
            Longhand::AlignContent => self.align_content.as_css().into(),
            Longhand::JustifyItems => self.justify_items.as_css().into(),
            Longhand::JustifySelf => self.justify_self.as_css().into(),
            Longhand::JustifyContent => self.justify_content.as_css().into(),
            Longhand::AspectRatio => self.aspect_ratio.map_or_else(|| "auto".into(), num),
            Longhand::GridTemplateColumns => or(&self.grid_template_columns, "none"),
            Longhand::GridTemplateRows => or(&self.grid_template_rows, "none"),
            Longhand::GridAutoColumns => or(&self.grid_auto_columns, "auto"),
            Longhand::GridAutoRows => or(&self.grid_auto_rows, "auto"),
            Longhand::GridAutoFlow => self.grid_auto_flow.as_css().into(),
            Longhand::GridRowStart => or(&self.grid_row_start, "auto"),
            Longhand::GridRowEnd => or(&self.grid_row_end, "auto"),
            Longhand::GridColumnStart => or(&self.grid_column_start, "auto"),
            Longhand::GridColumnEnd => or(&self.grid_column_end, "auto"),
            Longhand::FontFamily => list(&self.font_family, |n| family(n)),
            Longhand::FontSize => px(self.font_size),
            Longhand::FontWeight => num(self.font_weight),
            Longhand::FontStyle => self.font_style.as_css().into(),
            Longhand::LetterSpacing => {
                if self.letter_spacing == 0.0 {
                    "normal".into()
                } else {
                    px(self.letter_spacing)
                }
            }
            Longhand::LineHeight => match self.line_height {
                LineHeight::Normal => "normal".into(),
                LineHeight::Number(n) => px(n * self.font_size),
                LineHeight::Px(v) => px(v),
            },
            Longhand::WordSpacing => {
                if self.word_spacing == 0.0 {
                    "normal".into()
                } else {
                    px(self.word_spacing)
                }
            }
            Longhand::FontStretch => format!("{}%", num(self.font_stretch)),
            Longhand::FontVariationSettings => match self.font_variation_settings.as_slice() {
                [] => "normal".into(),
                list => list.iter().map(|v| format!("\"{}\" {}", String::from_utf8_lossy(&v.tag), num(v.value))).collect::<Vec<_>>().join(", "),
            },
            Longhand::VerticalAlign => match self.vertical_align {
                VerticalAlign::Baseline => "baseline".into(),
                VerticalAlign::Sub => "sub".into(),
                VerticalAlign::Super => "super".into(),
                VerticalAlign::TextTop => "text-top".into(),
                VerticalAlign::TextBottom => "text-bottom".into(),
                VerticalAlign::Middle => "middle".into(),
                VerticalAlign::Top => "top".into(),
                VerticalAlign::Bottom => "bottom".into(),
                VerticalAlign::Shift(v) => lp(v),
            },
            Longhand::TextDecorationLine => decoration_line(self.text_decoration_line),
            Longhand::TextDecorationStyle => self.text_decoration_style.as_css().into(),
            Longhand::TextDecorationColor => rgba_text(self.resolve_color(self.text_decoration_color)),
            Longhand::TextDecorationThickness => match self.text_decoration_thickness {
                DecorationThickness::Auto => "auto".into(),
                DecorationThickness::FromFont => "from-font".into(),
                DecorationThickness::Px(v) => px(v),
            },
            Longhand::TextUnderlineOffset => match self.text_underline_offset {
                UnderlineOffset::Auto => "auto".into(),
                UnderlineOffset::Px(v) => px(v),
            },
            Longhand::TextDecorationSkipInk => self.text_decoration_skip_ink.as_css().into(),
            Longhand::WhiteSpaceCollapse => self.white_space_collapse.as_css().into(),
            Longhand::TextWrapMode => self.text_wrap_mode.as_css().into(),
            Longhand::WillChange => {
                if self.will_change.is_empty() {
                    "auto".into()
                } else {
                    self.will_change.join(", ")
                }
            }
            Longhand::Contain => match self.contain {
                Containment { size: true, layout: true, style: true, paint: true, .. } => "strict".into(),
                Containment { size: false, inline_size: false, layout: true, style: true, paint: true } => "content".into(),
                c => {
                    let words = [(c.size, "size"), (c.inline_size, "inline-size"), (c.layout, "layout"), (c.style, "style"), (c.paint, "paint")];
                    let set: Vec<_> = words.into_iter().filter_map(|(on, w)| on.then_some(w)).collect();
                    if set.is_empty() { "none".into() } else { set.join(" ") }
                }
            },
            Longhand::TextWrapStyle => self.text_wrap_style.as_css().into(),
            Longhand::TextAlign => self.text_align.as_css().into(),
            Longhand::TextTransform => self.text_transform.as_css().into(),
            Longhand::WordBreak => self.word_break.as_css().into(),
            Longhand::OverflowWrap => self.overflow_wrap.as_css().into(),
            Longhand::FontVariantNumeric => numeric_features(self.font_variant_numeric),
            Longhand::FontVariantLigatures => ligatures(self.font_variant_ligatures),
            Longhand::FontFeatureSettings => {
                if self.font_feature_settings.is_empty() {
                    "normal".into()
                } else {
                    list(&self.font_feature_settings, |f| format!("\"{}\" {}", String::from_utf8_lossy(&f.tag), f.value))
                }
            }
            Longhand::Color => rgba_text(self.color),
            Longhand::Opacity => num(self.opacity),
            Longhand::Transform => transform_text(&self.transform),
            Longhand::Translate => match self.translate {
                None => "none".into(),
                Some((x, y, z)) if z != 0.0 => format!("{} {} {}", lp(x), lp(y), px(z)),
                Some((x, y, _)) if y == LengthPercentage::ZERO => lp(x),
                Some((x, y, _)) => format!("{} {}", lp(x), lp(y)),
            },
            Longhand::Rotate => match self.rotate {
                None => "none".into(),
                Some(AxisAngle { x, y, z, angle }) if x == 0.0 && y == 0.0 && z > 0.0 => degrees(angle),
                Some(AxisAngle { x, y, z, angle }) => format!("{} {} {} {}", num(x), num(y), num(z), degrees(angle)),
            },
            Longhand::Scale => match self.scale {
                None => "none".into(),
                Some((x, y, z)) if z != 1.0 => format!("{} {} {}", num(x), num(y), num(z)),
                Some((x, y, _)) if x == y => num(x),
                Some((x, y, _)) => format!("{} {}", num(x), num(y)),
            },
            Longhand::Perspective => self.perspective.map_or_else(|| "none".into(), px),
            Longhand::PerspectiveOrigin => origin_text(self.perspective_origin),
            Longhand::TransformStyle => self.transform_style.as_css().into(),
            Longhand::BackfaceVisibility => self.backface_visibility.as_css().into(),
            Longhand::TransformOrigin => origin_text(self.transform_origin),
            Longhand::Filter => filters(&self.filter, cx),
            Longhand::BackdropFilter => filters(&self.backdrop_filter, cx),
            Longhand::TextShadow => {
                if self.text_shadow.is_empty() {
                    "none".into()
                } else {
                    list(&self.text_shadow, |s| text_shadow(s, cx))
                }
            }
            Longhand::BoxShadow => {
                if self.box_shadow.is_empty() {
                    "none".into()
                } else {
                    list(&self.box_shadow, |s| shadow(s, cx))
                }
            }
            Longhand::ClipPath => match &self.clip_path {
                None => "none".into(),
                Some(ClipPath::Css(c)) => css(c),
                Some(ClipPath::Path(d)) => format!("path(\"{d}\")"),
            },
            Longhand::MixBlendMode => self.mix_blend_mode.as_css().into(),
            Longhand::Isolation => self.isolation.as_css().into(),
            Longhand::PointerEvents => self.pointer_events.as_css().into(),
            Longhand::ZIndex => self.z_index.map_or_else(|| "auto".into(), |z| z.to_string()),
            Longhand::Visibility => self.visibility.as_css().into(),
            Longhand::Content => match &self.content {
                Content::Normal => "normal".into(),
                Content::None => "none".into(),
                Content::Items(items) => {
                    let part = |i: &ContentItem| match i {
                        ContentItem::Text(t) => {
                            let mut s = String::new();
                            let _ = cssparser::serialize_string(t, &mut s);
                            s
                        }
                        ContentItem::Attr(name, _) => format!("attr({name})"),
                        ContentItem::Quote(q) => q.as_css().into(),
                    };
                    items.iter().map(part).collect::<Vec<_>>().join(" ")
                }
            },
            Longhand::Quotes => self.quotes.as_css().into(),
            Longhand::ListStyleType => list_style_type_text(&self.list_style_type),
            Longhand::ListStylePosition => self.list_style_position.as_css().into(),
            Longhand::TextOverflow => self.text_overflow.as_css().into(),
            Longhand::BackgroundClip => list(&self.background_clip, |v| v.as_css().into()),
            Longhand::TextFillColor => rgba_text(self.resolve_color(self.text_fill_color)),
            Longhand::TextStrokeWidth => px(self.text_stroke_width),
            Longhand::TextStrokeColor => rgba_text(self.resolve_color(self.text_stroke_color)),
            Longhand::PaintOrder => self.paint_order.as_css().into(),
            Longhand::BackgroundColor => rgba_text(self.resolve_color(self.background_color)),
            Longhand::BackgroundImage => {
                if self.background_image.is_empty() {
                    "none".into()
                } else {
                    list(&self.background_image, |i| with_rgb_colors(&css(i), self.color))
                }
            }
            Longhand::BackgroundPositionX => list(&self.background_position_x, |l| lp(*l)),
            Longhand::BackgroundPositionY => list(&self.background_position_y, |l| lp(*l)),
            Longhand::BackgroundSize => list(&self.background_size, |s| match s {
                BackgroundSize::Cover => "cover".into(),
                BackgroundSize::Contain => "contain".into(),
                BackgroundSize::Explicit(a, b) => format!("{} {}", size_side(*a), size_side(*b)),
            }),
            Longhand::BackgroundRepeat => {
                list(&self.background_repeat, |r| if r.x == r.y { repeat_axis(r.x).to_string() } else { format!("{} {}", repeat_axis(r.x), repeat_axis(r.y)) })
            }
            Longhand::MaskImage => {
                if self.mask_image.is_empty() {
                    "none".into()
                } else {
                    list(&self.mask_image, |i| with_rgb_colors(&css(i), self.color))
                }
            }
            Longhand::MaskPosition => list(&self.mask_position, |o| format!("{} {}", lp(o.x), lp(o.y))),
            Longhand::MaskSize => list(&self.mask_size, |s| match s {
                BackgroundSize::Cover => "cover".into(),
                BackgroundSize::Contain => "contain".into(),
                BackgroundSize::Explicit(a, b) => format!("{} {}", size_side(*a), size_side(*b)),
            }),
            Longhand::MaskRepeat => {
                list(&self.mask_repeat, |r| if r.x == r.y { repeat_axis(r.x).to_string() } else { format!("{} {}", repeat_axis(r.x), repeat_axis(r.y)) })
            }
            Longhand::MaskMode => list(&self.mask_mode, |v| v.as_css().into()),
            Longhand::MaskComposite => list(&self.mask_composite, |v| v.as_css().into()),
            Longhand::MaskClip => list(&self.mask_clip, |v| v.as_css().into()),
            Longhand::MaskOrigin => list(&self.mask_origin, |v| v.as_css().into()),
            Longhand::ObjectPosition => format!("{} {}", lp(self.object_position.x), lp(self.object_position.y)),
            Longhand::Fill => paint(&self.fill, cx),
            Longhand::Stroke => paint(&self.stroke, cx),
            Longhand::StrokeWidth => px(self.stroke_width),
            Longhand::FillOpacity => num(self.fill_opacity),
            Longhand::FillRule => self.fill_rule.as_css().into(),
            Longhand::StrokeOpacity => num(self.stroke_opacity),
            Longhand::StrokeMiterlimit => num(self.stroke_miterlimit),
            Longhand::StopColor => rgba_text(self.resolve_color(self.stop_color)),
            Longhand::StopOpacity => num(self.stop_opacity),
            Longhand::TextAnchor => self.text_anchor.as_css().into(),
            Longhand::DominantBaseline => self.dominant_baseline.as_css().into(),
            Longhand::StrokeLinecap => self.stroke_linecap.as_css().into(),
            Longhand::StrokeLinejoin => self.stroke_linejoin.as_css().into(),
            Longhand::StrokeDasharray => {
                if self.stroke_dasharray.is_empty() {
                    "none".into()
                } else {
                    list(&self.stroke_dasharray, |v| px(*v))
                }
            }
            Longhand::StrokeDashoffset => px(self.stroke_dashoffset),
            Longhand::ImageRendering => self.image_rendering.as_css().into(),
            Longhand::ObjectFit => self.object_fit.as_css().into(),
            Longhand::AnimationName => {
                if self.animation_name.is_empty() {
                    "none".into()
                } else {
                    self.animation_name.join(", ")
                }
            }
            Longhand::AnimationDuration => list(&self.animation_duration, |v| seconds(*v)),
            Longhand::AnimationDelay => list(&self.animation_delay, |v| seconds(*v)),
            Longhand::AnimationTimingFunction => list(&self.animation_timing_function, TimingFunction::text),
            Longhand::AnimationIterationCount => list(&self.animation_iteration_count, |v| if v.is_infinite() { "infinite".into() } else { num(*v) }),
            Longhand::AnimationDirection => list(&self.animation_direction, |v| v.as_css().into()),
            Longhand::AnimationFillMode => list(&self.animation_fill_mode, |v| v.as_css().into()),
            Longhand::AnimationPlayState => list(&self.animation_play_state, |v| v.as_css().into()),
        }
    }

    /// The text of any property name a script may ask `getComputedStyle` for: a longhand, a custom property or a shorthand.
    /// `None` for a name that is none of those.
    pub fn computed_text(&self, name: &str) -> Option<String> {
        if name.starts_with("--") {
            return self.custom(name).map(str::to_string);
        }
        if let Some(l) = Longhand::from_name(name) {
            return Some(self.computed_longhand(l));
        }
        if let Some(names) = super::alias::longhands(name) {
            let mut values = names.iter().map(|n| self.computed_text(n)).collect::<Option<Vec<String>>>()?;
            values.dedup();
            return Some(values.join(" "));
        }
        let get = |n: &str| Longhand::from_name(n).map(|l| self.computed_longhand(l));
        let sides = |prefix: &str, suffix: &str| -> Option<String> {
            Some(four(
                get(&format!("{prefix}-top{suffix}"))?,
                get(&format!("{prefix}-right{suffix}"))?,
                get(&format!("{prefix}-bottom{suffix}"))?,
                get(&format!("{prefix}-left{suffix}"))?,
            ))
        };
        match name {
            "list-style" => Some(format!("{} none {}", get("list-style-position")?, get("list-style-type")?)),
            "white-space" => Some(super::alias::white_space_text(self.white_space_collapse, self.text_wrap_mode)),
            "text-wrap" => Some(match (self.text_wrap_mode, self.text_wrap_style) {
                (mode, TextWrapStyle::Auto) => mode.as_css().into(),
                (TextWrapMode::Wrap, style) => style.as_css().into(),
                (TextWrapMode::NoWrap, style) => format!("nowrap {}", style.as_css()),
            }),
            "margin" | "padding" => sides(name, ""),
            "inset" => Some(four(get("top")?, get("right")?, get("bottom")?, get("left")?)),
            "border-width" => sides("border", "-width"),
            "border-style" => sides("border", "-style"),
            "border-color" => sides("border", "-color"),
            "border-radius" => Some(radius_shorthand(self)),
            "gap" => {
                let (r, c) = (get("row-gap")?, get("column-gap")?);
                Some(if r == c { r } else { format!("{r} {c}") })
            }
            "overflow" => {
                let (x, y) = (get("overflow-x")?, get("overflow-y")?);
                Some(if x == y { x } else { format!("{x} {y}") })
            }
            "flex" => Some(format!("{} {} {}", get("flex-grow")?, get("flex-shrink")?, get("flex-basis")?)),
            "font" => Some(self.font_shorthand()),
            "outline" => Some(format!("{} {} {}", get("outline-color")?, get("outline-style")?, get("outline-width")?)),
            "border-top" | "border-right" | "border-bottom" | "border-left" => {
                Some(format!("{} {} {}", get(&format!("{name}-width"))?, get(&format!("{name}-style"))?, get(&format!("{name}-color"))?))
            }
            // Not drawn, so it can only hold what it holds undeclared.
            _ => super::noop::undeclared(name).map(|t| t.replace("currentcolor", &rgba_text(self.color))),
        }
    }

    /// The `font` shorthand as a canvas font string: style, weight, size, family.
    pub fn font_shorthand(&self) -> String {
        let style = match self.font_style {
            FontStyle::Normal => None,
            other => Some(other.as_css().to_string()),
        };
        let line = match self.line_height {
            LineHeight::Normal => String::new(),
            _ => format!("/{}", self.computed_longhand(Longhand::LineHeight)),
        };
        let size = format!("{}{line}", px(self.font_size));
        [style, Some(num(self.font_weight)), Some(size), Some(self.computed_longhand(Longhand::FontFamily))].into_iter().flatten().collect::<Vec<_>>().join(" ")
    }

    /// Every name `computed_text` answers for, in a stable order: the longhands, then the custom properties.
    pub fn computed_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Longhand::ALL.iter().map(|l| l.name().to_string()).collect();
        names.extend(
            ["margin", "padding", "inset", "border-width", "border-style", "border-color", "border-radius", "gap", "overflow", "flex", "font"]
                .map(String::from),
        );
        names.extend(self.custom.keys().cloned());
        names
    }
}

fn or(text: &str, empty: &str) -> String {
    if text.is_empty() { empty.to_string() } else { text.to_string() }
}

fn gap(v: LengthPercentage) -> String {
    if v == LengthPercentage::ZERO { "normal".into() } else { lp(v) }
}

fn corner(c: CornerRadius) -> String {
    if c.x == c.y { lp(c.x) } else { format!("{} {}", lp(c.x), lp(c.y)) }
}

fn radius_shorthand(s: &ComputedStyle) -> String {
    let corners = [s.border_top_left_radius, s.border_top_right_radius, s.border_bottom_right_radius, s.border_bottom_left_radius];
    let xs = four(lp(corners[0].x), lp(corners[1].x), lp(corners[2].x), lp(corners[3].x));
    if corners.iter().all(|c| c.x == c.y) {
        return xs;
    }
    format!("{xs} / {}", four(lp(corners[0].y), lp(corners[1].y), lp(corners[2].y), lp(corners[3].y)))
}

fn paint(p: &Paint, cx: Rgba) -> String {
    match p {
        Paint::None => "none".into(),
        Paint::Color(ColorValue::Current) => rgba_text(cx),
        Paint::Color(ColorValue::Rgba(c)) => rgba_text(*c),
        Paint::Url(u) => format!("url(\"{u}\")"),
    }
}

fn list_style_type_text(v: &ListStyleType) -> String {
    let keyword = match v {
        ListStyleType::None => "none",
        ListStyleType::Disc => "disc",
        ListStyleType::Circle => "circle",
        ListStyleType::Square => "square",
        ListStyleType::Decimal => "decimal",
        ListStyleType::DecimalLeadingZero => "decimal-leading-zero",
        ListStyleType::LowerAlpha => "lower-alpha",
        ListStyleType::LowerLatin => "lower-latin",
        ListStyleType::UpperAlpha => "upper-alpha",
        ListStyleType::UpperLatin => "upper-latin",
        ListStyleType::LowerRoman => "lower-roman",
        ListStyleType::UpperRoman => "upper-roman",
        ListStyleType::Text(t) => {
            let mut s = String::new();
            let _ = cssparser::serialize_string(t, &mut s);
            return s;
        }
    };
    keyword.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StyleSources;
    use crate::typed::StyleEngine;
    use ve_dom::Document;

    fn style_of(css: &str, html: &str) -> ComputedStyle {
        let doc = Document::parse(&format!("<style>{css}</style>{html}"));
        let engine = StyleEngine::new(StyleSources { sheets: vec![css.to_string()] });
        let map = engine.resolve(&doc);
        let id = doc.get_element_by_id("a").unwrap();
        map.get(id).unwrap().clone()
    }

    #[test]
    fn lengths_colours_and_numbers_print_like_chrome() {
        let s = style_of(
            "#a{font-size:50px;letter-spacing:-0.02em;margin:1em 2rem;width:50%;color:#0c1a14;background-color:rgba(70,160,112,.3);line-height:1.5;opacity:.5}",
            "<div id=a>x</div>",
        );
        assert_eq!(s.computed_text("letter-spacing").unwrap(), "-1px");
        assert_eq!(s.computed_text("margin").unwrap(), "50px 32px");
        assert_eq!(s.computed_text("width").unwrap(), "50%");
        assert_eq!(s.computed_text("color").unwrap(), "rgb(12, 26, 20)");
        assert_eq!(s.computed_text("background-color").unwrap(), "rgba(70, 160, 112, 0.3)");
        assert_eq!(s.computed_text("line-height").unwrap(), "75px");
        assert_eq!(s.computed_text("opacity").unwrap(), "0.5");
    }

    #[test]
    fn transform_is_a_matrix_and_translate_a_pair() {
        let s = style_of("#a{transform:translate(10px,20px) scale(2);translate:5px 6px;rotate:90deg}", "<div id=a>x</div>");
        assert_eq!(s.computed_text("transform").unwrap(), "matrix(2, 0, 0, 2, 10, 20)");
        assert_eq!(s.longhand_text(Longhand::Transform), "translate(10px, 20px) scale(2, 2)");
        assert_eq!(s.computed_text("translate").unwrap(), "5px 6px");
        assert_eq!(s.computed_text("rotate").unwrap(), "90deg");
    }

    #[test]
    fn font_shorthand_reads_as_a_canvas_font() {
        let s = style_of("#a{font-weight:800;font-size:32.4px;font-style:italic;font-family:\"Hanken Grotesk\", sans-serif}", "<div id=a>x</div>");
        assert_eq!(s.computed_text("font").unwrap(), "italic 800 32.4px \"Hanken Grotesk\", sans-serif");
    }

    #[test]
    fn gap_radius_and_custom_properties() {
        let s = style_of("#a{gap:4px 8px;border-radius:10px 20px / 5px;--beat-2:1.5em}", "<div id=a>x</div>");
        assert_eq!(s.computed_text("row-gap").unwrap(), "4px");
        assert_eq!(s.computed_text("column-gap").unwrap(), "8px");
        assert_eq!(s.computed_text("gap").unwrap(), "4px 8px");
        assert_eq!(s.computed_text("border-radius").unwrap(), "10px 20px / 5px");
        assert_eq!(s.computed_text("--beat-2").unwrap(), "1.5em");
    }

    #[test]
    fn animation_longhands_print_as_lists() {
        let s = style_of("#a{animation: in .8s linear 100ms 2 alternate both, other 1s infinite}", "<div id=a>x</div>");
        assert_eq!(s.computed_text("animation-name").unwrap(), "in, other");
        assert_eq!(s.computed_text("animation-duration").unwrap(), "0.8s, 1s");
        assert_eq!(s.computed_text("animation-delay").unwrap(), "0.1s, 0s");
        assert_eq!(s.computed_text("animation-iteration-count").unwrap(), "2, infinite");
        assert_eq!(s.computed_text("animation-fill-mode").unwrap(), "both, none");
    }
}
