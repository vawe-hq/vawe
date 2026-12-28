//! Text for the canvas: the `font` shorthand, shaped lines from the host, and glyph outlines as paths.

use std::sync::Arc;

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::types::F2Dot14;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::PathBuilder;

#[derive(Clone, Debug, PartialEq)]
pub struct FontSpec {
    pub family: String,
    pub size: f32,
    pub weight: f32,
    pub italic: bool,
    pub letter_spacing: f32,
}

impl Default for FontSpec {
    fn default() -> Self {
        FontSpec { family: "sans-serif".into(), size: 10.0, weight: 400.0, italic: false, letter_spacing: 0.0 }
    }
}

#[derive(Clone, Debug)]
pub struct ShapedRun {
    pub font: Arc<Vec<u8>>,
    pub index: u32,
    pub size: f32,
    pub coords: Vec<i16>,
    /// Glyph id and origin relative to the line origin on the baseline.
    pub glyphs: Vec<(u32, f32, f32)>,
}

#[derive(Clone, Debug, Default)]
pub struct ShapedText {
    pub runs: Vec<ShapedRun>,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
}

pub trait TextShaper {
    fn shape(&mut self, text: &str, font: &FontSpec) -> Option<ShapedText>;
}

fn length_px(tok: &str) -> Option<f32> {
    let t = tok.split('/').next()?;
    let units: [(&str, f32); 6] = [("px", 1.0), ("pt", 4.0 / 3.0), ("rem", 16.0), ("em", 16.0), ("pc", 16.0), ("%", 0.16)];
    for (u, k) in units {
        if let Some(n) = t.strip_suffix(u)
            && let Ok(v) = n.parse::<f32>()
        {
            return Some(v * k);
        }
    }
    None
}

/// The css `font` shorthand: `[style] [variant] [weight] [stretch] size[/line-height] family[, family]`.
pub fn parse_font(text: &str, base: &FontSpec) -> Option<FontSpec> {
    let mut out = FontSpec { letter_spacing: base.letter_spacing, ..FontSpec::default() };
    let mut rest = text.trim();
    loop {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let tok = &rest[..end];
        if tok.is_empty() {
            return None;
        }
        if let Some(px) = length_px(tok) {
            out.size = px;
            rest = rest[end..].trim();
            break;
        }
        match tok.to_ascii_lowercase().as_str() {
            "italic" | "oblique" => out.italic = true,
            "bold" => out.weight = 700.0,
            "bolder" => out.weight = 700.0,
            "lighter" => out.weight = 300.0,
            "normal" | "small-caps" | "condensed" | "expanded" | "semi-condensed" | "semi-expanded" | "ultra-condensed" | "extra-condensed"
            | "extra-expanded" | "ultra-expanded" => {}
            w => out.weight = w.parse::<f32>().ok().filter(|v| (1.0..=1000.0).contains(v))?,
        }
        rest = rest[end..].trim();
    }
    if rest.is_empty() {
        return None;
    }
    out.family = rest.to_string();
    Some(out)
}

struct Pen<'a> {
    pb: &'a mut PathBuilder,
    ox: f32,
    oy: f32,
}

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pb.move_to(self.ox + x, self.oy - y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.pb.line_to(self.ox + x, self.oy - y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.pb.quad_to(self.ox + cx0, self.oy - cy0, self.ox + x, self.oy - y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.pb.cubic_to(self.ox + cx0, self.oy - cy0, self.ox + cx1, self.oy - cy1, self.ox + x, self.oy - y);
    }
    fn close(&mut self) {
        self.pb.close();
    }
}

/// The outline of every glyph of the line, with the line origin at `(x, y)`.
pub fn glyph_path(text: &ShapedText, x: f32, y: f32) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    for run in &text.runs {
        let Ok(font) = FontRef::from_index(&run.font, run.index) else { continue };
        let coords: Vec<F2Dot14> = run.coords.iter().map(|c| F2Dot14::from_bits(*c)).collect();
        let outlines = font.outline_glyphs();
        for (gid, gx, gy) in &run.glyphs {
            let Some(outline) = outlines.get(GlyphId::new(*gid)) else { continue };
            let settings = DrawSettings::unhinted(Size::new(run.size), LocationRef::new(&coords));
            let _ = outline.draw(settings, &mut Pen { pb: &mut pb, ox: x + gx, oy: y + gy });
        }
    }
    pb.finish()
}
