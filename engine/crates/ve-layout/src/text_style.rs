//! The computed style of a text item as parley reads it: fonts, variations, features, line height, vertical align.

use parley::{LineHeight, VerticalAlign};
use ve_style::typed::{self as css, ComputedStyle};

/// `font-optical-sizing: auto` (the only value ve-style takes): Blink sets a font's `opsz` axis to the font size in px.
pub(crate) fn optical_size(size: f32) -> parley::FontVariations<'static> {
    parley::FontVariations::Source(format!("\"opsz\" {size}").into())
}

/// A text item's variations: Blink's `opsz` first, then `font-variation-settings`, which CSS Fonts 4 applies after
/// weight, width and optical size, so its axes win.
pub(crate) fn variation_source(size: f32, settings: &[css::FontVariation]) -> String {
    let mut source = format!("\"opsz\" {size}");
    for v in settings {
        let _ = std::fmt::Write::write_fmt(&mut source, format_args!(", \"{}\" {}", String::from_utf8_lossy(&v.tag), v.value));
    }
    source
}

/// What parley needs for one text item.
#[derive(Clone, Debug)]
pub(crate) struct TextStyle {
    pub family: String,
    pub size: f32,
    pub weight: f32,
    pub italic: bool,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    /// `font-stretch` in percent of normal width.
    pub font_stretch: f32,
    pub line_height: LineHeightSpec,
    pub word_break: parley::WordBreak,
    pub overflow_anywhere: bool,
    /// `font-feature-settings` source; empty when none applies.
    pub features: String,
    /// `FontVariations` source: optical size and `font-variation-settings`.
    pub variations: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LineHeightSpec {
    Normal,
    Number(f32),
    Px(f32),
}

impl TextStyle {
    pub fn of(cs: &ComputedStyle) -> TextStyle {
        let (word_break, word_break_anywhere) = match cs.word_break() {
            css::WordBreak::Normal => (parley::WordBreak::Normal, false),
            css::WordBreak::KeepAll => (parley::WordBreak::KeepAll, false),
            css::WordBreak::BreakAll => (parley::WordBreak::BreakAll, false),
            css::WordBreak::BreakWord => (parley::WordBreak::Normal, true),
        };
        TextStyle {
            family: crate::fonts::pin_generics(cs.font_family()),
            size: cs.font_size(),
            weight: cs.font_weight(),
            italic: match cs.font_style() {
                css::FontStyle::Normal => false,
                css::FontStyle::Italic | css::FontStyle::Oblique => true,
            },
            letter_spacing: cs.letter_spacing(),
            word_spacing: cs.word_spacing(),
            font_stretch: cs.font_stretch(),
            line_height: match cs.line_height() {
                css::LineHeight::Normal => LineHeightSpec::Normal,
                css::LineHeight::Number(n) => LineHeightSpec::Number(n),
                css::LineHeight::Px(v) => LineHeightSpec::Px(v),
            },
            word_break,
            overflow_anywhere: word_break_anywhere
                || match cs.overflow_wrap() {
                    css::OverflowWrap::Normal => false,
                    css::OverflowWrap::Anywhere | css::OverflowWrap::BreakWord => true,
                },
            features: feature_source(cs),
            variations: variation_source(cs.font_size(), cs.font_variation_settings()),
        }
    }

    /// The `::marker` style of list item `cs`: its own text style with Chrome's `font-variant-numeric: tabular-nums`.
    pub fn marker(cs: &ComputedStyle) -> TextStyle {
        let mut style = TextStyle::of(cs);
        style.features = ["\"tnum\" 1", &style.features].iter().filter(|f| !f.is_empty()).copied().collect::<Vec<_>>().join(", ");
        style
    }

