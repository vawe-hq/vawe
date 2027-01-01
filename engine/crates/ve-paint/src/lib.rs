//! Display list: what to draw, in paint order, with no pixels. `build_display_list` turns layout + styles into it;
//! ve-comp (or the `vello` feature's `scene` module) turns it into pixels.

mod border;
mod build;
mod client;
mod clips;
mod convert;
mod dash;

/// Skia's `kMaxSigma` (SkBlurImageFilter.cpp): Chrome blurs no wider than this, in device pixels.
const MAX_BLUR_SIGMA: f64 = 532.0;

/// The deviation in device pixels of a filter blur of `css` pixels.
pub fn blur_sigma(css: f32, scale: f64) -> f32 {
    (f64::from(css) * scale).min(MAX_BLUR_SIGMA) as f32
}

/// How far past the target's edges a filtered layer has to be drawn: what is off screen still blurs into the frame.
/// A multiple of 16, so that the buffers keep their sizes while a radius animates.
pub fn filter_margin(filters: &[Filter], [a, b, c, d, ..]: [f64; 6]) -> u32 {
    let scale = (a * d - b * c).abs().sqrt();
    let reach: f64 = filters
        .iter()
        .map(|f| match f {
            Filter::Blur(r) => 3.0 * f64::from(blur_sigma(*r, scale)),
            Filter::DropShadow { dx, dy, sigma, .. } => 3.0 * f64::from(blur_sigma(*sigma, scale)) + scale * f64::from(dx.abs().max(dy.abs())),
            Filter::Matrix(_) | Filter::Svg(_) => 0.0,
        })
        .sum();
    ((reach / 16.0).ceil() * 16.0).min(1024.0) as u32
}
mod decoration;
pub mod image;
mod planes;
mod resample;
#[cfg(feature = "vello")]
pub mod reuse;
#[cfg(feature = "vello")]
pub mod scene;
pub mod shadow;
#[cfg(feature = "vello")]
mod shapes;
pub mod svgfilter;
#[cfg(test)]
mod testing;
pub mod transform3d;

use std::sync::Arc;
use ve_dom::NodeId;
pub use ve_image::{Image, ImageCache, SvgImage};
pub use ve_layout::{GlyphRun, Rect, outline};
use ve_style::Rgba;

pub use build::{build_display_list, build_display_list_with_doc, build_display_list_with_files, build_display_list_with_images};
pub use client::{Quad, SvgShapes, bounds, client_quad, client_text_rects, resolved_text, scroll_size};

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

/// The two radii of one corner: horizontal `x`, vertical `y`. A corner with a zero radius is square.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub x: f32,
    pub y: f32,
}

impl Corner {
    pub const fn circle(r: f32) -> Corner {
        Corner { x: r, y: r }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CornerRadii {
    pub top_left: Corner,
    pub top_right: Corner,
    pub bottom_right: Corner,
    pub bottom_left: Corner,
}

impl CornerRadii {
    pub const fn circular(r: f32) -> CornerRadii {
        CornerRadii { top_left: Corner::circle(r), top_right: Corner::circle(r), bottom_right: Corner::circle(r), bottom_left: Corner::circle(r) }
    }

    pub fn corners(&self) -> [Corner; 4] {
        [self.top_left, self.top_right, self.bottom_right, self.bottom_left]
    }

    pub fn is_square(&self) -> bool {
        self.corners().iter().all(|c| c.x <= 0.0 || c.y <= 0.0)
    }

    /// Every corner is a quarter circle or square.
    pub fn is_circular(&self) -> bool {
        self.corners().iter().all(|c| c.x <= 0.0 || c.y <= 0.0 || c.x == c.y)
    }

    /// Every corner is the same quarter circle, or every corner is square.
    pub fn is_uniform(&self) -> bool {
        self.is_square() || (self.is_circular() && self.corners().iter().all(|c| *c == self.top_left))
    }

    /// The largest radius of any corner, along either axis.
    pub fn max_radius(&self) -> f32 {
        self.corners().iter().fold(0.0, |m, c| m.max(c.x).max(c.y))
    }

    /// Every radius reduced by `by`, not below zero: the radii of an inner edge, `by` inside the outer one.
    pub fn shrunk(&self, by: f32) -> CornerRadii {
        let s = |c: Corner| Corner { x: (c.x - by).max(0.0), y: (c.y - by).max(0.0) };
        CornerRadii { top_left: s(self.top_left), top_right: s(self.top_right), bottom_right: s(self.bottom_right), bottom_left: s(self.bottom_left) }
    }

    /// `rect` and these corners with each side moved in by `by` (top, right, bottom, left). A square corner stays square.
    pub fn inset(&self, rect: Rect, by: [f32; 4]) -> (Rect, CornerRadii) {
        let [t, r, b, l] = by;
        let s = |c: Corner, x: f32, y: f32| {
            if c.x > 0.0 && c.y > 0.0 { Corner { x: (c.x - x).max(0.0), y: (c.y - y).max(0.0) } } else { Corner { x: 0.0, y: 0.0 } }
        };
        let inner = Rect { x: rect.x + l, y: rect.y + t, w: (rect.w - l - r).max(0.0), h: (rect.h - t - b).max(0.0) };
        (
            inner,
            CornerRadii {
                top_left: s(self.top_left, l, t),
                top_right: s(self.top_right, r, t),
                bottom_right: s(self.bottom_right, r, b),
                bottom_left: s(self.bottom_left, l, b),
            },
        )
    }

    /// `rect` and these corners grown by `by` on every side. A square corner stays square, and a corner smaller than `by`
    /// grows less (css-backgrounds-3 5.2.3, "corner shaping" of a spread shadow).
    pub fn outset(&self, rect: Rect, by: f32) -> (Rect, CornerRadii) {
        if by <= 0.0 {
            return self.inset(rect, [-by; 4]);
        }
        let grown = |r: f32| if r >= by { r + by } else { r + by * (1.0 + (r / by - 1.0).powi(3)) };
        let s = |c: Corner| if c.x > 0.0 && c.y > 0.0 { Corner { x: grown(c.x), y: grown(c.y) } } else { Corner { x: 0.0, y: 0.0 } };
        let outer = Rect { x: rect.x - by, y: rect.y - by, w: rect.w + 2.0 * by, h: rect.h + 2.0 * by };
        (outer, CornerRadii { top_left: s(self.top_left), top_right: s(self.top_right), bottom_right: s(self.bottom_right), bottom_left: s(self.bottom_left) })
    }

    /// The outline of `rect` with these corners as an SVG path: a square corner is a line, any other an elliptical arc.
    pub fn svg_path(&self, rect: Rect) -> String {
        let (x0, y0, x1, y1) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
        let r = |c: Corner| if c.x > 0.0 && c.y > 0.0 { (c.x, c.y) } else { (0.0, 0.0) };
        let (tl, tr, br, bl) = (r(self.top_left), r(self.top_right), r(self.bottom_right), r(self.bottom_left));
        let corner = |c: (f32, f32), x: f32, y: f32| if c.0 > 0.0 { format!(" A {} {} 0 0 1 {} {}", c.0, c.1, x, y) } else { format!(" L {x} {y}") };
        let mut d = format!("M {} {}", x0 + tl.0, y0);
        d.push_str(&format!(" L {} {}", x1 - tr.0, y0));
        d.push_str(&corner(tr, x1, y0 + tr.1));
        d.push_str(&format!(" L {} {}", x1, y1 - br.1));
        d.push_str(&corner(br, x1 - br.0, y1));
        d.push_str(&format!(" L {} {}", x0 + bl.0, y1));
        d.push_str(&corner(bl, x0, y1 - bl.1));
        d.push_str(&format!(" L {} {}", x0, y0 + tl.1));
        d.push_str(&corner(tl, x0 + tl.0, y0));
        d.push_str(" Z");
        d
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub offset: f32,
    pub color: Rgba,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Brush {
    Solid(Rgba),
    Linear {
        start: (f32, f32),
        end: (f32, f32),
        stops: Vec<GradientStop>,
        repeat: bool,
    },
    /// `ratio` is the vertical radius over `radius`, so an ellipse is one radius and a ratio.
    Radial {
        center: (f32, f32),
        radius: f32,
        ratio: f32,
        stops: Vec<GradientStop>,
        repeat: bool,
    },
    /// `conic-gradient`: `from` is the start angle in radians clockwise from twelve o'clock; the stops span one turn (0 to 1).
    Conic {
        center: (f32, f32),
        from: f32,
        stops: Vec<GradientStop>,
    },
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
    Hue,
    Saturation,
    Color,
    Luminosity,
    PlusLighter,
    /// Porter-Duff operators of the `mask-composite` stack: the layer is the source, what is under it the destination.
    SourceIn,
    SourceOut,
    Xor,
    /// The group multiplies what is under it by its own alpha: the mask itself.
    DestinationIn,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Blur(f32),
    /// A colour function: `brightness()`, `saturate()` and the rest.
    Matrix(ve_style::ColorMatrix),
    /// Filter Effects 1: the third length is the standard deviation, not a blur radius as in `box-shadow`.
    DropShadow {
        dx: f32,
        dy: f32,
        sigma: f32,
        color: Rgba,
    },
    /// `filter: url(#id)` or an svg `filter` attribute, resolved to its primitives.
    Svg(svgfilter::SvgFilter),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Rect {
        rect: Rect,
        radii: CornerRadii,
    },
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
    /// `backdrop-filter`: what was painted under this layer, filtered and drawn as its first content.
    pub backdrop: Option<Backdrop>,
    /// A backdrop inside this layer reads no further down than the layer's own content.
    pub backdrop_root: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backdrop {
    /// `Blur` and `Matrix` only.
    pub filters: Vec<Filter>,
    /// The border box in the layer's coordinates: the result shows inside it and its blur mirrors at its bounds.
    pub rect: Rect,
    pub radii: CornerRadii,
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
        LayerParams {
            opacity: 1.0,
            blend: BlendMode::Normal,
            transform: Affine::IDENTITY,
            clip: None,
            filters: vec![],
            isolate: false,
            projection: None,
            backdrop: None,
            backdrop_root: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum DisplayItem {
    FillRect {
        rect: Rect,
        radii: CornerRadii,
        brush: Brush,
    },
    StrokeRect {
        rect: Rect,
        radii: CornerRadii,
        width: f32,
        brush: Brush,
    },
    /// Filled by the nonzero rule.
    FillPath {
        path: kurbo::BezPath,
        brush: Brush,
    },
    BoxShadow {
        rect: Rect,
        radii: CornerRadii,
        dx: f32,
        dy: f32,
        blur: f32,
        spread: f32,
        color: Rgba,
        inset: bool,
    },
    /// Glyphs filled with `brush`, or with `stroke` set, their outlines stroked that wide.
    Text {
        node: NodeId,
        run: GlyphRun,
        brush: Brush,
        stroke: Option<f32>,
    },
    /// An inline `<svg>`: drawn through usvg and vello_svg.
    Svg {
        node: NodeId,
        rect: Rect,
        markup: Arc<str>,
    },
    /// A raster picture of `dest` size at `dest`, repeated along the axes that ask, clipped to `clip` with `radii`.
    /// `pixelated` samples the nearest texel (`image-rendering`), here and in `Image`.
    Picture {
        clip: Rect,
        radii: CornerRadii,
        image: Arc<ve_image::RasterImage>,
        dest: Rect,
        repeat_x: bool,
        repeat_y: bool,
        pixelated: bool,
    },
    /// Where the page's files are: an inline `<svg>` that holds an `<image href>` loads it from here. First item of a list.
    Resources(Arc<ImageCache>),
    /// Pixels a script drew on a `<canvas>`, stretched over its content box.
    Image {
        node: NodeId,
        rect: Rect,
        image: Arc<RasterImage>,
        pixelated: bool,
    },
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

impl DisplayList {
    /// The list a rasterizer gets: the same picture with no layer that draws nothing.
    pub fn without_empty_layers(self) -> Self {
        Self { items: clips::drop_empty(self.items), ..self }
    }
}
