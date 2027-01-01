//! One line of text shaped on its own, for callers that draw text outside the layout tree (the canvas 2d context).

use std::sync::Arc;

use parley::{FontStyle, FontWeight, StyleProperty, TextWrapMode, WhiteSpaceCollapse};

use crate::build::Env;
use crate::{FontRegistry, GlyphRun, PositionedGlyph};

/// Glyph positions are relative to the line origin on the baseline.
#[derive(Clone, Debug)]
pub struct ShapedLine {
    pub runs: Vec<(GlyphRun, Arc<Vec<u8>>)>,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
}

pub struct LineShaper {
    env: Env,
}

impl Default for LineShaper {
    fn default() -> Self {
        Self::new()
    }
}

impl LineShaper {
    pub fn new() -> Self {
        LineShaper { env: Env::new() }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shape(&mut self, fonts: &FontRegistry, text: &str, family: &str, size: f32, weight: f32, italic: bool, letter_spacing: f32) -> Option<ShapedLine> {
        self.env.sync_fonts(fonts);
        let env = &mut self.env;
        let names: Vec<String> = family.split(',').map(|f| f.trim().trim_matches(['"', '\'']).to_string()).collect();
        let stack = crate::fonts::pin_generics(&names);
        let mut builder = env.layout_cx.ranged_builder(&mut env.font_cx, text, 1.0, true);
        builder.push_default(StyleProperty::FontFamily(stack.as_str().into()));
        builder.push_default(StyleProperty::FontSize(size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
        builder.push_default(StyleProperty::FontVariations(crate::text_style::optical_size(size)));
        builder.push_default(StyleProperty::FontStyle(if italic { FontStyle::Italic } else { FontStyle::Normal }));
        builder.push_default(StyleProperty::LetterSpacing(letter_spacing));
        builder.push_default(StyleProperty::WhiteSpaceCollapse(WhiteSpaceCollapse::Preserve));
        builder.push_default(StyleProperty::TextWrapMode(TextWrapMode::NoWrap));
        let mut layout = builder.build(text);
        layout.break_all_lines(None);
        let mut out = ShapedLine { runs: Vec::new(), width: layout.full_width(), ascent: 0.0, descent: 0.0 };
        for line in layout.lines() {
            let m = line.metrics();
            let base = m.baseline;
            for item in line.items() {
                if let parley::PositionedLayoutItem::GlyphRun(gr) = item {
                    let run = gr.run();
                    if out.runs.is_empty() {
                        let rm = run.font_metrics();
                        out.ascent = rm.ascent;
                        out.descent = rm.descent;
                    }
                    let font = run.font();
                    let blob_id = font.data.id();
                    let bytes = env.font_bytes.entry(blob_id).or_insert_with(|| Arc::new(font.data.as_ref().to_vec())).clone();
                    for c in run.visual_clusters() {
                        crate::fonts::note_missing(&c, &text[c.text_range()], &stack);
                    }
                    let glyphs = gr.positioned_glyphs().map(|g| PositionedGlyph { id: g.id, x: g.x, y: g.y - base }).collect();
                    let mut r = GlyphRun::new(crate::FontRef { blob_id, index: font.index }, run.font_size(), glyphs);
                    r.normalized_coords = run.normalized_coords().iter().map(|c| c.to_bits()).collect();
                    let synth = run.synthesis();
                    (r.skew, r.embolden) = crate::outline::synthesis(synth.skew(), synth.embolden(), run.font_size());
                    out.runs.push((r, bytes));
                }
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generic_family_is_the_pinned_font_as_it_is_in_layout() {
        let mut shaper = LineShaper::new();
        let mut glyphs = |family: &str, text: &str| -> Vec<(u64, u32)> {
            let line = shaper.shape(&FontRegistry::default(), text, family, 40.0, 400.0, false, 0.0).unwrap();
            line.runs.iter().flat_map(|(run, _)| run.glyphs.iter().map(|g| (run.font.blob_id, g.id))).collect()
        };
        for (generic, pinned) in [("monospace", "VE Mono"), ("Absent, monospace", "VE Mono"), ("sans-serif", "VE Sans"), ("serif", "VE Serif")] {
            assert_eq!(glyphs(generic, "done! Ag"), glyphs(pinned, "done! Ag"), "{generic}");
        }
        assert!(glyphs("monospace", "\u{273f}").iter().all(|(_, id)| *id != 0), "the flower sign draws an empty box");
    }

    #[test]
    fn a_letter_no_font_has_is_a_warning_in_canvas_text() {
        let _ = ve_dom::diag::take_problems();
        LineShaper::new().shape(&FontRegistry::default(), "a\u{378} b", "monospace", 40.0, 400.0, false, 0.0).unwrap();
        let said = ve_dom::diag::take_problems();
        assert!(said.len() == 1 && said[0].starts_with("warning: ") && said[0].contains("U+0378"), "{said:?}");
    }
}
