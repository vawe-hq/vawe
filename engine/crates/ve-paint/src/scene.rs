//! DisplayList to vello::Scene. Layers with a css filter cannot be a vello layer (vello has no blur), so they
//! become `FilterPass`es: the layer's content is drawn into its own scene, the compositor blurs it on the GPU,
//! and the main scene draws the result back as an image at the layer's place in paint order.

use crate::reuse::same_scene;
use crate::shadow::Blurred;
use crate::transform3d::{Homography, LayerRaster, Warp, plan_layer, warp};
use crate::{Affine, Backdrop, BlendMode, Brush, Clip, CornerRadii, DisplayItem, DisplayList, Filter, LayerParams, blur_sigma};
use kurbo::{BezPath, Join, PathEl, Point, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke};
use peniko::{BlendMode as PBlend, Blob, Color, Compose, Fill, FontData, Gradient, ImageAlphaType, ImageData, ImageFormat, Mix};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use vello::Scene;

/// Font bytes by the `blob_id` that layout puts in `FontRef`.
#[derive(Default, Clone)]
pub struct FontTable {
    fonts: HashMap<u64, FontData>,
}

impl FontTable {
    pub fn insert(&mut self, blob_id: u64, data: Arc<Vec<u8>>, index: u32) {
        let blob = Blob::new(Arc::new(ArcBytes(data)));
        self.fonts.insert(blob_id, FontData::new(blob, index));
    }

    pub fn get(&self, blob_id: u64) -> Option<&FontData> {
        self.fonts.get(&blob_id)
    }
}

struct ArcBytes(Arc<Vec<u8>>);

/// The stroke of `-webkit-text-stroke`: centred, mitred like Skia's default.
fn text_outline(width: f32) -> Stroke {
    Stroke::new(width as f64).with_join(Join::Miter).with_miter_limit(4.0)
}

fn glyph_bez(path: &[crate::outline::PathEl], x: f64, y: f64) -> kurbo::BezPath {
    use crate::outline::PathEl as E;
    let p = |q: [f32; 2]| (x + q[0] as f64, y + q[1] as f64);
    let mut b = kurbo::BezPath::new();
    for el in path {
        match *el {
            E::MoveTo(a) => b.move_to(p(a)),
            E::LineTo(a) => b.line_to(p(a)),
            E::QuadTo(c, a) => b.quad_to(p(c), p(a)),
            E::CurveTo(c, d, a) => b.curve_to(p(c), p(d), p(a)),
            E::Close => b.close_path(),
        }
    }
    b
}

impl AsRef<[u8]> for ArcBytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FilterOp {
    Blur {
        sigma: f32,
    },
    Matrix(ve_style::ColorMatrix),
    DropShadow {
        dx: f32,
        dy: f32,
        sigma: f32,
        color: [f32; 4],
    },
    Svg(SvgOp),
    /// Fill the whole texture with the `[x, y, w, h]` part of it, mirrored at that part's bounds.
    Mirror([u32; 4]),
}

/// An svg filter on a pass: the compositor runs its primitives on the pass's pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct SvgOp {
    pub filter: crate::svgfilter::SvgFilter,
    /// Filter user space to the pass texture's pixels.
    pub to_texture: [f64; 6],
}

/// One layer that needs a GPU filter. `scene` draws the layer at the origin of a `width` x `height` texture.
pub struct FilterPass {
    pub scene: Scene,
    pub width: u32,
    pub height: u32,
    /// Where the result lands on the canvas.
    pub origin: (u32, u32),
    pub ops: Vec<FilterOp>,
    /// The main scene (or a later pass) draws this image; the compositor binds its texture to it.
    pub image: ImageData,
}

/// What a warp samples: a layer's content drawn by vello, or the pixels of a picture.
pub enum WarpSource {
    Scene(Box<Scene>),
    /// Premultiplied pixels of a `<canvas>` or `<video>` frame.
    Canvas(Arc<crate::RasterImage>),
    /// Straight-alpha pixels of a decoded picture.
    Picture(Arc<ve_image::RasterImage>),
}

impl WarpSource {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Scene(a), Self::Scene(b)) => same_scene(a.encoding(), b.encoding(), |_| true),
            (Self::Canvas(a), Self::Canvas(b)) => Arc::ptr_eq(a, b),
            (Self::Picture(a), Self::Picture(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// A source resampled through a homography by the compositor's own shader (`ve_comp::warp`): a projected layer, or a picture,
/// whose bilinear filtering must not depend on where vello's atlas puts it.
pub struct WarpPass {
    pub source: WarpSource,
    pub source_size: (u32, u32),
    /// `region` is quantised; `image` has its size.
    pub warp: Warp,
    pub repeat: (bool, bool),
    /// Nearest texel in place of bilinear.
    pub nearest: bool,
    /// Premultiplied; the compositor binds its texture to it.
    pub image: ImageData,
}

pub enum Pass {
    Filter(Box<FilterPass>),
    Warp(WarpPass),
}

pub struct ScenePlan {
    pub scene: Scene,
    /// Inner passes come before the passes that use them.
    pub passes: Vec<Pass>,
    /// Glyph runs skipped because the font was not in the `FontTable`.
    pub missing_fonts: u32,
    /// What the plan could not draw as written.
    pub problems: Vec<String>,
}

const QUANT: f64 = 64.0;

enum Kind {
    Neutral,
    Layer,
    Filter { params: LayerParams, margin: f64 },
    Project { params: LayerParams, plan: Option<LayerRaster>, at: usize },
}

struct Frame {
    tf: kurbo::Affine,
    kind: Kind,
    bbox: Option<Rect>,
}

pub struct SceneBuilder {
    pub fonts: FontTable,
    svg_cache: HashMap<Arc<str>, Option<Scene>>,
    images: HashMap<(usize, u32, u32), ImageData>,
    warp_images: HashMap<(usize, u32, u32), ImageData>,
    resources: Arc<ve_image::ImageCache>,
    glyphs: crate::outline::GlyphCache,
    shadows: crate::shadow::ShadowCache,
}

impl Default for SceneBuilder {
    fn default() -> Self {
        Self::new()
    }
}

fn kaffine(a: Affine) -> kurbo::Affine {
    kurbo::Affine::new(a.0)
}

fn color(c: ve_style::Rgba, alpha: f32) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, (c.a as f32 * alpha).round().clamp(0.0, 255.0) as u8)
}

