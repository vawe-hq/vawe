//! Length context and colour parsing.

use lightningcss::traits::Parse;
use lightningcss::values::color::CssColor;

use crate::Rgba;

/// What a length unit needs to become pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LengthCtx {
    pub font_size: f32,
    pub root_font_size: f32,
    pub vw: f32,
    pub vh: f32,
    /// The font-relative units of the element's own font, in px.
    pub font: FontUnits,
}

/// `ch` (the advance of "0"), `ex` (x-height) and `cap` (cap height) in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontUnits {
    pub ch: f32,
    pub ex: f32,
    pub cap: f32,
}

impl FontUnits {
    /// The css fallbacks for a font that lacks a metric, and for a cascade run without fonts.
    pub fn fallback(font_size: f32) -> Self {
        FontUnits { ch: font_size * 0.5, ex: font_size * 0.5, cap: font_size * 0.7 }
    }
}

impl Default for LengthCtx {
    fn default() -> Self {
        LengthCtx { font_size: 16.0, root_font_size: 16.0, vw: 1920.0, vh: 1080.0, font: FontUnits::fallback(16.0) }
    }
}

/// Colour text to sRGB. `currentcolor` takes `current`.
pub fn parse_color(text: &str, current: Rgba) -> Option<Rgba> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("currentcolor") {
        return Some(current);
    }
    to_rgba(&CssColor::parse_string(t).ok()?)
}

pub fn to_rgba(c: &CssColor) -> Option<Rgba> {
    match c.to_rgb().ok()? {
        CssColor::RGBA(c) => Some(Rgba::new(c.red, c.green, c.blue, c.alpha)),
        _ => None,
    }
}