    /// Every field, floats as their bits and strings with their length, so two styles share a key only when they are equal.
    pub fn write_key(&self, k: &mut String) {
        use std::fmt::Write;
        let lh = match self.line_height {
            LineHeightSpec::Normal => (0, 0),
            LineHeightSpec::Number(n) => (1, n.to_bits()),
            LineHeightSpec::Px(v) => (2, v.to_bits()),
        };
        let _ = write!(
            k,
            "{}:{}:{:x}:{:x}:{}:{:x}:{:x}:{:x}:{}.{:x}:{:?}:{}:{}:{}:{}:{}",
            self.family.len(),
            self.family,
            self.size.to_bits(),
            self.weight.to_bits(),
            self.italic as u8,
            self.letter_spacing.to_bits(),
            self.word_spacing.to_bits(),
            self.font_stretch.to_bits(),
            lh.0,
            lh.1,
            self.word_break,
            self.overflow_anywhere as u8,
            self.features.len(),
            self.features,
            self.variations.len(),
            self.variations
        );
    }

    pub fn line_height(&self) -> LineHeight {
        // Blink keeps a line height as a LayoutUnit, a whole number of 1/64 px, rounded to nearest.
        let layout_unit = |px: f32| (px * 64.0).round() / 64.0;
        match self.line_height {
            LineHeightSpec::Normal => LineHeight::MetricsRelative(1.0),
            LineHeightSpec::Number(n) => LineHeight::Absolute(layout_unit(n * self.size)),
            LineHeightSpec::Px(v) => LineHeight::Absolute(layout_unit(v)),
        }
    }
}

/// `vertical-align` for parley. A percentage is of the element's own line height.
pub(crate) fn parley_vertical_align(cs: &ComputedStyle) -> VerticalAlign {
    match cs.vertical_align() {
        css::VerticalAlign::Baseline => VerticalAlign::BASELINE,
        css::VerticalAlign::Sub => VerticalAlign::SUB,
        css::VerticalAlign::Super => VerticalAlign::SUPER,
        css::VerticalAlign::TextTop => VerticalAlign::TEXT_TOP,
        css::VerticalAlign::TextBottom => VerticalAlign::TEXT_BOTTOM,
        css::VerticalAlign::Middle => VerticalAlign::MIDDLE,
        css::VerticalAlign::Top => VerticalAlign::TOP,
        css::VerticalAlign::Bottom => VerticalAlign::BOTTOM,
        css::VerticalAlign::Shift(lp) => {
            let line_height = match cs.line_height() {
                css::LineHeight::Number(n) => Some(n * cs.font_size()),
                css::LineHeight::Px(v) => Some(v),
                css::LineHeight::Normal => None,
            };
            match line_height {
                Some(h) => VerticalAlign::length(lp.resolve(h)),
                None if lp.is_px_only() => VerticalAlign::length(lp.px),
                None => {
                    ve_dom::diag::unsupported("vertical-align", "<percentage>", "a percentage needs a line-height that is not `normal`");
                    VerticalAlign::BASELINE
                }
            }
        }
    }
}

/// The `font-variant-*` features, then `font-feature-settings`, which wins because it comes last.
pub(crate) fn feature_source(cs: &ComputedStyle) -> String {
    let n = cs.font_variant_numeric();
    let numeric = [(n.tabular, "tnum"), (n.proportional, "pnum"), (n.lining, "lnum"), (n.oldstyle, "onum"), (n.slashed_zero, "zero")];
    let mut tags: Vec<(&[u8], u32)> = numeric.iter().filter(|(on, _)| *on).map(|(_, tag)| (tag.as_bytes(), 1)).collect();
    let l = cs.font_variant_ligatures();
    let ligatures: [(Option<bool>, &[&str]); 4] =
        [(l.common, &["liga", "clig"]), (l.discretionary, &["dlig"]), (l.historical, &["hlig"]), (l.contextual, &["calt"])];
    for (on, names) in ligatures {
        if let Some(on) = on {
            tags.extend(names.iter().map(|tag| (tag.as_bytes(), u32::from(on))));
        }
    }
    tags.extend(cs.font_feature_settings().iter().map(|f| (&f.tag[..], f.value)));
    tags.iter().map(|(tag, value)| format!("\"{}\" {value}", String::from_utf8_lossy(tag))).collect::<Vec<_>>().join(", ")
}
