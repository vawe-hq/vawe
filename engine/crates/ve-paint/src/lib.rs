//! Display list: what to draw, in paint order, with no pixels. `build_display_list` turns layout + styles into it;
//! ve-comp (or the `vello` feature's `scene` module) turns it into pixels.

#[cfg(feature = "vello")]
pub mod scene;

use ve_dom::NodeId;
use ve_layout::{GlyphRun, LayoutTree, Rect};
use ve_style::{Property, Rgba, StyleMap};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f64; 6]);

impl Affine {
    pub const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Brush {
    Solid(Rgba),
    Linear { start: (f32, f32), end: (f32, f32), stops: Vec<GradientStop> },
    Radial { center: (f32, f32), radius: f32, stops: Vec<GradientStop> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    PlusLighter,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Blur(f32),
    DropShadow { dx: f32, dy: f32, blur: f32, color: Rgba },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Rect { rect: Rect, radii: CornerRadii },
    /// `clip-path` basic shapes and paths, as an SVG path string in page pixels.
    Path(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayerParams {
    pub opacity: f32,
    pub blend: BlendMode,
    pub transform: Affine,
    pub clip: Option<Clip>,
    pub filters: Vec<Filter>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DisplayItem {
    FillRect { rect: Rect, radii: CornerRadii, brush: Brush },
    StrokeRect { rect: Rect, radii: CornerRadii, width: f32, brush: Brush },
    BoxShadow { rect: Rect, radii: CornerRadii, dx: f32, dy: f32, blur: f32, spread: f32, color: Rgba, inset: bool },
    Text { node: NodeId, run: GlyphRun, brush: Brush },
    /// An inline `<svg>`: drawn through usvg and vello_svg.
    Svg { node: NodeId, rect: Rect },
    PushLayer(LayerParams),
    PopLayer,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayList {
    pub width: u32,
    pub height: u32,
    /// The canvas colour under everything (the root background).
    pub background: Rgba,
    pub items: Vec<DisplayItem>,
}

/// M0: the canvas background from the document element's (or body's) computed `background-color`, no items.
pub fn build_display_list(layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32) -> DisplayList {
    let background = layout
        .root
        .and_then(|r| styles.get(layout.get(r).node))
        .and_then(|s| s.color(Property::BackgroundColor))
        .unwrap_or(Rgba::TRANSPARENT);
    DisplayList { width, height, background, items: vec![] }
}
