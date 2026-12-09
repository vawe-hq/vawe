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
}

impl Default for LengthCtx {
    fn default() -> Self {
        LengthCtx { font_size: 16.0, root_font_size: 16.0, vw: 1920.0, vh: 1080.0 }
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
