#![allow(dead_code)]
use std::sync::Arc;
use ve_layout::{GlyphRun, PositionedGlyph, Rect};
use ve_style::Rgba;

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

pub fn font_bytes() -> Option<Arc<Vec<u8>>> {
    for p in [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ] {
        if let Ok(b) = std::fs::read(p) {
            return Some(Arc::new(b));
        }
    }
    None
}

pub fn glyph_run(font: &[u8], text: &str, x: f32, baseline: f32, size: f32, blob_id: u64) -> GlyphRun {
    use skrifa::MetadataProvider;
    let f = skrifa::FontRef::new(font).expect("font parses");
    let cmap = f.charmap();
    let metrics = f.glyph_metrics(skrifa::instance::Size::new(size), skrifa::instance::LocationRef::default());
    let mut pen = x;
    let mut glyphs = Vec::new();
    for ch in text.chars() {
        let gid = cmap.map(ch).unwrap_or_default();
        glyphs.push(PositionedGlyph { id: gid.to_u32(), x: pen, y: baseline });
        pen += metrics.advance_width(gid).unwrap_or(size * 0.5);
    }
    GlyphRun { font: ve_layout::FontRef { blob_id, index: 0 }, font_size: size, glyphs }
}

pub fn px(frame: &ve_encode::Frame, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * frame.width + x) * 4) as usize;
    [frame.data[i], frame.data[i + 1], frame.data[i + 2], frame.data[i + 3]]
}

pub fn near(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tol)
}

pub const WHITE: Rgba = Rgba { r: 255, g: 255, b: 255, a: 255 };
pub const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };
