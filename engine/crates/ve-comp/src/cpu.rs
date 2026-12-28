//! CPU compositor on vello_cpu, for machines without a GPU. Same display list, same picture as the GPU path: fills,
//! strokes, gradients, outer and inset shadows, layers, transforms, clips, blend modes, text, inline svg, css filters
//! (blur, drop-shadow) and motion-blur accumulation.
//!
//! The output is a pure function of the display list: vello_cpu runs at the scalar SIMD level (vector levels can round
//! differently per machine) and without worker threads unless `with_threads` asks for them (rasterisation is per tile,
//! so the thread count does not change a byte). A filter layer draws into its own canvas-sized surface; the surface is
//! blurred in f32 on its alpha bounding box and drawn back as an image at a pixel-aligned origin.

use crate::blur;
use crate::{CompError, Compositor};
use fearless_simd::Level;
use std::collections::HashMap;
use std::sync::Arc;
use ve_encode::{Frame, PixelFormat};
use ve_paint::shadow::{Blurred, ShadowCache};
use ve_paint::transform3d::{LayerRaster, plan_layer};
use ve_paint::{Backdrop, BlendMode, Brush, Clip, CornerRadii, DisplayItem, DisplayList, Filter, LayerParams};
use ve_style::{Rgba, apply_color_matrix};
use vello_cpu::kurbo::{Affine as KAffine, BezPath, Join, PathEl, Point, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke};
use vello_cpu::peniko::{
    BlendMode as PBlend, Blob, Color, Compose, Extend, Fill, FontData, Gradient, ImageQuality, ImageSampler, InterpolationAlphaSpace, Mix,
};
use vello_cpu::{Image, ImageSource, Pixmap, RenderContext, RenderSettings, Resources};

struct Surface {
    ctx: RenderContext,
    pixmap: Pixmap,
}

enum Kind {
    Neutral,
    Layer,
    Filter(LayerParams, u32),
    Project(LayerParams, Option<LayerRaster>),
}

/// An open backdrop root: the item that pushed it and the frame depth inside it.
type Root = (usize, usize);

struct State {
    tf: KAffine,
    kind: Kind,
}

#[derive(Clone)]
enum Op {
    Blur { sigma: f32 },
    Matrix(ve_style::ColorMatrix),
    DropShadow { dx: i32, dy: i32, sigma: f32, color: [f32; 4] },
    Svg { filter: ve_paint::svgfilter::SvgFilter, to_canvas: [f64; 6] },
}

pub struct CpuCompositor {
    settings: RenderSettings,
    size: (u16, u16),
    resources: Resources,
    fonts: HashMap<u64, FontData>,
    glyphs: ve_paint::outline::GlyphCache,
    svgs: HashMap<Arc<str>, Result<usvg::Tree, String>>,
    rasters: HashMap<u64, Arc<Pixmap>>,
    /// What this frame could not draw as written; `render_into` fails on any.
    problems: Vec<String>,
    /// Premultiplied pixels of decoded pictures by `ve_image::RasterImage::id`.
    pictures: HashMap<u64, Arc<Pixmap>>,
    shadows: ShadowCache,
    page: Arc<ve_image::ImageCache>,
    surfaces: Vec<Surface>,
    spare: Vec<Surface>,
    frames: Vec<State>,
    background: Rgba,
    roots: Vec<Root>,
    /// The filtered backdrop of the layer pushed by an item of this frame.
    backdrops: HashMap<usize, Arc<Pixmap>>,
    buf: Vec<f32>,
    scratch: Vec<f32>,
    shadow: Vec<f32>,
    warped: Vec<u8>,
}

/// The stroke of `-webkit-text-stroke`: centred, mitred like Skia's default.
fn text_outline(width: f32) -> Stroke {
    Stroke::new(width as f64).with_join(Join::Miter).with_miter_limit(4.0)
}

