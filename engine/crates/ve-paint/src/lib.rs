//! Display list: what to draw, in paint order, with no pixels. `build_display_list` turns layout + styles into it;
//! ve-comp (or the `vello` feature's `scene` module) turns it into pixels.

mod build;
mod convert;
mod resample;
pub mod transform3d;
pub mod image;
#[cfg(test)]
mod testing;
#[cfg(feature = "vello")]
pub mod scene;

use std::sync::Arc;
use ve_dom::NodeId;
pub use ve_image::{Image, ImageCache, SvgImage};
pub use ve_layout::{GlyphRun, Rect, outline};
use ve_style::Rgba;

pub use build::{build_display_list, build_display_list_with_doc, build_display_list_with_files, build_display_list_with_images};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f64; 6]);

impl Affine {
    pub const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// `self` applied after `rhs` (matrix product `self * rhs`).
    pub fn then_after(self, rhs: Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = rhs.0;
        Affine([a * a2 + c * b2, b * a2 + d * b2, a * c2 + c * d2, b * c2 + d * d2, a * e2 + c * f2 + e, b * e2 + d * f2 + f])
    }

    pub fn translate(x: f64, y: f64) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn is_identity(&self) -> bool {
        self.0 == Affine::IDENTITY.0
    }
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
    /// `ratio` is the vertical radius over `radius`, so an ellipse is one radius and a ratio.
    Radial { center: (f32, f32), radius: f32, ratio: f32, stops: Vec<GradientStop> },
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
    /// Relative to the parent layer; it moves the clip and everything drawn until the matching `PopLayer`.
    pub transform: Affine,
    /// In this layer's own coordinates (after `transform`).
    pub clip: Option<Clip>,
    pub filters: Vec<Filter>,
    /// Force a real compositing group (`isolation: isolate`, or a context that holds a blended child).
    pub isolate: bool,
    /// A 3D transform that is not affine. The compositor draws the layer's content into its own texture, then maps the texture
    /// onto the parent plane through `matrix`; `transform` is identity and `clip` and `filters` are empty then.
    pub projection: Option<Projection>,
}

/// A layer drawn flat and mapped with perspective, as Chrome draws an element with a 3D transform and no `preserve-3d`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    /// Page pixels to parent pixels, row-major 3x3 over `(x, y, 1)`. Points with a `w` at or below zero are behind the viewer.
    pub matrix: [f64; 9],
    /// The part of the layer that is drawn, in page pixels before `matrix`.
    pub bounds: Rect,
}

impl Default for LayerParams {
    fn default() -> Self {
        LayerParams { opacity: 1.0, blend: BlendMode::Normal, transform: Affine::IDENTITY, clip: None, filters: vec![], isolate: false, projection: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DisplayItem {
    FillRect { rect: Rect, radii: CornerRadii, brush: Brush },
    StrokeRect { rect: Rect, radii: CornerRadii, width: f32, brush: Brush },
    BoxShadow { rect: Rect, radii: CornerRadii, dx: f32, dy: f32, blur: f32, spread: f32, color: Rgba, inset: bool },
    Text { node: NodeId, run: GlyphRun, brush: Brush },
    /// An inline `<svg>`: drawn through usvg and vello_svg.
    Svg { node: NodeId, rect: Rect, markup: Arc<str> },
    /// A raster picture of `dest` size at `dest`, repeated along the axes that ask, clipped to `clip` with `radii`.
    Picture { clip: Rect, radii: CornerRadii, image: Arc<ve_image::RasterImage>, dest: Rect, repeat_x: bool, repeat_y: bool },
    /// Where the page's files are: an inline `<svg>` that holds an `<image href>` loads it from here. First item of a list.
    Resources(Arc<ImageCache>),
    /// Pixels a script drew on a `<canvas>`, stretched over its content box.
    Image { node: NodeId, rect: Rect, image: Arc<RasterImage> },
    PushLayer(LayerParams),
    PopLayer,
}

/// Premultiplied RGBA8 pixels. `serial` names the content: two images with the same serial are the same pixels.
#[derive(Clone, Debug)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub serial: u64,
    pub rgba: Vec<u8>,
}

impl PartialEq for RasterImage {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.serial == other.serial
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DisplayList {
    pub width: u32,
    pub height: u32,
    /// The canvas colour under everything (the root background).
    pub background: Rgba,
    pub items: Vec<DisplayItem>,
}

