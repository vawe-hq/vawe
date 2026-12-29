//! Box tree with rects. `LayoutEngine` is the boundary: DOM + styles + viewport in, `LayoutTree` out.
//! The real engine (taffy for block/flex/grid, parley for text) is `TaffyLayout`, behind the `engine` feature.

#[cfg(feature = "engine")]
mod build;
#[cfg(feature = "engine")]
mod engine;
#[cfg(feature = "engine")]
mod fonts;
mod inline;
#[cfg(feature = "engine")]
mod line;
#[cfg(feature = "engine")]
mod list;
#[cfg(feature = "engine")]
mod map;
#[cfg(feature = "engine")]
pub mod outline;
mod text_part;
mod text_style;

#[cfg(feature = "engine")]
pub use engine::TaffyLayout;
#[cfg(feature = "engine")]
pub use fonts::{load_font_registry, to_sfnt};
#[cfg(feature = "engine")]
pub use line::{LineShaper, ShapedLine};
pub use text_part::TextCluster;

use std::collections::HashMap;
use std::sync::Arc;
use ve_dom::{Document, NodeId};
use ve_style::typed::StyleMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const ZERO: Rect = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoxId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKind {
    Block,
    Inline,
    Flex,
    Grid,
    Text,
    Replaced,
    Svg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FontRef {
    pub blob_id: u64,
    pub index: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionedGlyph {
    pub id: u32,
    pub x: f32,
    pub y: f32,
}

/// Glyphs of one font and size. `x` is the glyph origin and `y` the baseline, in page pixels (the space of `LayoutBox::rect`).
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    pub font: FontRef,
    pub font_size: f32,
    pub glyphs: Vec<PositionedGlyph>,
    /// Variable-font axis coordinates (normalized, as skrifa reads them); empty for a static font.
    pub normalized_coords: Vec<i16>,
    /// Synthetic oblique of a face with no italic: tan of the slant, positive leans right.
    pub skew: f32,
    /// Synthetic bold of a face lighter than asked for: the outward offset of each edge in pixels.
    pub embolden: f32,
}

impl GlyphRun {
    pub fn new(font: FontRef, font_size: f32, glyphs: Vec<PositionedGlyph>) -> Self {
        GlyphRun { font, font_size, glyphs, normalized_coords: Vec::new(), skew: 0.0, embolden: 0.0 }
    }
}

/// Four edge widths in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// One line of a text box, as far as a text decoration reads it. Positions are page pixels; the font metrics are those of the
/// first run on the line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFragment {
    pub x: f32,
    pub w: f32,
    pub baseline: f32,
    /// Ascent and descent of the span's primary font.
    pub ascent: f32,
    pub descent: f32,
    pub underline_offset: f32,
    pub underline_size: f32,
    pub strikethrough_offset: f32,
    pub strikethrough_size: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TextLayout {
    pub runs: Vec<GlyphRun>,
    pub line_rects: Vec<Rect>,
    pub fragments: Vec<TextFragment>,
    /// The text as it is drawn: white space collapsed, `text-transform` applied. Only the text of a node has it.
    pub text: String,
    /// The clusters of `text`, in visual order.
    pub clusters: Vec<TextCluster>,
    /// A `disc`, `circle` or `square` list marker, painted in the text colour.
    pub symbol: Option<Symbol>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SymbolShape {
    Disc,
    Circle,
    Square,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Symbol {
    pub shape: SymbolShape,
    pub rect: Rect,
}

#[derive(Clone, Debug)]
pub struct LayoutBox {
    pub node: NodeId,
    pub kind: BoxKind,
    /// Border box in page pixels, before any transform.
    pub rect: Rect,
    pub parent: Option<BoxId>,
    pub children: Vec<BoxId>,
    /// Glyph runs, set on `BoxKind::Text` boxes. A text box has the text node as `node` and its element as the style owner.
    pub text: Option<TextLayout>,
    pub border: Edges,
    pub padding: Edges,
    /// The border box on each line, set on `BoxKind::Inline` boxes; `rect` is their union.
    pub lines: Vec<Rect>,
}

#[derive(Clone, Debug, Default)]
pub struct LayoutTree {
    pub boxes: Vec<LayoutBox>,
    pub root: Option<BoxId>,
    by_node: HashMap<NodeId, BoxId>,
    /// File bytes of every font a glyph run uses, by `FontRef::blob_id`.
    pub font_data: HashMap<u64, Arc<Vec<u8>>>,
    /// The fonts of every svg element that holds text.
    pub svg_text: HashMap<NodeId, SvgText>,
}

/// How the text of one svg element is drawn: the font files in the order they are needed, and the axis values of all of them.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgText {
    pub fonts: Vec<FontRef>,
    pub variations: String,
    /// The font has no bold or italic of its own, so its outlines are thickened or slanted.
    pub synthetic: bool,
}

impl LayoutTree {
    pub fn push(&mut self, b: LayoutBox) -> BoxId {
        let id = BoxId(self.boxes.len() as u32);
        self.by_node.insert(b.node, id);
        if let Some(p) = b.parent {
            self.boxes[p.0 as usize].children.push(id);
        } else if self.root.is_none() {
            self.root = Some(id);
        }
        self.boxes.push(b);
        id
    }

    pub fn get(&self, id: BoxId) -> &LayoutBox {
        &self.boxes[id.0 as usize]
    }

    pub fn box_of(&self, node: NodeId) -> Option<BoxId> {
        self.by_node.get(&node).copied()
    }

    pub fn font_bytes(&self, font: FontRef) -> Option<&Arc<Vec<u8>>> {
        self.font_data.get(&font.blob_id)
    }

    /// `element.getBoundingClientRect()` before transforms.
    pub fn bounding_rect(&self, node: NodeId) -> Option<Rect> {
        self.box_of(node).map(|b| self.get(b).rect)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("layout failed: {0}")]
    Failed(String),
}

/// Fonts known to the page: filled from `@font-face` and `document.fonts`.
#[derive(Clone, Debug, Default)]
pub struct FontRegistry {
    faces: Vec<FontFace>,
}

#[derive(Clone, Debug)]
pub struct FontFace {
    pub family: String,
    pub weight_min: u16,
    pub weight_max: u16,
    pub italic: bool,
    /// The `@font-face` `font-stretch` range in percent; `None` for `auto`.
    pub stretch: Option<(f32, f32)>,
    pub data: std::sync::Arc<Vec<u8>>,
}

impl FontRegistry {
    pub fn register(&mut self, face: FontFace) {
        self.faces.push(face);
    }

    pub fn faces(&self) -> &[FontFace] {
        &self.faces
    }

    /// `document.fonts.ready`: all faces register synchronously, so it is always ready.
    pub fn ready(&self) -> bool {
        true
    }
}

pub trait LayoutEngine {
    fn layout(&mut self, doc: &Document, styles: &StyleMap, fonts: &FontRegistry, viewport: Viewport) -> Result<LayoutTree, LayoutError>;
}

/// M0 engine: one box, the document element, filling the viewport.
#[derive(Debug, Default)]
pub struct ViewportOnlyLayout;

impl LayoutEngine for ViewportOnlyLayout {
    fn layout(&mut self, doc: &Document, _styles: &StyleMap, _fonts: &FontRegistry, viewport: Viewport) -> Result<LayoutTree, LayoutError> {
        let mut tree = LayoutTree::default();
        if let Some(root) = doc.document_element() {
            let rect = Rect { x: 0.0, y: 0.0, w: viewport.width, h: viewport.height };
            tree.push(LayoutBox {
                node: root,
                kind: BoxKind::Block,
                rect,
                parent: None,
                children: vec![],
                text: None,
                border: Edges::default(),
                padding: Edges::default(),
                lines: vec![],
            });
        }
        Ok(tree)
    }
}

#[cfg(all(test, feature = "engine"))]
mod tests;