fn glyph_bez(path: &[ve_paint::outline::PathEl], x: f64, y: f64) -> BezPath {
    use ve_paint::outline::PathEl as E;
    let p = |q: [f32; 2]| (x + q[0] as f64, y + q[1] as f64);
    let mut b = BezPath::new();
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

struct Bytes(Arc<Vec<u8>>);

impl AsRef<[u8]> for Bytes {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

fn color(c: Rgba) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn rect(r: ve_paint::Rect) -> Rect {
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
        let radius = |c: ve_paint::Corner| c.x.min(c.y) as f64;
        return RRect::Round(RoundedRect::from_rect(
            r,
            RoundedRectRadii::new(radius(c.top_left), radius(c.top_right), radius(c.bottom_right), radius(c.bottom_left)),
        ));
    }
    let svg = c.svg_path(ve_paint::Rect { x: r.x0 as f32, y: r.y0 as f32, w: r.width() as f32, h: r.height() as f32 });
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

fn set_brush(ctx: &mut RenderContext, brush: &Brush) {
    ctx.reset_paint_transform();
    let stops = |s: &[ve_paint::GradientStop]| -> Vec<(f32, Color)> {
        let mut out: Vec<(f32, Color)> = s.iter().map(|g| (g.offset, color(g.color))).collect();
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
    match brush {
        Brush::Solid(c) => ctx.set_paint(color(*c)),
        Brush::Linear { start, end, stops: s, repeat } => {
            let g = Gradient::new_linear((start.0 as f64, start.1 as f64), (end.0 as f64, end.1 as f64))
                .with_interpolation_alpha_space(InterpolationAlphaSpace::Premultiplied)
                .with_extend(if *repeat { Extend::Repeat } else { Extend::Pad })
                .with_stops(stops(s).as_slice());
            ctx.set_paint(g);
        }
        Brush::Radial { center, radius, ratio, stops: s, repeat } => {
            let (cx, cy) = (center.0 as f64, center.1 as f64);
            let g = Gradient::new_radial((cx, cy), *radius)
                .with_interpolation_alpha_space(InterpolationAlphaSpace::Premultiplied)
                .with_extend(if *repeat { Extend::Repeat } else { Extend::Pad })
                .with_stops(stops(s).as_slice());
            ctx.set_paint(g);
            ctx.set_paint_transform(KAffine::translate((cx, cy)) * KAffine::scale_non_uniform(1.0, *ratio as f64) * KAffine::translate((-cx, -cy)));
        }
        Brush::Conic { center, from, stops: s } => {
            let (cx, cy) = (center.0 as f64, center.1 as f64);
            let g = Gradient::new_sweep((cx, cy), 0.0, std::f32::consts::TAU)
                .with_interpolation_alpha_space(InterpolationAlphaSpace::Premultiplied)
                .with_stops(stops(s).as_slice());
            let angle = (*from - std::f32::consts::FRAC_PI_2) as f64;
            ctx.set_paint(g);
            ctx.set_paint_transform(KAffine::translate((cx, cy)) * KAffine::rotate(angle) * KAffine::translate((-cx, -cy)));
        }
    }
}

fn clip_path(clip: &Clip, canvas: Rect) -> (BezPath, Option<String>) {
    match clip {
        Clip::Rect { rect: r, radii } => (rrect(rect(*r), *radii).to_path(0.1), None),
        Clip::Path(d) => match BezPath::from_svg(d) {
            Ok(path) => (path, None),
            Err(e) => (canvas.to_path(0.1), Some(format!("clip-path {d:?} is not a valid path: {e}"))),
        },
    }
}

fn is_grouped(p: &LayerParams) -> bool {
    p.opacity < 1.0 || p.blend != BlendMode::Normal || p.isolate
}

/// Pushes the layer of `p`; the error says the clip could not be read (the layer is then clipped to the canvas).
fn push_group(ctx: &mut RenderContext, p: &LayerParams, tf: KAffine, canvas: Rect) -> Option<String> {
    ctx.set_transform(tf);
    let (clip, bad) = match p.clip.as_ref().map(|c| clip_path(c, canvas)) {
        Some((path, bad)) => (Some(path), bad),
        None => (None, None),
    };
    let b = (p.blend != BlendMode::Normal).then(|| blend(p.blend));
    let o = (p.opacity < 1.0).then_some(p.opacity);
    ctx.push_layer(clip.as_ref(), b, o, None, None);
    bad
}

impl Surface {
    fn new(w: u16, h: u16, settings: RenderSettings) -> Self {
        Surface { ctx: RenderContext::new_with(w, h, settings), pixmap: Pixmap::new(w, h) }
    }

    fn rasterize(&mut self, resources: &mut Resources) {
        self.ctx.flush();
        self.ctx.render(&mut self.pixmap, resources);
    }
}

impl CpuCompositor {
    pub fn new() -> Self {
        CpuCompositor {
            settings: RenderSettings { level: Level::fallback(), num_threads: 0 },
            size: (0, 0),
            resources: Resources::new(),
            fonts: HashMap::new(),
            glyphs: Default::default(),
            svgs: HashMap::new(),
            rasters: HashMap::new(),
            problems: Vec::new(),
            pictures: HashMap::new(),
            shadows: ShadowCache::default(),
            page: ve_image::ImageCache::without_files(),
            surfaces: Vec::new(),
            spare: Vec::new(),
            frames: Vec::new(),
            background: Rgba::new(0, 0, 0, 0),
            roots: Vec::new(),
            backdrops: HashMap::new(),
            buf: Vec::new(),
            scratch: Vec::new(),
            shadow: Vec::new(),
            warped: Vec::new(),
        }
    }

    /// vello_cpu worker threads for rasterisation; the pixels do not depend on the count.
    pub fn with_threads(mut self, threads: u16) -> Self {
        self.settings.num_threads = threads;
        self
    }

    /// Use the best vector level of this machine. Faster, but not guaranteed to match other machines byte for byte.
    pub fn with_native_simd(mut self) -> Self {
        self.settings.level = Level::try_detect().unwrap_or(Level::fallback());
        self
    }

    pub fn insert_font(&mut self, blob_id: u64, data: Arc<Vec<u8>>, index: u32) {
        self.fonts.insert(blob_id, FontData::new(Blob::new(Arc::new(Bytes(data))), index));
    }

    /// The pixel size of the surface being drawn: the frame, or the texture of the projected layer that holds it.
    fn target(&self) -> (u16, u16) {
        self.surfaces.last().map_or(self.size, |s| (s.pixmap.width(), s.pixmap.height()))
    }

    fn canvas(&self) -> Rect {
        let (w, h) = self.target();
        Rect::new(0.0, 0.0, w as f64, h as f64)
    }

    fn tf(&self) -> KAffine {
        self.frames.last().map_or(KAffine::IDENTITY, |f| f.tf)
    }

    fn cur(&mut self) -> &mut Surface {
        self.surfaces.last_mut().expect("a surface is open while drawing")
    }

    fn new_surface(&mut self) {
        let (w, h) = self.target();
        self.new_surface_sized(w, h);
    }

    fn new_surface_sized(&mut self, w: u16, h: u16) {
        let mut s = match self.spare.iter().position(|s| (s.pixmap.width(), s.pixmap.height()) == (w, h)) {
            Some(i) => self.spare.swap_remove(i),
            None => Surface::new(w, h, self.settings),
        };
        s.ctx.reset();
        self.surfaces.push(s);
    }

    /// Draws the list and returns the finished canvas surface; hand it back with `recycle`.
    fn draw(&mut self, list: &DisplayList) -> Result<Surface, CompError> {
        let size = crate::check_size(list.width, list.height)?;
        if self.size != size {
            self.spare.clear();
            self.size = size;
        }
        self.surfaces.clear();
        self.frames.clear();
        self.problems.clear();
        self.new_surface_sized(size.0, size.1);
        let canvas = self.canvas();
        let ctx = &mut self.cur().ctx;
        ctx.set_transform(KAffine::IDENTITY);
        ctx.set_paint(color(list.background));
        ctx.fill_rect(&canvas);
        self.frames.push(State { tf: KAffine::IDENTITY, kind: Kind::Neutral });
        self.background = list.background;
        self.roots.clear();
        self.backdrops.clear();
        for i in 0..list.items.len() {
            self.item(&list.items, i);
        }
        while self.frames.len() > 1 {
            self.pop();
        }
        let mut root = self.surfaces.pop().expect("root surface");
        root.rasterize(&mut self.resources);
        Ok(root)
    }

    fn take_problems(&mut self) -> Option<CompError> {
        if self.problems.is_empty() {
            return None;
        }
        self.problems.sort();
        self.problems.dedup();
        Some(CompError::Render(self.problems.join("; ")))
    }

    fn recycle(&mut self, s: Surface) {
        if self.spare.len() >= 8 {
            self.spare.remove(0);
        }
        self.spare.push(s);
    }

    pub fn render_into(&mut self, list: &DisplayList, out: &mut Frame) -> Result<(), CompError> {
        let root = self.draw(list)?;
        if let Some(e) = self.take_problems() {
            self.recycle(root);
            return Err(e);
        }
        out.width = list.width;
        out.height = list.height;
        out.format = PixelFormat::Rgba8;
        out.data.resize(usize::from(self.size.0) * usize::from(self.size.1) * 4, 0);
        for (dst, p) in out.data.as_chunks_mut::<4>().0.iter_mut().zip(root.pixmap.data()) {
            dst.copy_from_slice(&straight([p.r as u32, p.g as u32, p.b as u32, p.a as u32]));
        }
        self.recycle(root);
        Ok(())
    }

    /// Motion blur: the mean of the subframes. The sum is in integers, so the order of the adds cannot matter.
    pub fn render_blurred(&mut self, subframes: &[DisplayList], out: &mut Frame) -> Result<(), CompError> {
        let Some(first) = subframes.first() else { return Err(CompError::Render("no subframes".into())) };
        if subframes.len() == 1 {
            return self.render_into(first, out);
        }
        let (cw, ch) = crate::check_size(first.width, first.height)?;
        let mut sum = vec![0u32; usize::from(cw) * usize::from(ch) * 4];
        for list in subframes {
            if (list.width, list.height) != (first.width, first.height) {
                return Err(CompError::Render("subframes differ in size".into()));
            }
            let root = self.draw(list)?;
            if let Some(e) = self.take_problems() {
                self.recycle(root);
                return Err(e);
            }
            for (acc, v) in sum.iter_mut().zip(root.pixmap.data_as_u8_slice()) {
                *acc += *v as u32;
            }
            self.recycle(root);
        }
        out.width = first.width;
        out.height = first.height;
        out.format = PixelFormat::Rgba8;
        out.data.resize(sum.len(), 0);
        let n = subframes.len() as u32;
        for (dst, s) in out.data.as_chunks_mut::<4>().0.iter_mut().zip(sum.as_chunks::<4>().0) {
            *dst = straight_mean(*s, n);
        }
        Ok(())
    }

    fn item(&mut self, items: &[DisplayItem], i: usize) {
        let tf = self.tf();
        match &items[i] {
            DisplayItem::PushLayer(p) => {
                self.push(p);
                if let Some(b) = &p.backdrop {
                    self.backdrop(items, i, b);
                }
                if p.backdrop_root {
                    self.roots.push((i, self.frames.len()));
                }
            }
            DisplayItem::PopLayer => self.pop(),
            DisplayItem::Text { run, brush, stroke, .. } => {
                let Some(font) = self.fonts.get(&run.font.blob_id).cloned() else {
                    self.problems.push(format!("a text run uses font {} which was never loaded", run.font.blob_id));
                    return;
                };
                // Font smoothing widens filled glyphs only, so a stroke follows the bare outline (scale 0).
                let device_scale = if stroke.is_some() { 0.0 } else { tf.determinant().abs().sqrt() as f32 };
                let paths = self.glyphs.run_paths(font.data.data(), run, device_scale);
                let s = self.surfaces.last_mut().expect("a surface is open while drawing");
                s.ctx.set_transform(tf);
                set_brush(&mut s.ctx, brush);
                s.ctx.set_fill_rule(Fill::NonZero);
                for (g, path) in run.glyphs.iter().zip(paths) {
                    if let Some(path) = path {
                        let bez = glyph_bez(&path, g.x as f64, g.y as f64);
                        match stroke {
                            Some(w) => {
                                s.ctx.set_stroke(text_outline(*w));
                                s.ctx.stroke_path(&bez);
                            }
                            None => s.ctx.fill_path(&bez),
                        }
                    }
                }
            }
            DisplayItem::Svg { rect: r, markup, .. } => {
                if markup.is_empty() {
                    return;
                }
                if self.svgs.len() > 256 {
                    self.svgs.clear();
                }
                let page = self.page.clone();
                let tree = self.svgs.entry(markup.clone()).or_insert_with(|| usvg::Tree::from_str(markup, &page.svg_options()).map_err(|e| e.to_string()));
                let tree = match tree {
                    Ok(t) => t,
                    Err(e) => {
                        self.problems.push(format!("an inline svg could not be parsed: {e}"));
                        return;
                    }
                };
                let s = self.surfaces.last_mut().expect("a surface is open while drawing");
                let base = tf * KAffine::translate((r.x as f64, r.y as f64));
                let pictures = &mut self.pictures;
                let mut sink = Sink { ctx: &mut s.ctx, image_paint: false };
                ve_image::sink::append_tree(&mut sink, tree, base, &mut |sink, img, at| {
                    let Some(raster) = ve_image::raster_bytes(img.kind()).and_then(|b| page.decode_blob(b)) else { return };
                    let pm = pixmap_of(pictures, &raster);
                    let size = img.size();
                    let at = at * KAffine::scale_non_uniform(size.width() as f64 / raster.width as f64, size.height() as f64 / raster.height as f64);
                    draw_picture(sink.ctx, at, pm, &Rect::new(0.0, 0.0, raster.width as f64, raster.height as f64), KAffine::IDENTITY, (false, false), false);
                });
                if sink.image_paint {
                    self.problems.push("an inline svg paints with an image it cannot draw".into());
                }
            }
            DisplayItem::Resources(c) => {
                if !Arc::ptr_eq(&self.page, c) {
                    self.page = c.clone();
                    self.svgs.clear();
                }
            }
            DisplayItem::Picture { clip, radii, image, dest, repeat_x, repeat_y, pixelated } => {
                let (c, d) = (rect(*clip), rect(*dest));
                if d.width() <= 0.0 || d.height() <= 0.0 {
                    return;
                }
                let (x0, x1) = if *repeat_x { (c.x0, c.x1) } else { (c.x0.max(d.x0), c.x1.min(d.x1)) };
                let (y0, y1) = if *repeat_y { (c.y0, c.y1) } else { (c.y0.max(d.y0), c.y1.min(d.y1)) };
                if x1 <= x0 || y1 <= y0 {
                    return;
                }
                let pm = pixmap_of(&mut self.pictures, image);
                let bt = KAffine::translate((d.x0, d.y0)) * KAffine::scale_non_uniform(d.width() / image.width as f64, d.height() / image.height as f64);
                let ctx = &mut self.cur().ctx;
                let rounded = !radii.is_square();
                ctx.set_transform(tf);
                if rounded {
                    ctx.push_clip_layer(&rrect(c, *radii).to_path(0.1));
                }
                draw_picture(ctx, tf, pm, &Rect::new(x0, y0, x1, y1), bt, (*repeat_x, *repeat_y), *pixelated);
                if rounded {
                    ctx.pop_layer();
                }
            }
            DisplayItem::Image { rect: r, image, pixelated, .. } => {
                if image.width == 0 || image.height == 0 || image.width > u16::MAX as u32 || image.height > u16::MAX as u32 {
                    return;
                }
                if self.rasters.len() > 16 {
                    self.rasters.clear();
                }
                let pm = self.rasters.entry(image.serial).or_insert_with(|| {
                    let mut pm = Pixmap::new(image.width as u16, image.height as u16);
                    pm.data_as_u8_slice_mut().copy_from_slice(&image.rgba);
                    Arc::new(pm)
                });
                let pm = pm.clone();
                let (sx, sy) = (r.w as f64 / image.width as f64, r.h as f64 / image.height as f64);
                let own_size = (sx - 1.0).abs() < 1e-6 && (sy - 1.0).abs() < 1e-6;
                let to_frame = tf * KAffine::translate((r.x as f64, r.y as f64)) * KAffine::scale_non_uniform(sx, sy);
                let texel_per_pixel = to_frame.as_coeffs()[..4].iter().zip([1.0, 0.0, 0.0, 1.0]).all(|(c, one)| (c - one).abs() < 1e-6);
                let quality = if *pixelated || own_size || texel_per_pixel { ImageQuality::Low } else { ImageQuality::Medium };
                let ctx = &mut self.cur().ctx;
                ctx.reset_paint_transform();
                ctx.set_transform(to_frame);
                ctx.set_paint(Image { image: ImageSource::Pixmap(pm), sampler: ImageSampler { quality, ..Default::default() } });
                ctx.fill_rect(&Rect::new(0.0, 0.0, image.width as f64, image.height as f64));
            }
            DisplayItem::FillRect { rect: r, radii, brush } => {
                let ctx = &mut self.cur().ctx;
                ctx.set_transform(tf);
                set_brush(ctx, brush);
                ctx.fill_path(&rrect(rect(*r), *radii).to_path(0.1));
            }
            DisplayItem::FillPath { path, brush } => {
                let ctx = &mut self.cur().ctx;
                ctx.set_transform(tf);
                set_brush(ctx, brush);
                ctx.fill_path(path);
            }
            DisplayItem::StrokeRect { rect: r, radii, width, brush } => {
                let ctx = &mut self.cur().ctx;
                ctx.set_transform(tf);
                set_brush(ctx, brush);
                let half = (*width / 2.0) as f64;
                let rr = radii.shrunk(half as f32);
                ctx.set_stroke(Stroke::new(*width as f64).with_join(vello_cpu::kurbo::Join::Miter));
                ctx.stroke_path(&rrect(rect(*r).inflate(-half, -half), rr).to_path(0.1));
            }
            DisplayItem::BoxShadow { rect: r, radii, dx, dy, blur, spread, color: c, inset } => {
                let (mut shadows, mut pictures) = (std::mem::take(&mut self.shadows), std::mem::take(&mut self.pictures));
                let ctx = &mut self.cur().ctx;
                ctx.set_transform(tf);
                shadow(ctx, tf, (&mut shadows, &mut pictures), rect(*r), *radii, (*dx, *dy), *blur, *spread, *c, *inset);
                (self.shadows, self.pictures) = (shadows, pictures);
            }
        }
    }

    fn push(&mut self, p: &LayerParams) {
        let tf = self.tf() * KAffine::new(p.transform.0);
        if let Some(proj) = &p.projection {
            let (w, h) = self.target();
            let plan = plan_layer(tf.as_coeffs(), proj, (w as u32, h as u32));
            let (size, raster) = match &plan {
                Some(r) => ((r.size.0 as u16, r.size.1 as u16), KAffine::new(r.raster)),
                None => ((1, 1), KAffine::IDENTITY),
            };
            self.new_surface_sized(size.0, size.1);
            let ctx = &mut self.cur().ctx;
            ctx.set_transform(KAffine::IDENTITY);
            ctx.push_clip_layer(&Rect::new(1.0, 1.0, size.0 as f64 - 1.0, size.1 as f64 - 1.0).to_path(0.1));
            self.frames.push(State { tf: raster, kind: Kind::Project(p.clone(), plan) });
            return;
        }
        if !p.filters.is_empty() {
            let (w, h) = self.target();
            let margin = ve_paint::filter_margin(&p.filters, tf.as_coeffs()).min(u32::from(u16::MAX - w.max(h)) / 2);
            let extra = 2 * margin as u16;
            self.new_surface_sized(w + extra, h + extra);
            let tf = KAffine::translate((f64::from(margin), f64::from(margin))) * tf;
            self.frames.push(State { tf, kind: Kind::Filter(p.clone(), margin) });
            return;
        }
        if p.clip.is_none() && !is_grouped(p) {
            self.frames.push(State { tf, kind: Kind::Neutral });
            return;
        }
        let canvas = self.canvas();
        let bad = push_group(&mut self.cur().ctx, p, tf, canvas);
        self.problems.extend(bad);
        self.frames.push(State { tf, kind: Kind::Layer });
    }

    fn pop(&mut self) {
        if self.frames.len() <= 1 {
            return;
        }
        if self.roots.last().is_some_and(|r| r.1 == self.frames.len()) {
            self.roots.pop();
        }
        let f = self.frames.pop().expect("checked above");
        match f.kind {
            Kind::Neutral => {}
            Kind::Layer => self.cur().ctx.pop_layer(),
            Kind::Filter(p, margin) => self.finish_filter(f.tf, &p, margin),
            Kind::Project(p, plan) => self.finish_project(&p, plan),
        }
    }

    fn finish_project(&mut self, p: &LayerParams, plan: Option<LayerRaster>) {
        let mut s = self.surfaces.pop().expect("projected layer surface");
        s.ctx.pop_layer();
        if let Some(plan) = plan {
            s.rasterize(&mut self.resources);
            let mut px = std::mem::take(&mut self.warped);
            crate::warp::resample(s.pixmap.data_as_u8_slice(), plan.size, &plan.warp, (false, false), &mut px);
            let [x, y, w, h] = plan.warp.region;
            let mut image = Pixmap::new(w as u16, h as u16);
            image.data_as_u8_slice_mut().copy_from_slice(&px);
            self.warped = px;
            let tf = self.tf();
            self.paint_image(image, (f64::from(x), f64::from(y)), tf, p);
        }
        self.recycle(s);
    }

    fn finish_filter(&mut self, tf: KAffine, p: &LayerParams, margin: u32) {
        let mut s = self.surfaces.pop().expect("filter surface");
        s.rasterize(&mut self.resources);
        let [a, b, c, d, ..] = tf.as_coeffs();
        let scale = (a * d - b * c).abs().sqrt();
        let mut ops = Vec::new();
        let (mut reach, mut shift) = (0u32, (0u32, 0u32));
        let (cw, ch) = (s.pixmap.width() as usize, s.pixmap.height() as usize);
        let mut svg_region: Option<(usize, usize, usize, usize)> = None;
        for f in &p.filters {
            match f {
                Filter::Svg(svg) => {
                    let to_canvas = (tf * KAffine::new(svg.to_layer)).as_coeffs();
                    let r = svg.filter.rect();
                    let [ta, tb, tc, td, te, tf_] = to_canvas;
                    if tb.abs() > 1e-6 || tc.abs() > 1e-6 || ta <= 0.0 || td <= 0.0 {
                        self.problems.push("an svg filter on an element that is rotated, skewed or mirrored is not supported".into());
                        continue;
                    }
                    let clampf = |v: f64, max: usize| (v.max(0.0) as usize).min(max);
                    let (x0, y0) = (clampf((r.x() as f64 * ta + te).floor(), cw), clampf((r.y() as f64 * td + tf_).floor(), ch));
                    let (x1, y1) = (clampf(((r.x() + r.width()) as f64 * ta + te).ceil(), cw), clampf(((r.y() + r.height()) as f64 * td + tf_).ceil(), ch));
                    svg_region = Some(svg_region.map_or((x0, y0, x1, y1), |a| (a.0.min(x0), a.1.min(y0), a.2.max(x1), a.3.max(y1))));
                    ops.push(Op::Svg { filter: svg.clone(), to_canvas });
                }
                Filter::Matrix(m) => ops.push(Op::Matrix(*m)),
                Filter::Blur(r) => {
                    let sigma = (*r as f64 * scale) as f32;
                    reach += blur::reach(sigma);
                    ops.push(Op::Blur { sigma });
                }
                Filter::DropShadow { dx, dy, sigma, color: col } => {
                    let sigma = (*sigma as f64 * scale) as f32;
                    let (ox, oy) = (a * *dx as f64 + c * *dy as f64, b * *dx as f64 + d * *dy as f64);
                    let (ix, iy) = (ox.round_ties_even() as i32, oy.round_ties_even() as i32);
                    reach += blur::reach(sigma);
                    shift = (shift.0.max(ix.unsigned_abs()), shift.1.max(iy.unsigned_abs()));
                    ops.push(Op::DropShadow {
                        dx: ix,
                        dy: iy,
                        sigma,
                        color: [col.r as f32 / 255.0, col.g as f32 / 255.0, col.b as f32 / 255.0, col.a as f32 / 255.0],
                    });
                }
            }
        }
        let content = match (alpha_bounds(&s.pixmap), svg_region) {
            (Some(a), Some(r)) => Some((a.0.min(r.0), a.1.min(r.1), a.2.max(r.2), a.3.max(r.3))),
            (a, r) => a.or(r),
        };
        if let Some((x0, y0, x1, y1)) = content {
            let (px, py) = ((reach + shift.0) as usize, (reach + shift.1) as usize);
            let (rx0, ry0) = (x0.saturating_sub(px), y0.saturating_sub(py));
            let (rw, rh) = ((x1 + px).min(cw) - rx0, (y1 + py).min(ch) - ry0);
            self.load_region(&s.pixmap, (rx0, ry0), (rw, rh));
            for op in &ops {
                if let Err(e) = self.apply(op, (rx0, ry0), rw, rh) {
                    self.problems.push(e);
                }
            }
            let image = self.store_region(rw, rh);
            let margin = f64::from(margin);
            self.paint_image(image, (rx0 as f64 - margin, ry0 as f64 - margin), KAffine::translate((-margin, -margin)) * tf, p);
        }
        self.recycle(s);
    }

    /// Draws what was painted between the backdrop root and item `at`, filtered, inside the border box of the layer that
    /// item pushed.
    fn backdrop(&mut self, items: &[DisplayItem], at: usize, b: &Backdrop) {
        let tf = self.tf();
        let r = rect(b.rect);
        let bounds = tf.transform_rect_bbox(r).intersect(self.canvas());
        let (x0, y0, x1, y1) = (bounds.x0.floor(), bounds.y0.floor(), bounds.x1.ceil(), bounds.y1.ceil());
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if !self.backdrops.contains_key(&at) {
            let image = self.filtered_backdrop(items, at, b, (x0 as usize, y0 as usize), ((x1 - x0) as usize, (y1 - y0) as usize));
            self.backdrops.insert(at, Arc::new(image));
        }
        let image = self.backdrops[&at].clone();
        let ctx = &mut self.cur().ctx;
        ctx.set_transform(tf);
        ctx.push_clip_layer(&rrect(r, b.radii).to_path(0.1));
        ctx.reset_paint_transform();
        ctx.set_transform(KAffine::translate((x0, y0)));
        let area = Rect::new(0.0, 0.0, image.width() as f64, image.height() as f64);
        ctx.set_paint(Image { image: ImageSource::Pixmap(image), sampler: ImageSampler { quality: ImageQuality::Low, ..Default::default() } });
        ctx.fill_rect(&area);
        ctx.pop_layer();
    }

    fn filtered_backdrop(&mut self, items: &[DisplayItem], at: usize, b: &Backdrop, origin: (usize, usize), (w, h): (usize, usize)) -> Pixmap {
        let root = self.roots.last().copied();
        let (start, root_tf) = root.map_or((0, KAffine::IDENTITY), |(at, depth)| (at + 1, self.frames[depth - 1].tf));
        let [a, sb, c, d, ..] = self.tf().as_coeffs();
        let scale = (a * d - sb * c).abs().sqrt();
        self.new_surface();
        if root.is_none() {
            let (canvas, background) = (self.canvas(), color(self.background));
            let ctx = &mut self.cur().ctx;
            ctx.set_transform(KAffine::IDENTITY);
            ctx.set_paint(background);
            ctx.fill_rect(&canvas);
        }
        self.frames.push(State { tf: root_tf, kind: Kind::Neutral });
        let depth = self.frames.len();
        for i in start..at {
            self.item(items, i);
        }
        while self.frames.len() > depth {
            self.pop();
        }
        self.frames.pop();
        let mut below = self.surfaces.pop().expect("backdrop surface");
        below.rasterize(&mut self.resources);
        let mut ops = Vec::new();
        let mut pad = 0;
        for f in &b.filters {
            match f {
                Filter::Matrix(m) => ops.push(Op::Matrix(*m)),
                Filter::Blur(radius) => {
                    let sigma = (*radius as f64 * scale) as f32;
                    pad += blur::reach(sigma) as usize;
                    ops.push(Op::Blur { sigma });
                }
                Filter::Svg(_) | Filter::DropShadow { .. } => self.problems.push("backdrop-filter draws blur and colour functions only".into()),
            }
        }
        let (pw, ph) = (w + 2 * pad, h + 2 * pad);
        self.load_mirrored(&below.pixmap, origin, (w, h), pad);
        self.recycle(below);
        for op in &ops {
            if let Err(e) = self.apply(op, (0, 0), pw, ph) {
                self.problems.push(e);
            }
        }
        for y in 0..h {
            let from = ((y + pad) * pw + pad) * 4;
            self.buf.copy_within(from..from + w * 4, y * w * 4);
        }
        self.store_region(w, h)
    }

    /// The `w` x `h` region at `origin` with `pad` pixels around it that mirror it.
    fn load_mirrored(&mut self, pm: &Pixmap, (x0, y0): (usize, usize), (w, h): (usize, usize), pad: usize) {
        let fold = |i: usize, n: usize| {
            let k = (i as isize - pad as isize).rem_euclid(2 * n as isize) as usize;
            if k < n { k } else { 2 * n - 1 - k }
        };
        self.buf.clear();
        let bytes = pm.data_as_u8_slice();
        let stride = pm.width() as usize * 4;
        for y in 0..h + 2 * pad {
            let row = (y0 + fold(y, h)) * stride;
            for x in 0..w + 2 * pad {
                let i = row + (x0 + fold(x, w)) * 4;
                self.buf.extend(bytes[i..i + 4].iter().map(|v| *v as f32 / 255.0));
            }
        }
    }

    fn load_region(&mut self, pm: &Pixmap, (x0, y0): (usize, usize), (w, h): (usize, usize)) {
        self.buf.clear();
        self.buf.reserve(w * h * 4);
        let bytes = pm.data_as_u8_slice();
        let stride = pm.width() as usize * 4;
        for y in y0..y0 + h {
            self.buf.extend(bytes[y * stride + x0 * 4..y * stride + (x0 + w) * 4].iter().map(|v| *v as f32 / 255.0));
        }
    }

    fn apply(&mut self, op: &Op, (ox, oy): (usize, usize), w: usize, h: usize) -> Result<(), String> {
        match op {
            Op::Blur { sigma } => blur::gaussian(&mut self.buf, &mut self.scratch, w, h, *sigma),
            Op::Matrix(m) => {
                for p in self.buf.as_chunks_mut::<4>().0 {
                    let [r, g, b, a] = *p;
                    let un = |c: f32| if a > 0.0 { (c / a).min(1.0) } else { 0.0 };
                    let [r, g, b, a] = apply_color_matrix(m, [un(r), un(g), un(b), a]);
                    *p = [r * a, g * a, b * a, a];
                }
            }
            Op::Svg { filter, to_canvas } => {
                let mut px: Vec<u8> = self.buf.iter().map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8).collect();
                let [a, b, c, d, e, f] = *to_canvas;
                crate::fx::apply(filter, [a, b, c, d, e - ox as f64, f - oy as f64], &mut px, w, h)?;
                for (v, p) in self.buf.iter_mut().zip(&px) {
                    *v = *p as f32 / 255.0;
                }
            }
            Op::DropShadow { dx, dy, sigma, color: col } => {
                let (dx, dy, col, sigma) = (*dx, *dy, *col, *sigma);
                self.shadow.clone_from(&self.buf);
                blur::gaussian(&mut self.shadow, &mut self.scratch, w, h, sigma);
                for y in 0..h as i32 {
                    for x in 0..w as i32 {
                        let (sx, sy) = (x - dx, y - dy);
                        let i = (y as usize * w + x as usize) * 4;
                        let inside = sx >= 0 && sy >= 0 && sx < w as i32 && sy < h as i32;
                        let sa = if inside { self.shadow[(sy as usize * w + sx as usize) * 4 + 3] * col[3] } else { 0.0 };
                        let under = sa * (1.0 - self.buf[i + 3]);
                        for (v, c) in self.buf[i..i + 3].iter_mut().zip(col) {
                            *v += c * under;
                        }
                        self.buf[i + 3] += under;
                    }
                }
            }
        }
        Ok(())
    }

    fn store_region(&self, w: usize, h: usize) -> Pixmap {
        let mut pm = Pixmap::new(u16::try_from(w).unwrap_or(u16::MAX), u16::try_from(h).unwrap_or(u16::MAX));
        for (dst, v) in pm.data_as_u8_slice_mut().iter_mut().zip(&self.buf) {
            *dst = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
        pm
    }

    fn paint_image(&mut self, image: Pixmap, origin: (f64, f64), tf: KAffine, p: &LayerParams) {
        let layered = is_grouped(p) || p.clip.is_some();
        let canvas = self.canvas();
        let ctx = &mut self.cur().ctx;
        let bad = if layered { push_group(ctx, p, tf, canvas) } else { None };
        let area = Rect::new(0.0, 0.0, image.width() as f64, image.height() as f64);
        let sampler = ImageSampler { quality: ImageQuality::Low, ..Default::default() };
        ctx.reset_paint_transform();
        ctx.set_transform(KAffine::translate(origin));
        ctx.set_paint(Image { image: ImageSource::Pixmap(Arc::new(image)), sampler });
        ctx.fill_rect(&area);
        if layered {
            ctx.pop_layer();
        }
        self.problems.extend(bad);
    }
}

/// Bounding box of the non-transparent pixels: `(x0, y0, x1, y1)`, end exclusive.
fn alpha_bounds(pm: &Pixmap) -> Option<(usize, usize, usize, usize)> {
    let w = pm.width() as usize;
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    for (i, p) in pm.data().iter().enumerate() {
        if p.a != 0 {
            let (x, y) = (i % w, i / w);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    (x1 > x0).then_some((x0, y0, x1, y1))
}

/// One premultiplied pixel to straight rgba8.
fn straight(s: [u32; 4]) -> [u8; 4] {
    straight_mean(s, 1)
}

/// The sum of `n` premultiplied pixels to the straight rgba8 pixel of their mean.
fn straight_mean(s: [u32; 4], n: u32) -> [u8; 4] {
    let a = s[3];
    if a == 0 {
        return [0; 4];
    }
    let un = |c: u32| ((c * 255 + a / 2) / a).min(255) as u8;
    [un(s[0]), un(s[1]), un(s[2]), ((a + n / 2) / n) as u8]
}

#[allow(clippy::too_many_arguments)]
fn shadow(
    ctx: &mut RenderContext,
    tf: KAffine,
    (shadows, pictures): (&mut ShadowCache, &mut HashMap<u64, Arc<Pixmap>>),
    boxr: Rect,
    radii: CornerRadii,
    (dx, dy): (f32, f32),
    blur: f32,
    spread: f32,
    c: Rgba,
    inset: bool,
) {
    let sigma = (blur / 2.0).max(0.0) as f64;
    let sp = spread as f64;
    let grown = |by: f32| {
        radii.outset(ve_paint::Rect { x: boxr.x0 as f32, y: boxr.y0 as f32, w: boxr.width() as f32, h: boxr.height() as f32 }, by).1.max_radius() as f64
    };
    let offset = vello_cpu::kurbo::Vec2::new(dx as f64, dy as f64);
    ctx.reset_paint_transform();
    ctx.set_paint(color(c));
    if inset {
        let shrunk = boxr.inflate(-sp, -sp) + offset;
        let radius = grown(-spread);
        ctx.push_clip_layer(&rrect(boxr, radii).to_path(0.1));
        if sigma < 0.01 {
            let mut path = boxr.to_path(0.1);
            path.extend(RoundedRect::from_rect(shrunk, radius).path_elements(0.1));
            ctx.set_fill_rule(Fill::EvenOdd);
            ctx.fill_path(&path);
            ctx.set_fill_rule(Fill::NonZero);
        } else {
            blurred(ctx, tf, (shadows, pictures), (shrunk, boxr), radius, sigma, c, true);
        }
        ctx.pop_layer();
        return;
    }
    let sh = boxr.inflate(sp, sp) + offset;
    let radius = grown(spread);
    let reach = 3.0 * sigma + 1.0;
    let mut mask = sh.inflate(reach, reach).union(boxr).inflate(1.0, 1.0).to_path(0.1);
    mask.extend(rrect(boxr, radii).path_elements(0.1));
    ctx.set_fill_rule(Fill::EvenOdd);
    ctx.push_clip_layer(&mask);
    ctx.set_fill_rule(Fill::NonZero);
    if sigma < 0.01 {
        ctx.fill_path(&RoundedRect::from_rect(sh, radius).to_path(0.1));
    } else {
        blurred(ctx, tf, (shadows, pictures), (sh, sh), radius, sigma, c, false);
    }
    ctx.pop_layer();
}

#[allow(clippy::too_many_arguments)]
fn blurred(
    ctx: &mut RenderContext,
    tf: KAffine,
    (shadows, pictures): (&mut ShadowCache, &mut HashMap<u64, Arc<Pixmap>>),
    (shape, cover): (Rect, Rect),
    radius: f64,
    sigma: f64,
    c: Rgba,
    invert: bool,
) {
    let scale = tf.determinant().abs().sqrt();
    let spec = Blurred {
        shape: [shape.x0, shape.y0, shape.x1, shape.y1],
        cover: [cover.x0, cover.y0, cover.x1, cover.y1],
        radius,
        sigma,
        scale,
        color: [c.r, c.g, c.b, c.a],
        invert,
    };
    let (image, [x0, y0, x1, y1]) = shadows.mask(&spec);
    let bt = KAffine::translate((x0, y0)) * KAffine::scale_non_uniform((x1 - x0) / f64::from(image.width), (y1 - y0) / f64::from(image.height));
    draw_picture(ctx, tf, pixmap_of(pictures, &image), &Rect::new(x0, y0, x1, y1), bt, (false, false), false);
}

fn pixmap_of(cache: &mut HashMap<u64, Arc<Pixmap>>, image: &ve_image::RasterImage) -> Arc<Pixmap> {
    if cache.len() > 128 {
        cache.clear();
    }
    cache
        .entry(image.id)
        .or_insert_with(|| {
            let mut pm = Pixmap::new(image.width as u16, image.height as u16);
            for (dst, src) in pm.data_as_u8_slice_mut().as_chunks_mut::<4>().0.iter_mut().zip(image.rgba.as_chunks::<4>().0) {
                let a = src[3] as u32;
                for k in 0..3 {
                    dst[k] = ((src[k] as u32 * a + 127) / 255) as u8;
                }
                dst[3] = src[3];
            }
            Arc::new(pm)
        })
        .clone()
}

/// Fills `area` with `pm`; `paint_tf` maps picture pixels to user space.
fn draw_picture(ctx: &mut RenderContext, tf: KAffine, pm: Arc<Pixmap>, area: &Rect, paint_tf: KAffine, (repeat_x, repeat_y): (bool, bool), pixelated: bool) {
    let ext = |on: bool| if on { Extend::Repeat } else { Extend::Pad };
    let sampler = ImageSampler {
        x_extend: ext(repeat_x),
        y_extend: ext(repeat_y),
        quality: if pixelated { ImageQuality::Low } else { ImageQuality::Medium },
        ..Default::default()
    };
    ctx.set_transform(tf);
    ctx.set_paint_transform(paint_tf);
    ctx.set_paint(Image { image: ImageSource::Pixmap(pm), sampler });
    ctx.fill_rect(area);
    ctx.reset_paint_transform();
}

struct Sink<'a> {
    ctx: &'a mut RenderContext,
    image_paint: bool,
}

impl Sink<'_> {
    fn paint(&mut self, brush: &vello_cpu::peniko::Brush, brush_transform: KAffine) {
        match brush {
            vello_cpu::peniko::Brush::Solid(c) => self.ctx.set_paint(*c),
            vello_cpu::peniko::Brush::Gradient(g) => self.ctx.set_paint(g.clone()),
            vello_cpu::peniko::Brush::Image(_) => {
                self.image_paint = true;
                self.ctx.set_paint(Color::TRANSPARENT);
            }
        }
        self.ctx.set_paint_transform(brush_transform);
    }
}

impl vello_svg::RenderSink for Sink<'_> {
    fn push_layer(&mut self, b: impl Into<PBlend>, alpha: f32, transform: KAffine, shape: &impl Shape) {
        self.ctx.set_transform(transform);
        self.ctx.push_layer(Some(&shape.to_path(0.1)), Some(b.into()), Some(alpha), None, None);
    }

    fn pop_layer(&mut self) {
        self.ctx.pop_layer();
    }

    fn fill(&mut self, fill: Fill, transform: KAffine, brush: &vello_cpu::peniko::Brush, brush_transform: KAffine, shape: &impl Shape) {
        self.ctx.set_transform(transform);
        self.paint(brush, brush_transform);
        self.ctx.set_fill_rule(fill);
        self.ctx.fill_path(&shape.to_path(0.1));
        self.ctx.set_fill_rule(Fill::NonZero);
        self.ctx.reset_paint_transform();
    }

    fn stroke(&mut self, stroke: &Stroke, transform: KAffine, brush: &vello_cpu::peniko::Brush, brush_transform: KAffine, shape: &impl Shape) {
        self.ctx.set_transform(transform);
        self.paint(brush, brush_transform);
        self.ctx.set_stroke(stroke.clone());
        self.ctx.stroke_path(&shape.to_path(0.1));
        self.ctx.reset_paint_transform();
    }
}

impl Default for CpuCompositor {
    fn default() -> Self {
        Self::new()
    }
}

impl Compositor for CpuCompositor {
    fn render(&mut self, list: &DisplayList) -> Result<Frame, CompError> {
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() };
        self.render_into(list, &mut out)?;
        Ok(out)
    }
}