fn rect_of(r: ve_layout::Rect) -> Rect {
    Rect::new(r.x as f64, r.y as f64, (r.x + r.w) as f64, (r.y + r.h) as f64)
}

/// A rounded rectangle: kurbo's own for circular corners, a path for elliptical ones.
enum RRect {
    Round(RoundedRect),
    Path(BezPath),
}

impl Shape for RRect {
    type PathElementsIter<'iter> = std::vec::IntoIter<PathEl>;

    fn path_elements(&self, tolerance: f64) -> Self::PathElementsIter<'_> {
        match self {
            RRect::Round(r) => r.path_elements(tolerance).collect::<Vec<_>>().into_iter(),
            RRect::Path(p) => p.elements().to_vec().into_iter(),
        }
    }

    fn area(&self) -> f64 {
        match self {
            RRect::Round(r) => r.area(),
            RRect::Path(p) => p.area(),
        }
    }

    fn perimeter(&self, accuracy: f64) -> f64 {
        match self {
            RRect::Round(r) => r.perimeter(accuracy),
            RRect::Path(p) => p.perimeter(accuracy),
        }
    }

    fn winding(&self, pt: Point) -> i32 {
        match self {
            RRect::Round(r) => r.winding(pt),
            RRect::Path(p) => p.winding(pt),
        }
    }

    fn bounding_box(&self) -> Rect {
        match self {
            RRect::Round(r) => r.bounding_box(),
            RRect::Path(p) => p.bounding_box(),
        }
    }
}

fn rrect(r: Rect, c: CornerRadii) -> RRect {
    if c.is_circular() {
        let radius = |c: crate::Corner| c.x.min(c.y) as f64;
        return RRect::Round(RoundedRect::from_rect(
            r,
            RoundedRectRadii::new(radius(c.top_left), radius(c.top_right), radius(c.bottom_right), radius(c.bottom_left)),
        ));
    }
    let svg = c.svg_path(crate::Rect { x: r.x0 as f32, y: r.y0 as f32, w: r.width() as f32, h: r.height() as f32 });
    RRect::Path(BezPath::from_svg(&svg).expect("CornerRadii::svg_path writes a well formed path"))
}

fn blend(b: BlendMode) -> PBlend {
    let mix = match b {
        BlendMode::Normal | BlendMode::PlusLighter => Mix::Normal,
        BlendMode::Multiply => Mix::Multiply,
        BlendMode::Screen => Mix::Screen,
        BlendMode::Overlay => Mix::Overlay,
        BlendMode::Darken => Mix::Darken,
        BlendMode::Lighten => Mix::Lighten,
        BlendMode::ColorDodge => Mix::ColorDodge,
        BlendMode::ColorBurn => Mix::ColorBurn,
        BlendMode::HardLight => Mix::HardLight,
        BlendMode::SoftLight => Mix::SoftLight,
        BlendMode::Difference => Mix::Difference,
        BlendMode::Exclusion => Mix::Exclusion,
        BlendMode::Hue => Mix::Hue,
        BlendMode::Saturation => Mix::Saturation,
        BlendMode::Color => Mix::Color,
        BlendMode::Luminosity => Mix::Luminosity,
        BlendMode::SourceIn | BlendMode::SourceOut | BlendMode::Xor | BlendMode::DestinationIn => Mix::Normal,
    };
    let compose = match b {
        BlendMode::PlusLighter => Compose::PlusLighter,
        BlendMode::SourceIn => Compose::SrcIn,
        BlendMode::SourceOut => Compose::SrcOut,
        BlendMode::Xor => Compose::Xor,
        BlendMode::DestinationIn => Compose::DestIn,
        BlendMode::Normal
        | BlendMode::Multiply
        | BlendMode::Screen
        | BlendMode::Overlay
        | BlendMode::Darken
        | BlendMode::Lighten
        | BlendMode::ColorDodge
        | BlendMode::ColorBurn
        | BlendMode::HardLight
        | BlendMode::SoftLight
        | BlendMode::Difference
        | BlendMode::Exclusion
        | BlendMode::Hue
        | BlendMode::Saturation
        | BlendMode::Color
        | BlendMode::Luminosity => Compose::SrcOver,
    };
    PBlend::new(mix, compose)
}

