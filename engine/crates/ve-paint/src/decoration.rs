//! `text-decoration` lines of one text box, placed as Blink places them.

use crate::{Brush, CornerRadii, DisplayItem};
use ve_layout::{Rect, TextFragment, TextLayout};
use ve_style::Rgba;
use ve_style::typed::{DecorationThickness, TextDecorationLine, TextDecorationStyle, UnderlineOffset};

/// One decorating box's lines, with the values of that box.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Decoration {
    pub line: TextDecorationLine,
    pub style: TextDecorationStyle,
    pub color: Rgba,
    pub thickness: DecorationThickness,
    pub offset: UnderlineOffset,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Layer {
    /// Underline and overline are drawn under the glyphs.
    UnderGlyphs,
    /// Line-through is drawn over them.
    OverGlyphs,
}

fn thickness(d: &Decoration, font_size: f32, from_font: f32) -> f32 {
    let auto = (font_size / 10.0).max(1.0);
    match d.thickness {
        DecorationThickness::Auto => auto,
        DecorationThickness::FromFont if from_font > 0.0 => from_font.max(1.0),
        DecorationThickness::FromFont => auto,
        DecorationThickness::Px(v) => v.max(0.0),
    }
}

/// The top edge of the first line of each kind, as an offset from the baseline, and the thickness.
fn place(d: &Decoration, frag: &TextFragment, font_size: f32, kind: TextDecorationLine) -> (f32, f32) {
    if kind.underline {
        let t = thickness(d, font_size, frag.underline_size);
        let top = match d.offset {
            UnderlineOffset::Auto => (t / 2.0).ceil().max(1.0),
            UnderlineOffset::Px(v) => v,
        };
        (top, t)
    } else if kind.overline {
        let t = thickness(d, font_size, frag.underline_size);
        (-frag.ascent - t, t)
    } else {
        let t = thickness(d, font_size, frag.strikethrough_size);
        (-(frag.ascent / 3.0) - t / 2.0, t)
    }
}

fn lines(d: &Decoration, kind: TextDecorationLine, frag: &TextFragment, font_size: f32) -> Vec<Rect> {
    let (top, t) = place(d, frag, font_size, kind);
    let first = Rect { x: frag.x, y: frag.baseline + top, w: frag.w, h: t };
    match d.style {
        TextDecorationStyle::Double => {
            let step = if kind.overline { -(t + 1.0) } else { t + 1.0 };
            vec![first, Rect { y: first.y + step, ..first }]
        }
        TextDecorationStyle::Solid => vec![first],
        TextDecorationStyle::Dotted | TextDecorationStyle::Dashed | TextDecorationStyle::Wavy => {
            ve_dom::diag::unsupported("text-decoration-style", match d.style {
                TextDecorationStyle::Dotted => "dotted",
                TextDecorationStyle::Dashed => "dashed",
                _ => "wavy",
            }, "only solid and double lines are drawn");
            Vec::new()
        }
    }
}

/// Pushes the lines of every decorating box for one layer of one text box.
pub(crate) fn paint(items: &mut Vec<DisplayItem>, text: &TextLayout, font_size: f32, decorations: &[Decoration], layer: Layer) {
    let only = |underline, overline, line_through| TextDecorationLine { underline, overline, line_through };
    let kinds: &[TextDecorationLine] = if layer == Layer::UnderGlyphs { &[only(true, false, false), only(false, true, false)] } else { &[only(false, false, true)] };
    for d in decorations.iter().filter(|d| d.color.a > 0) {
        for kind in kinds.iter().filter(|k| (k.underline && d.line.underline) || (k.overline && d.line.overline) || (k.line_through && d.line.line_through)) {
            for frag in &text.fragments {
                for rect in lines(d, *kind, frag, font_size) {
                    items.push(DisplayItem::FillRect { rect, radii: CornerRadii::default(), brush: Brush::Solid(d.color) });
                }
            }
        }
    }
}