fn gradient_brush(b: &Brush, alpha: f32) -> (peniko::Brush, Option<kurbo::Affine>) {
    let stops = |s: &[crate::GradientStop]| -> Vec<(f32, Color)> {
        let mut out: Vec<(f32, Color)> = s.iter().map(|g| (g.offset, color(g.color, alpha))).collect();
        if let Some(&(off, col)) = out.first()
            && off > 0.0
        {
            out.insert(0, (0.0, col));
        }
        if let Some(&(off, col)) = out.last()
            && off < 1.0
        {
            out.push((1.0, col));
        }
        out
    };
    match b {
        Brush::Solid(c) => (peniko::Brush::Solid(color(*c, alpha)), None),
        Brush::Linear { start, end, stops: s, repeat } => {
            let g = Gradient::new_linear((start.0 as f64, start.1 as f64), (end.0 as f64, end.1 as f64))
                .with_interpolation_alpha_space(peniko::InterpolationAlphaSpace::Premultiplied)
                .with_extend(if *repeat { peniko::Extend::Repeat } else { peniko::Extend::Pad })
                .with_stops(stops(s).as_slice());
            (peniko::Brush::Gradient(g), None)
        }
        Brush::Radial { center, radius, ratio, stops: s, repeat } => {
            let (cx, cy) = (center.0 as f64, center.1 as f64);
            let g = Gradient::new_radial((cx, cy), *radius)
                .with_interpolation_alpha_space(peniko::InterpolationAlphaSpace::Premultiplied)
                .with_extend(if *repeat { peniko::Extend::Repeat } else { peniko::Extend::Pad })
                .with_stops(stops(s).as_slice());
            let tf = kurbo::Affine::translate((cx, cy)) * kurbo::Affine::scale_non_uniform(1.0, *ratio as f64) * kurbo::Affine::translate((-cx, -cy));
            (peniko::Brush::Gradient(g), Some(tf))
        }
        Brush::Conic { center, from, stops: s } => {
            let (cx, cy) = (center.0 as f64, center.1 as f64);
            let g = Gradient::new_sweep((cx, cy), 0.0, std::f32::consts::TAU)
                .with_interpolation_alpha_space(peniko::InterpolationAlphaSpace::Premultiplied)
                .with_stops(stops(s).as_slice());
            let angle = (*from - std::f32::consts::FRAC_PI_2) as f64;
            let tf = kurbo::Affine::translate((cx, cy)) * kurbo::Affine::rotate(angle) * kurbo::Affine::translate((-cx, -cy));
            (peniko::Brush::Gradient(g), Some(tf))
        }
    }
}

fn union(a: Option<Rect>, b: Rect) -> Option<Rect> {
    Some(a.map_or(b, |a| a.union(b)))
}

fn push_clip_with<S: Shape>(scene: &mut Scene, fill: Fill, tf: kurbo::Affine, shape: &S, params: Option<(PBlend, f32)>) {
    match params {
        Some((b, a)) => scene.push_layer(fill, b, a, tf, shape),
        None => scene.push_clip_layer(fill, tf, shape),
    }
}

fn push_clip(scene: &mut Scene, tf: kurbo::Affine, clip: &Clip, canvas: Rect, params: Option<(PBlend, f32)>) {
    match clip {
        Clip::Rect { rect, radii } if radii.is_square() => push_clip_with(scene, Fill::NonZero, tf, &rect_of(*rect), params),
        Clip::Rect { rect, radii } => push_clip_with(scene, Fill::NonZero, tf, &rrect(rect_of(*rect), *radii), params),
        Clip::Path(d) => match BezPath::from_svg(d) {
            Ok(p) => push_clip_with(scene, Fill::NonZero, tf, &p, params),
            Err(_) => push_clip_with(scene, Fill::NonZero, kurbo::Affine::IDENTITY, &canvas, params),
        },
    }
}

impl SceneBuilder {
    pub fn new() -> Self {
        SceneBuilder {
            fonts: FontTable::default(),
            svg_cache: HashMap::new(),
            images: HashMap::new(),
            warp_images: HashMap::new(),
            resources: ve_image::ImageCache::without_files(),
            glyphs: Default::default(),
            shadows: Default::default(),
        }
    }

    pub fn build(&mut self, list: &DisplayList) -> ScenePlan {
        let canvas = Rect::new(0.0, 0.0, list.width as f64, list.height as f64);
        let mut st = State {
            b: self,
            targets: vec![canvas],
            scenes: vec![Scene::new()],
            frames: vec![Frame { tf: kurbo::Affine::IDENTITY, kind: Kind::Neutral, bbox: None }],
            passes: Vec::new(),
            missing_fonts: 0,
            problems: Vec::new(),
            background: list.background,
            roots: Vec::new(),
            backdrops: HashMap::new(),
            planes: Vec::new(),
        };
        st.items(&list.items, 0..list.items.len());
        while st.frames.len() > 1 {
            st.pop();
        }
        #[allow(clippy::disallowed_methods, reason = "a vello Scene, not a CSS value")]
        let scene = st.scenes.pop().unwrap_or_default();
        ScenePlan { scene, passes: st.passes, missing_fonts: st.missing_fonts, problems: st.problems }
    }

    fn image_for(&mut self, slot: usize, w: u32, h: u32) -> ImageData {
        self.images
            .entry((slot, w, h))
            .or_insert_with(|| ImageData {
                data: Blob::new(Arc::new(Vec::<u8>::new())),
                format: ImageFormat::Rgba8,
                alpha_type: ImageAlphaType::Alpha,
                width: w,
                height: h,
            })
            .clone()
    }

    fn warp_image_for(&mut self, slot: usize, w: u32, h: u32) -> ImageData {
        self.warp_images
            .entry((slot, w, h))
            .or_insert_with(|| ImageData {
                data: Blob::new(Arc::new(Vec::<u8>::new())),
                format: ImageFormat::Rgba8,
                alpha_type: ImageAlphaType::AlphaPremultiplied,
                width: w,
                height: h,
            })
            .clone()
    }
}

struct State<'a> {
    b: &'a mut SceneBuilder,
    /// The pixel rect being drawn: the canvas, then the texture of each projected layer inside it.
    targets: Vec<Rect>,
    scenes: Vec<Scene>,
    frames: Vec<Frame>,
    passes: Vec<Pass>,
    missing_fonts: u32,
    problems: Vec<String>,
    background: ve_style::Rgba,
    /// The open backdrop roots: the item that pushed each and the frame depth inside it.
    roots: Vec<(usize, usize)>,
    /// The filtered backdrop of the layer pushed by an item: a later backdrop draws the same image again.
    backdrops: HashMap<usize, (ImageData, kurbo::Affine)>,
    planes: Vec<DrawnPlane>,
}

/// A projected layer of this frame. The pieces of a cut plane, and a backdrop that holds the plane, draw the same image.
struct DrawnPlane {
    /// The item that pushed the layer.
    at: usize,
    tf: kurbo::Affine,
    target: Rect,
    image: ImageData,
    place: Rect,
}

/// The item after the one that closes the layer pushed by item `at`.
fn layer_end(items: &[DisplayItem], at: usize) -> usize {
    let mut depth = 0usize;
    for (i, item) in items.iter().enumerate().skip(at) {
        match item {
            DisplayItem::PushLayer(_) => depth += 1,
            DisplayItem::PopLayer => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return i + 1;
        }
    }
    items.len()
}

impl State<'_> {
    fn target(&self) -> Rect {
        *self.targets.last().expect("target stack never empty")
    }

    fn tf(&self) -> kurbo::Affine {
        self.frames.last().map_or(kurbo::Affine::IDENTITY, |f| f.tf)
    }

    fn scene(&mut self) -> &mut Scene {
        self.scenes.last_mut().expect("scene stack never empty")
    }

    fn note(&mut self, local: Rect) {
        let b = self.tf().transform_rect_bbox(local);
        if let Some(f) = self.frames.last_mut() {
            f.bbox = union(f.bbox, b);
        }
    }

    fn items(&mut self, items: &[DisplayItem], span: Range<usize>) {
        let mut i = span.start;
        while i < span.end {
            i = self.drawn_plane(items, i, span.end).unwrap_or_else(|| {
                self.item(items, i);
                i + 1
            });
        }
    }

    /// Draws the projected layer pushed by item `at` from the image of an equal one, and returns the item after it.
    fn drawn_plane(&mut self, items: &[DisplayItem], at: usize, limit: usize) -> Option<usize> {
        let DisplayItem::PushLayer(p) = &items[at] else { return None };
        p.projection?;
        let (tf, target) = (self.tf(), self.target());
        let end = layer_end(items, at);
        let layer = &items[at..end];
        let reads_backdrop = || layer.iter().any(|i| matches!(i, DisplayItem::PushLayer(p) if p.backdrop.is_some()));
        if end > limit || reads_backdrop() {
            return None;
        }
        let same = |d: &&DrawnPlane| d.tf == tf && d.target == target && items[d.at..].starts_with(layer);
        let (image, place) = self.planes.iter().find(same).map(|d| (d.image.clone(), d.place))?;
        self.place_plane(p, image, place);
        if let Some(parent) = self.frames.last_mut() {
            parent.bbox = union(parent.bbox, place);
        }
        Some(end)
    }

    fn item(&mut self, items: &[DisplayItem], i: usize) {
        match &items[i] {
            DisplayItem::PushLayer(p) => {
                self.push(p, i);
                if let Some(b) = &p.backdrop {
                    self.backdrop(items, i, b);
                }
                if p.backdrop_root {
                    self.roots.push((i, self.frames.len()));
                }
            }
            DisplayItem::PopLayer => self.pop(),
            DisplayItem::Image { rect, image, pixelated, .. } => {
                let r = rect_of(*rect);
                if image.width == 0 || image.height == 0 || r.width() <= 0.0 || r.height() <= 0.0 {
                    return;
                }
                self.note(r);
                let bt =
                    kurbo::Affine::translate((r.x0, r.y0)) * kurbo::Affine::scale_non_uniform(r.width() / image.width as f64, r.height() / image.height as f64);
                let src = [0.0, 0.0, image.width as f64, image.height as f64];
                self.draw_warped(
                    WarpSource::Canvas(image.clone()),
                    (image.width, image.height),
                    bt,
                    src,
                    (false, false),
                    *pixelated,
                    &[RRect::Round(RoundedRect::from_rect(r, 0.0))],
                );
            }
            DisplayItem::FillRect { rect, radii, brush } => {
                let r = rect_of(*rect);
                self.note(r);
                let (br, bt) = gradient_brush(brush, 1.0);
                let tf = self.tf();
                if radii.is_square() {
                    self.scene().fill(Fill::NonZero, tf, &br, bt, &r);
                } else {
                    self.scene().fill(Fill::NonZero, tf, &br, bt, &rrect(r, *radii));
                }
            }
            DisplayItem::FillPath { path, brush } => {
                self.note(path.bounding_box());
                let (br, bt) = gradient_brush(brush, 1.0);
                let tf = self.tf();
                self.scene().fill(Fill::NonZero, tf, &br, bt, path);
            }
            DisplayItem::StrokeRect { rect, radii, width, brush } => {
                let r = rect_of(*rect);
                self.note(r);
                let half = (*width / 2.0) as f64;
                let inner = r.inflate(-half, -half);
                let rr = radii.shrunk(half as f32);
                let (br, bt) = gradient_brush(brush, 1.0);
                let tf = self.tf();
                let stroke = Stroke::new(*width as f64).with_join(kurbo::Join::Miter);
                if rr.is_square() {
                    self.scene().stroke(&stroke, tf, &br, bt, &inner);
                } else {
                    self.scene().stroke(&stroke, tf, &br, bt, &rrect(inner, rr));
                }
            }
            DisplayItem::BoxShadow { rect, radii, dx, dy, blur, spread, color: c, inset } => self.shadow(*rect, *radii, *dx, *dy, *blur, *spread, *c, *inset),
            DisplayItem::Text { run, brush, stroke, .. } => self.text(run, brush, *stroke),
            DisplayItem::Svg { rect, markup, .. } => self.svg(*rect, markup),
            DisplayItem::Resources(c) => {
                if !Arc::ptr_eq(&self.b.resources, c) {
                    self.b.resources = c.clone();
                    self.b.svg_cache.clear();
                }
            }
            DisplayItem::Picture { clip, radii, image, dest, repeat_x, repeat_y, pixelated } => {
                self.picture(*clip, *radii, image, *dest, (*repeat_x, *repeat_y), *pixelated)
            }
        }
    }

    fn push(&mut self, p: &LayerParams, at: usize) {
        let tf = self.tf() * kaffine(p.transform);
        if let Some(proj) = &p.projection {
            let target = self.target();
            let plan = plan_layer(tf.as_coeffs(), proj, (target.x1 as u32, target.y1 as u32));
            let (size, raster) = plan.map_or(((1, 1), kurbo::Affine::IDENTITY), |r| (r.size, kurbo::Affine::new(r.raster)));
            let mut scene = Scene::new();
            scene.push_clip_layer(Fill::NonZero, kurbo::Affine::IDENTITY, &Rect::new(1.0, 1.0, size.0 as f64 - 1.0, size.1 as f64 - 1.0));
            self.scenes.push(scene);
            self.targets.push(Rect::new(0.0, 0.0, size.0 as f64, size.1 as f64));
            self.frames.push(Frame { tf: raster, kind: Kind::Project { params: p.clone(), plan, at }, bbox: None });
            return;
        }
        if !p.filters.is_empty() {
            let margin = f64::from(crate::filter_margin(&p.filters, tf.as_coeffs()));
            let canvas = self.target();
            self.targets.push(Rect::new(0.0, 0.0, canvas.x1 + 2.0 * margin, canvas.y1 + 2.0 * margin));
            self.scenes.push(Scene::new());
            self.frames.push(Frame { tf: kurbo::Affine::translate((margin, margin)) * tf, kind: Kind::Filter { params: p.clone(), margin }, bbox: None });
            return;
        }
        let needs = p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate || p.clip.is_some();
        if !needs {
            self.frames.push(Frame { tf, kind: Kind::Neutral, bbox: None });
            return;
        }
        let params = (p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate).then(|| (blend(p.blend), p.opacity));
        let canvas = self.target();
        match &p.clip {
            Some(c) => push_clip(self.scene(), tf, c, canvas, params),
            None => push_clip_with(self.scene(), Fill::NonZero, kurbo::Affine::IDENTITY, &canvas, params),
        }
        self.frames.push(Frame { tf, kind: Kind::Layer, bbox: None });
    }

    fn pop(&mut self) {
        if self.frames.len() <= 1 {
            return;
        }
        if self.roots.last().is_some_and(|r| r.1 == self.frames.len()) {
            self.roots.pop();
        }
        let f = self.frames.pop().expect("checked above");
        let mut bbox = f.bbox;
        match f.kind {
            Kind::Neutral => {}
            Kind::Layer => self.scene().pop_layer(),
            Kind::Filter { params, margin } => {
                #[allow(clippy::disallowed_methods, reason = "a vello Scene, not a CSS value")]
                let sub = self.scenes.pop().unwrap_or_default();
                bbox = self.finish_filter(f.tf, params, sub, f.bbox, margin);
            }
            Kind::Project { params, plan, at } => {
                #[allow(clippy::disallowed_methods, reason = "a vello Scene, not a CSS value")]
                let mut sub = self.scenes.pop().unwrap_or_default();
                sub.pop_layer();
                self.targets.pop();
                bbox = plan.map(|plan| self.finish_project(&params, plan, sub, at));
            }
        }
        if let (Some(b), Some(parent)) = (bbox, self.frames.last_mut()) {
            parent.bbox = union(parent.bbox, b);
        }
    }

    /// A scene of everything painted between the backdrop root and item `end`, in target pixels.
    fn prefix(&mut self, items: &[DisplayItem], end: usize) -> Scene {
        let root = self.roots.last().copied();
        let (start, tf) = root.map_or((0, kurbo::Affine::IDENTITY), |(at, depth)| (at + 1, self.frames[depth - 1].tf));
        let mut scene = Scene::new();
        if root.is_none() {
            scene.fill(Fill::NonZero, kurbo::Affine::IDENTITY, color(self.background, 1.0), None, &self.target());
        }
        self.scenes.push(scene);
        self.frames.push(Frame { tf, kind: Kind::Neutral, bbox: None });
        let depth = self.frames.len();
        self.items(items, start..end);
        while self.frames.len() > depth {
            self.pop();
        }
        self.frames.pop();
        #[allow(clippy::disallowed_methods, reason = "a vello Scene, not a CSS value")]
        self.scenes.pop().unwrap_or_default()
    }

    /// Draws the filtered backdrop of the layer that item `at` pushed, inside the layer's border box.
    fn backdrop(&mut self, items: &[DisplayItem], at: usize, b: &Backdrop) {
        let tf = self.tf();
        let r = rect_of(b.rect);
        let bounds = tf.transform_rect_bbox(r).intersect(self.target());
        let (x0, y0, x1, y1) = (bounds.x0.floor(), bounds.y0.floor(), bounds.x1.ceil(), bounds.y1.ceil());
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if !self.backdrops.contains_key(&at) {
            let [a, bb, c, d, ..] = tf.as_coeffs();
            let scale = (a * d - bb * c).abs().sqrt();
            let mut ops = Vec::new();
            let mut pad = 0.0f64;
            for f in &b.filters {
                match f {
                    Filter::Matrix(m) => ops.push(FilterOp::Matrix(*m)),
                    Filter::Blur(radius) => {
                        let sigma = blur_sigma(*radius, scale);
                        pad += (3.0 * f64::from(sigma)).ceil() + 3.0;
                        ops.push(FilterOp::Blur { sigma });
                    }
                    Filter::Svg(_) | Filter::DropShadow { .. } => self.problems.push("backdrop-filter draws blur and colour functions only".into()),
                }
            }
            let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
            ops.insert(0, FilterOp::Mirror([pad as u32, pad as u32, w, h]));
            let quantise = |v: u32| (v + 2 * pad as u32).div_ceil(QUANT as u32) * QUANT as u32;
            let (tw, th) = (quantise(w), quantise(h));
            let place = kurbo::Affine::translate((x0 - pad, y0 - pad));
            let below = self.prefix(items, at);
            let mut scene = Scene::new();
            scene.append(&below, Some(place.inverse()));
            let image = self.add_filter(scene, (tw, th), (x0 as u32, y0 as u32), ops);
            self.backdrops.insert(at, (image, place));
        }
        let (image, place) = self.backdrops[&at].clone();
        self.note(r);
        let scene = self.scene();
        scene.push_clip_layer(Fill::NonZero, tf, &rrect(r, b.radii));
        scene.draw_image(&image, place);
        scene.pop_layer();
    }

    fn finish_filter(&mut self, tf: kurbo::Affine, p: LayerParams, sub: Scene, bbox: Option<Rect>, margin: f64) -> Option<Rect> {
        let [a, b, c, d, ..] = tf.as_coeffs();
        let scale = (a * d - b * c).abs().sqrt();
        let mut ops = Vec::new();
        let mut reach = 0.0f64;
        let mut shift = (0.0f64, 0.0f64);
        let mut region: Option<Rect> = None;
        for f in &p.filters {
            match f {
                Filter::Svg(svg) => {
                    let to_canvas = tf * kurbo::Affine::new(svg.to_layer);
                    let r = svg.filter.rect();
                    let bounds = to_canvas.transform_rect_bbox(Rect::new(r.x() as f64, r.y() as f64, (r.x() + r.width()) as f64, (r.y() + r.height()) as f64));
                    region = union(region, bounds);
                    let [ca, cb, cc, cd, ..] = to_canvas.as_coeffs();
                    if cb.abs() > 1e-6 || cc.abs() > 1e-6 || ca <= 0.0 || cd <= 0.0 {
                        self.problems.push("an svg filter on an element that is rotated, skewed or mirrored is not supported".into());
                    }
                    ops.push(FilterOp::Svg(SvgOp { filter: svg.clone(), to_texture: to_canvas.as_coeffs() }));
                }
                Filter::Matrix(m) => ops.push(FilterOp::Matrix(*m)),
                Filter::Blur(r) => {
                    let sigma = blur_sigma(*r, scale);
                    reach += 3.0 * f64::from(sigma);
                    ops.push(FilterOp::Blur { sigma });
                }
                Filter::DropShadow { dx, dy, sigma, color: c } => {
                    let sigma = blur_sigma(*sigma, scale);
                    let (ox, oy) =
                        (tf.as_coeffs()[0] * *dx as f64 + tf.as_coeffs()[2] * *dy as f64, tf.as_coeffs()[1] * *dx as f64 + tf.as_coeffs()[3] * *dy as f64);
                    reach += 3.0 * f64::from(sigma);
                    shift = (shift.0.max(ox.abs()), shift.1.max(oy.abs()));
                    ops.push(FilterOp::DropShadow {
                        dx: ox as f32,
                        dy: oy as f32,
                        sigma,
                        color: [c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0, c.a as f32 / 255.0],
                    });
                }
            }
        }
        let content = match (bbox, region) {
            (Some(b), Some(r)) => b.union(r),
            (Some(b), None) => b,
            (None, Some(r)) => r,
            (None, None) => {
                self.targets.pop();
                return None;
            }
        };
        let wanted = Rect::new(content.x0 - reach - shift.0, content.y0 - reach - shift.1, content.x1 + reach + shift.0, content.y1 + reach + shift.1);
        let canvas = self.target();
        let clamped = wanted.intersect(canvas);
        if clamped.width() <= 0.0 || clamped.height() <= 0.0 {
            self.targets.pop();
            return None;
        }
        let x0 = ((clamped.x0 / QUANT).floor() * QUANT).max(0.0);
        let y0 = ((clamped.y0 / QUANT).floor() * QUANT).max(0.0);
        let x1 = ((clamped.x1 / QUANT).ceil() * QUANT).min(canvas.x1);
        let y1 = ((clamped.y1 / QUANT).ceil() * QUANT).min(canvas.y1);
        let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
        for op in &mut ops {
            if let FilterOp::Svg(svg) = op {
                svg.to_texture = (kurbo::Affine::translate((-x0, -y0)) * kurbo::Affine::new(svg.to_texture)).as_coeffs();
            }
        }
        let mut local = Scene::new();
        local.append(&sub, Some(kurbo::Affine::translate((-x0, -y0))));
        let image = self.add_filter(local, (w, h), (x0 as u32, y0 as u32), ops);

        // The content was drawn `margin` pixels in from the edges of a larger canvas.
        self.targets.pop();
        let back = kurbo::Affine::translate((-margin, -margin));
        let tf = back * tf;
        let layered = p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate || p.clip.is_some();
        if layered {
            let params = (p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate).then(|| (blend(p.blend), p.opacity));
            let canvas = self.target();
            match &p.clip {
                Some(c) => push_clip(self.scene(), tf, c, canvas, params),
                None => push_clip_with(self.scene(), Fill::NonZero, kurbo::Affine::IDENTITY, &canvas, params),
            }
        }
        self.scene().draw_image(&image, back * kurbo::Affine::translate((x0, y0)));
        if layered {
            self.scene().pop_layer();
        }
        Some(back.transform_rect_bbox(Rect::new(x0, y0, x1, y1)).intersect(self.target()))
    }

    /// Queues a filter pass and returns its image. A backdrop draws the layers under it again: an equal pass runs once.
    fn add_filter(&mut self, scene: Scene, (width, height): (u32, u32), origin: (u32, u32), ops: Vec<FilterOp>) -> ImageData {
        let equal = self.passes.iter().find_map(|p| match p {
            Pass::Filter(f) if (f.width, f.height) == (width, height) && f.ops == ops && same_scene(f.scene.encoding(), scene.encoding(), |_| true) => {
                Some(f.image.clone())
            }
            _ => None,
        });
        if let Some(image) = equal {
            return image;
        }
        let image = self.b.image_for(self.passes.len(), width, height);
        self.passes.push(Pass::Filter(Box::new(FilterPass { scene, width, height, origin, ops, image: image.clone() })));
        image
    }

    /// Queues a warp of `source` and returns its image and where it lands, in target pixels. The region is widened to whole
    /// `QUANT` blocks so a moving source reuses a few texture sizes.
    fn add_warp(&mut self, source: WarpSource, source_size: (u32, u32), mut w: Warp, repeat: (bool, bool), nearest: bool) -> (ImageData, Rect) {
        let t = self.target();
        let [x, y, rw, rh] = w.region.map(f64::from);
        let x0 = (x / QUANT).floor() * QUANT;
        let y0 = (y / QUANT).floor() * QUANT;
        let x1 = (((x + rw) / QUANT).ceil() * QUANT).min(t.x1.ceil()).max(x + rw);
        let y1 = (((y + rh) / QUANT).ceil() * QUANT).min(t.y1.ceil()).max(y + rh);
        w.region = [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32];
        let place = Rect::new(x0, y0, x1, y1);
        let equal = self.passes.iter().find_map(|p| match p {
            Pass::Warp(q) if q.warp == w && (q.source_size, q.repeat, q.nearest) == (source_size, repeat, nearest) && q.source.same(&source) => {
                Some(q.image.clone())
            }
            _ => None,
        });
        if let Some(image) = equal {
            return (image, place);
        }
        let image = self.b.warp_image_for(self.passes.len(), w.region[2], w.region[3]);
        self.passes.push(Pass::Warp(WarpPass { source, source_size, warp: w, repeat, nearest, image: image.clone() }));
        (image, place)
    }

    /// Draws `source` (`bt` maps its pixels to the current space) over `src`, its pixels to cover, inside the `clips`.
    #[allow(clippy::too_many_arguments)]
    fn draw_warped(&mut self, source: WarpSource, size: (u32, u32), bt: kurbo::Affine, src: [f64; 4], repeat: (bool, bool), nearest: bool, clips: &[RRect]) {
        let tf = self.tf();
        let t = self.target();
        let map = Homography::from_affine((tf * bt).as_coeffs());
        let Some(w) = warp(&map, src, [t.x0, t.y0, t.x1, t.y1]) else { return };
        let (image, at) = self.add_warp(source, size, w, repeat, nearest);
        let scene = self.scene();
        for c in clips {
            scene.push_clip_layer(Fill::NonZero, tf, c);
        }
        scene.draw_image(&peniko::ImageBrush::new(image).with_quality(peniko::ImageQuality::Low), kurbo::Affine::translate((at.x0, at.y0)));
        for _ in clips {
            scene.pop_layer();
        }
    }

    fn finish_project(&mut self, p: &LayerParams, plan: LayerRaster, sub: Scene, at: usize) -> Rect {
        let (image, place) = self.add_warp(WarpSource::Scene(Box::new(sub)), plan.size, plan.warp, (false, false), false);
        self.planes.push(DrawnPlane { at, tf: self.tf(), target: self.target(), image: image.clone(), place });
        self.place_plane(p, image, place);
        place
    }

    fn place_plane(&mut self, p: &LayerParams, image: ImageData, at: Rect) {
        let grouped = p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate;
        if grouped {
            push_clip_with(self.scene(), Fill::NonZero, kurbo::Affine::IDENTITY, &at, Some((blend(p.blend), p.opacity)));
        }
        self.scene().draw_image(&peniko::ImageBrush::new(image).with_quality(peniko::ImageQuality::Low), kurbo::Affine::translate((at.x0, at.y0)));
        if grouped {
            self.scene().pop_layer();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn shadow(&mut self, rect: ve_layout::Rect, radii: CornerRadii, dx: f32, dy: f32, blur: f32, spread: f32, c: ve_style::Rgba, inset: bool) {
        let boxr = rect_of(rect);
        let sigma = (blur / 2.0).max(0.0) as f64;
        let col = color(c, 1.0);
        let tf = self.tf();
        if inset {
            self.note(boxr);
            let sp = spread as f64;
            let shrunk = boxr.inflate(-sp, -sp) + kurbo::Vec2::new(dx as f64, dy as f64);
            let radius = radii.outset(rect, -spread).1.max_radius() as f64;
            let clip = rrect(boxr, radii);
            let scene = self.scene();
            scene.push_clip_layer(Fill::NonZero, tf, &clip);
            if sigma < 0.01 {
                let hole = RoundedRect::from_rect(shrunk, radius);
                let mut path = boxr.to_path(0.1);
                path.extend(hole.path_elements(0.1));
                scene.fill(Fill::EvenOdd, tf, col, None, &path);
            } else {
                self.blurred(shrunk, boxr, radius, sigma, c, true);
            }
            self.scene().pop_layer();
            return;
        }
        let sp = spread as f64;
        let shadow = boxr.inflate(sp, sp) + kurbo::Vec2::new(dx as f64, dy as f64);
        let radius = radii.outset(rect, spread).1.max_radius() as f64;
        let reach = 3.0 * sigma + 1.0;
        let bounds = shadow.inflate(reach, reach);
        self.note(bounds);
        let outer = bounds.union(boxr).inflate(1.0, 1.0);
        let mut mask = outer.to_path(0.1);
        mask.extend(rrect(boxr, radii).path_elements(0.1));
        let scene = self.scene();
        scene.push_clip_layer(Fill::EvenOdd, tf, &mask);
        if sigma < 0.01 {
            scene.fill(Fill::NonZero, tf, col, None, &RoundedRect::from_rect(shadow, radius));
        } else {
            self.blurred(shadow, shadow, radius, sigma, c, false);
        }
        self.scene().pop_layer();
    }

    fn blurred(&mut self, shape: Rect, cover: Rect, radius: f64, sigma: f64, c: ve_style::Rgba, invert: bool) {
        let scale = self.tf().determinant().abs().sqrt();
        let spec = Blurred {
            shape: [shape.x0, shape.y0, shape.x1, shape.y1],
            cover: [cover.x0, cover.y0, cover.x1, cover.y1],
            radius,
            sigma,
            scale,
            color: [c.r, c.g, c.b, c.a],
            invert,
        };
        let (image, [x0, y0, x1, y1]) = self.b.shadows.mask(&spec);
        let (w, h) = (image.width, image.height);
        let bt = kurbo::Affine::translate((x0, y0)) * kurbo::Affine::scale_non_uniform((x1 - x0) / f64::from(w), (y1 - y0) / f64::from(h));
        let clips = [RRect::Round(RoundedRect::from_rect(Rect::new(x0, y0, x1, y1), 0.0))];
        self.draw_warped(WarpSource::Picture(image), (w, h), bt, [0.0, 0.0, f64::from(w), f64::from(h)], (false, false), false, &clips);
    }

    fn text(&mut self, run: &ve_layout::GlyphRun, brush: &Brush, stroke: Option<f32>) {
        let Some(font) = self.b.fonts.get(run.font.blob_id).cloned() else {
            self.missing_fonts += 1;
            return;
        };
        if run.glyphs.is_empty() {
            return;
        }
        let fs = run.font_size as f64;
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for g in &run.glyphs {
            x0 = x0.min(g.x as f64);
            x1 = x1.max(g.x as f64);
            y0 = y0.min(g.y as f64);
            y1 = y1.max(g.y as f64);
        }
        let m = 2.0 * stroke.unwrap_or(0.0) as f64;
        self.note(Rect::new(x0 - fs * 0.3 - m, y0 - fs * 1.1 - m, x1 + fs * 1.1 + m, y1 + fs * 0.5 + m));
        let (br, _) = gradient_brush(brush, 1.0);
        let tf = self.tf();
        // Font smoothing widens filled glyphs only, so a stroke follows the bare outline (scale 0).
        let device_scale = if stroke.is_some() { 0.0 } else { tf.determinant().abs().sqrt() as f32 };
        let paths = self.b.glyphs.run_paths(font.data.data(), run, device_scale);
        for (g, path) in run.glyphs.iter().zip(paths) {
            if let Some(path) = path {
                let bez = glyph_bez(&path, g.x as f64, g.y as f64);
                match stroke {
                    Some(w) => self.scene().stroke(&text_outline(w), tf, &br, None, &bez),
                    None => self.scene().fill(Fill::NonZero, tf, &br, None, &bez),
                }
            }
        }
    }

    fn picture(
        &mut self,
        clip: ve_layout::Rect,
        radii: CornerRadii,
        image: &Arc<ve_image::RasterImage>,
        dest: ve_layout::Rect,
        (repeat_x, repeat_y): (bool, bool),
        pixelated: bool,
    ) {
        let (c, d) = (rect_of(clip), rect_of(dest));
        if d.width() <= 0.0 || d.height() <= 0.0 {
            return;
        }
        if image.width == 0 || image.height == 0 {
            return;
        }
        self.note(c);
        let (sx, sy) = (d.width() / image.width as f64, d.height() / image.height as f64);
        let bt = kurbo::Affine::translate((d.x0, d.y0)) * kurbo::Affine::scale_non_uniform(sx, sy);
        let (x0, x1) = if repeat_x { (c.x0, c.x1) } else { (c.x0.max(d.x0), c.x1.min(d.x1)) };
        let (y0, y1) = if repeat_y { (c.y0, c.y1) } else { (c.y0.max(d.y0), c.y1.min(d.y1)) };
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let area = Rect::new(x0, y0, x1, y1);
        let src = [(x0 - d.x0) / sx, (y0 - d.y0) / sy, (x1 - d.x0) / sx, (y1 - d.y0) / sy];
        let mut clips = vec![RRect::Round(RoundedRect::from_rect(area, 0.0))];
        if !radii.is_square() {
            clips.push(rrect(c, radii));
        }
        self.draw_warped(WarpSource::Picture(image.clone()), (image.width, image.height), bt, src, (repeat_x, repeat_y), pixelated, &clips);
    }

    fn svg(&mut self, rect: ve_layout::Rect, markup: &Arc<str>) {
        if markup.is_empty() {
            return;
        }
        let r = rect_of(rect);
        self.note(r);
        if self.b.svg_cache.len() > 256 {
            self.b.svg_cache.clear();
        }
        let resources = self.b.resources.clone();
        let cached = self.b.svg_cache.entry(markup.clone()).or_insert_with(|| svg_scene(markup, &resources));
        let Some(inner) = cached.as_ref() else { return };
        let tf = self.frames.last().map_or(kurbo::Affine::IDENTITY, |f| f.tf) * kurbo::Affine::translate((r.x0, r.y0));
        let scene = self.scenes.last_mut().expect("scene stack never empty");
        scene.append(inner, Some(tf));
    }
}

fn image_data(cache: &mut HashMap<u64, ImageData>, image: &Arc<ve_image::RasterImage>) -> ImageData {
    if cache.len() > 128 {
        cache.clear();
    }
    cache
        .entry(image.id)
        .or_insert_with(|| ImageData {
            data: Blob::new(Arc::new(ArcBytes(image.rgba.clone()))),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: image.width,
            height: image.height,
        })
        .clone()
}

/// An inline svg as a scene: raster `<image>` and pattern fills included.
fn svg_scene(markup: &str, resources: &Arc<ve_image::ImageCache>) -> Option<Scene> {
    let tree = usvg::Tree::from_str(markup, &resources.svg_options()).ok()?;
    let mut scene = Scene::new();
    let mut pictures = HashMap::new();
    ve_image::sink::append_tree(&mut scene, &tree, kurbo::Affine::IDENTITY, &mut |scene, img, tf| {
        let Some(raster) = ve_image::raster_bytes(img.kind()).and_then(|b| resources.decode_blob(b)) else { return };
        let data = image_data(&mut pictures, &raster);
        let size = img.size();
        let tf = tf * kurbo::Affine::scale_non_uniform(size.width() as f64 / raster.width as f64, size.height() as f64 / raster.height as f64);
        scene.draw_image(&data, tf);
    });
    Some(scene)
}

pub fn build_scene(list: &DisplayList) -> Scene {
    SceneBuilder::new().build(list).scene
}
