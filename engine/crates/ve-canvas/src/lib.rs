//! The canvas 2d context: `Canvas` keeps the pixels and the drawing state, `exec` runs the commands the page script recorded.

mod blur;
mod deferred;
mod exec;
mod filter;
mod image;
mod path;
mod scaled;
mod style;
mod text;

use std::sync::Arc;

use kurbo::{Affine, BezPath};
use tiny_skia::{BlendMode, Color, FillRule, FilterQuality, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, StrokeDash, Transform};

pub use deferred::{DeferredCanvas, Page, Picture};
pub use exec::path_from;
pub use image::{bitmap_from_premultiplied, data_url_bytes, decode as decode_image, png_data_url};
pub use style::{Source, parse_color};
pub use text::{FontSpec, ShapedRun, ShapedText, TextShaper, parse_font};
pub use tiny_skia::Pixmap as Bitmap;

#[derive(Clone, Debug, PartialEq)]
pub enum ImageRef {
    Url(String),
    Canvas(u32),
    /// The pixels a canvas had when a script made a pattern or an `ImageBitmap` of it.
    Kept(u32),
}

/// What a canvas asks of the page around it.
pub trait Env: TextShaper {
    fn image(&mut self, src: &ImageRef) -> Option<Arc<Pixmap>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Align {
    Start,
    End,
    Left,
    Right,
    Center,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Baseline {
    Alphabetic,
    Top,
    Hanging,
    Middle,
    Ideographic,
    Bottom,
}

#[derive(Clone)]
pub(crate) struct State {
    pub ctm: Affine,
    pub fill: Source,
    pub stroke: Source,
    pub line_width: f32,
    pub cap: tiny_skia::LineCap,
    pub join: tiny_skia::LineJoin,
    pub miter: f32,
    pub dash: Vec<f32>,
    pub dash_offset: f32,
    pub alpha: f32,
    pub blend: BlendMode,
    pub shadow_color: Color,
    pub shadow_blur: f32,
    pub shadow_dx: f32,
    pub shadow_dy: f32,
    pub font: FontSpec,
    pub align: Align,
    pub baseline: Baseline,
    pub smoothing: bool,
    pub quality: FilterQuality,
    /// `imageSmoothingQuality` medium or high: Chrome draws a minified image from a mip level, bilinearly.
    pub mipmaps: bool,
    pub filter: Vec<filter::Filter>,
    pub clip: Option<Arc<Mask>>,
}

impl Default for State {
    fn default() -> Self {
        State {
            ctm: Affine::IDENTITY,
            fill: Source::black(),
            stroke: Source::black(),
            line_width: 1.0,
            cap: tiny_skia::LineCap::Butt,
            join: tiny_skia::LineJoin::Miter,
            miter: 10.0,
            dash: Vec::new(),
            dash_offset: 0.0,
            alpha: 1.0,
            blend: BlendMode::SourceOver,
            shadow_color: Color::TRANSPARENT,
            shadow_blur: 0.0,
            shadow_dx: 0.0,
            shadow_dy: 0.0,
            font: FontSpec::default(),
            align: Align::Start,
            baseline: Baseline::Alphabetic,
            smoothing: true,
            quality: FilterQuality::Bilinear,
            mipmaps: false,
            filter: Vec::new(),
            clip: None,
        }
    }
}

/// What a canvas keeps between two calls besides its pixels.
#[derive(Clone, Default)]
pub(crate) struct Saved {
    state: State,
    stack: Vec<State>,
    /// The current path in device space, as the spec stores it.
    path: BezPath,
}

impl State {
    fn casts_shadow(&self) -> bool {
        self.shadow_color.alpha() > 0.0 && (self.shadow_blur > 0.0 || self.shadow_dx != 0.0 || self.shadow_dy != 0.0)
    }

    /// A rectangle filled now replaces what is under it.
    fn fills_opaque(&self) -> bool {
        matches!(self.fill, Source::Color(c) if c.is_opaque())
            && self.alpha == 1.0
            && self.blend == BlendMode::SourceOver
            && self.filter.is_empty()
            && !self.casts_shadow()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Fill(FillRule),
    Stroke,
}

pub struct Canvas {
    pub id: u32,
    pixmap: Pixmap,
    state: State,
    stack: Vec<State>,
    /// The current path in device space, as the spec stores it.
    path: BezPath,
    /// Counts changes of the pixels, so a reader can tell a redraw from a repeat.
    pub version: u64,
    /// Follows the state only: a draw call counts as a change and paints nothing, a clip is a marker.
    state_only: bool,
}

fn tf(a: Affine) -> Transform {
    let c = a.as_coeffs();
    Transform::from_row(c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32, c[4] as f32, c[5] as f32)
}

pub(crate) fn to_skia(path: &BezPath) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for el in path.elements() {
        match *el {
            kurbo::PathEl::MoveTo(p) => pb.move_to(p.x as f32, p.y as f32),
            kurbo::PathEl::LineTo(p) => pb.line_to(p.x as f32, p.y as f32),
            kurbo::PathEl::QuadTo(a, p) => pb.quad_to(a.x as f32, a.y as f32, p.x as f32, p.y as f32),
            kurbo::PathEl::CurveTo(a, b, p) => pb.cubic_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32, p.x as f32, p.y as f32),
            kurbo::PathEl::ClosePath => pb.close(),
        }
    }
    pb.finish()
}

fn unbounded(blend: BlendMode) -> bool {
    matches!(blend, BlendMode::SourceIn | BlendMode::SourceOut | BlendMode::DestinationIn | BlendMode::DestinationAtop | BlendMode::Source)
}

impl Canvas {
    pub fn new(id: u32, width: u32, height: u32) -> Canvas {
        let (w, h) = (width.max(1), height.max(1));
        Canvas::resume(id, Pixmap::new(w, h).expect("canvas size"), Saved::default())
    }

    pub(crate) fn state_only(id: u32) -> Canvas {
        Canvas { state_only: true, ..Canvas::new(id, 1, 1) }
    }

    pub(crate) fn resume(id: u32, pixmap: Pixmap, Saved { state, stack, path }: Saved) -> Canvas {
        Canvas { id, pixmap, state, stack, path, version: 0, state_only: false }
    }

    pub(crate) fn saved(&self) -> Saved {
        Saved { state: self.state.clone(), stack: self.stack.clone(), path: self.path.clone() }
    }

    pub(crate) fn finish(self) -> (Arc<Pixmap>, Saved) {
        (Arc::new(self.pixmap), Saved { state: self.state, stack: self.stack, path: self.path })
    }

    pub fn width(&self) -> u32 {
        self.pixmap.width()
    }

    pub fn height(&self) -> u32 {
        self.pixmap.height()
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    fn touch(&mut self) {
        self.version += 1;
    }

    pub(crate) fn user_path(&self) -> Option<BezPath> {
        let inv = self.state.ctm.inverse();
        if !inv.is_finite() {
            return None;
        }
        Some(inv * self.path.clone())
    }

    fn stroke_params(&self) -> Option<Stroke> {
        let s = &self.state;
        let mut stroke = Stroke { width: s.line_width, miter_limit: s.miter, line_cap: s.cap, line_join: s.join, dash: None };
        if !s.dash.is_empty() {
            let mut d = s.dash.clone();
            if d.len() % 2 == 1 {
                d.extend_from_within(..);
            }
            stroke.dash = StrokeDash::new(d, s.dash_offset);
        }
        Some(stroke)
    }

    #[allow(clippy::too_many_arguments, reason = "one call of tiny-skia with its own parameters")]
    fn paint_into(&self, target: &mut Pixmap, path: &Path, kind: Kind, src: &Source, offset: (f32, f32), blend: BlendMode, mask: Option<&Mask>) {
        let quality = if self.state.smoothing { self.state.quality } else { FilterQuality::Nearest };
        let Some(shader) = style::shader(src, self.state.alpha, quality) else { return };
        let paint = Paint { shader, blend_mode: blend, anti_alias: true, ..Paint::default() };
        let t = tf(self.state.ctm).post_translate(offset.0, offset.1);
        if let (Kind::Fill(_), Source::Pattern { image, repeat_x: false, repeat_y: false }, FilterQuality::Bilinear, BlendMode::SourceOver, None) =
            (kind, src, quality, blend, mask)
            && scaled::fill(target, path, image, self.state.alpha, t)
        {
            return;
        }
        match kind {
            Kind::Fill(rule) => target.fill_path(path, &paint, rule, t, mask),
            Kind::Stroke => {
                if let Some(stroke) = self.stroke_params() {
                    target.stroke_path(path, &paint, &stroke, t, mask);
                }
            }
        }
    }

    fn device_bounds(&self, path: &Path, kind: Kind) -> Option<(f64, f64, f64, f64)> {
        let b = path.bounds();
        let r = Rect::from_ltrb(b.left(), b.top(), b.right(), b.bottom())?;
        let pad = if kind == Kind::Stroke { self.state.line_width.max(1.0) * 1.5 * self.state.miter.clamp(1.0, 10.0) } else { 0.0 };
        let c = self.state.ctm.as_coeffs();
        let scale = (c[0].hypot(c[1])).max(c[2].hypot(c[3])) as f32;
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (px, py) in [(r.left(), r.top()), (r.right(), r.top()), (r.left(), r.bottom()), (r.right(), r.bottom())] {
            let p = self.state.ctm * kurbo::Point::new(px as f64, py as f64);
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        let pad = (pad * scale) as f64;
        Some((x0 - pad, y0 - pad, x1 + pad, y1 + pad))
    }

    /// Draws a user-space path with the current state: shadow, filter, alpha, blend and clip included.
    pub(crate) fn draw(&mut self, path: &Path, kind: Kind, src: &Source) {
        if !tf(self.state.ctm).is_finite() {
            return;
        }
        let shadow = self.state.casts_shadow();
        let layered = shadow || !self.state.filter.is_empty() || unbounded(self.state.blend);
        self.touch();
        let mask = self.state.clip.clone();
        if !layered {
            let blend = self.state.blend;
            let mut pm = std::mem::replace(&mut self.pixmap, Pixmap::new(1, 1).unwrap());
            self.paint_into(&mut pm, path, kind, src, (0.0, 0.0), blend, mask.as_deref());
            self.pixmap = pm;
            return;
        }
        let (cw, ch) = (self.pixmap.width() as f64, self.pixmap.height() as f64);
        let Some((x0, y0, x1, y1)) = self.device_bounds(path, kind) else { return };
        let margin = filter::margin(&self.state.filter) as f64 + if shadow { (self.state.shadow_blur as f64) * 1.5 + 2.0 } else { 0.0 };
        let (sdx, sdy) = if shadow { (self.state.shadow_dx as f64, self.state.shadow_dy as f64) } else { (0.0, 0.0) };
        let (mut rx0, mut ry0, mut rx1, mut ry1) =
            (x0 - margin - 2.0 + sdx.min(0.0), y0 - margin - 2.0 + sdy.min(0.0), x1 + margin + 2.0 + sdx.max(0.0), y1 + margin + 2.0 + sdy.max(0.0));
        if unbounded(self.state.blend) {
            (rx0, ry0, rx1, ry1) = (0.0, 0.0, cw, ch);
        }
        let (ix0, iy0) = (rx0.floor().max(0.0) as i32, ry0.floor().max(0.0) as i32);
        let (ix1, iy1) = (rx1.ceil().min(cw) as i32, ry1.ceil().min(ch) as i32);
        if ix1 <= ix0 || iy1 <= iy0 {
            return;
        }
        let Some(mut layer) = Pixmap::new((ix1 - ix0) as u32, (iy1 - iy0) as u32) else { return };
        self.paint_into(&mut layer, path, kind, src, (-ix0 as f32, -iy0 as f32), BlendMode::SourceOver, None);
        let filters = self.state.filter.clone();
        filter::apply(&mut layer, &filters);
        let blend = self.state.blend;
        if shadow {
            let mut sh = layer.clone();
            let sigma = self.state.shadow_blur / 2.0;
            if sigma > 0.0 {
                blur::gaussian(&mut sh, sigma, sigma);
            }
            filter::tint(&mut sh, self.state.shadow_color);
            let pp = PixmapPaint { opacity: 1.0, blend_mode: blend, quality: FilterQuality::Nearest };
            self.pixmap.draw_pixmap(
                ix0 + self.state.shadow_dx.round() as i32,
                iy0 + self.state.shadow_dy.round() as i32,
                sh.as_ref(),
                &pp,
                Transform::identity(),
                mask.as_deref(),
            );
        }
        let pp = PixmapPaint { opacity: 1.0, blend_mode: blend, quality: FilterQuality::Nearest };
        self.pixmap.draw_pixmap(ix0, iy0, layer.as_ref(), &pp, Transform::identity(), mask.as_deref());
    }

    fn rect_path(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?).into()
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        if w == 0.0 || h == 0.0 {
            return;
        }
        if let Some(p) = Self::rect_path(x, y, w, h) {
            let src = self.state.fill.clone();
            self.draw(&p, Kind::Fill(FillRule::Winding), &src);
        }
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let mut pb = PathBuilder::new();
        pb.move_to(x, y);
        pb.line_to(x + w, y);
        pb.line_to(x + w, y + h);
        pb.line_to(x, y + h);
        pb.close();
        if let Some(p) = pb.finish() {
            let src = self.state.stroke.clone();
            self.draw(&p, Kind::Stroke, &src);
        }
    }

    pub fn clear_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let Some(p) = Self::rect_path(x, y, w, h) else { return };
        self.touch();
        let paint = Paint { shader: tiny_skia::Shader::SolidColor(Color::BLACK), blend_mode: BlendMode::Clear, anti_alias: true, ..Paint::default() };
        self.pixmap.fill_path(&p, &paint, FillRule::Winding, tf(self.state.ctm), self.state.clip.as_deref());
    }

    pub fn fill(&mut self, rule: FillRule, path: Option<&BezPath>) {
        let user = match path {
            Some(p) => p.clone(),
            None => match self.user_path() {
                Some(p) => p,
                None => return,
            },
        };
        if let Some(p) = to_skia(&user) {
            let src = self.state.fill.clone();
            self.draw(&p, Kind::Fill(rule), &src);
        }
    }

    pub fn stroke(&mut self, path: Option<&BezPath>) {
        let user = match path {
            Some(p) => p.clone(),
            None => match self.user_path() {
                Some(p) => p,
                None => return,
            },
        };
        if let Some(p) = to_skia(&user) {
            let src = self.state.stroke.clone();
            self.draw(&p, Kind::Stroke, &src);
        }
    }

    pub fn clip(&mut self, rule: FillRule, path: Option<&BezPath>) {
        let device = match path {
            Some(p) => self.state.ctm * p.clone(),
            None => self.path.clone(),
        };
        let Some(p) = to_skia(&device) else {
            let m = Mask::new(self.pixmap.width(), self.pixmap.height());
            self.state.clip = m.map(Arc::new);
            return;
        };
        let m = match self.state.clip.as_ref() {
            Some(m) => {
                let mut m = (**m).clone();
                m.intersect_path(&p, rule, true, Transform::identity());
                m
            }
            None => {
                let mut m = Mask::new(self.pixmap.width(), self.pixmap.height()).unwrap();
                m.fill_path(&p, rule, true, Transform::identity());
                m
            }
        };
        self.state.clip = Some(Arc::new(m));
    }

    pub fn save(&mut self) {
        self.stack.push(self.state.clone());
    }

    pub fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.state = s;
        }
    }

    pub fn draw_image(&mut self, img: &Arc<Pixmap>, s: [f32; 4], d: [f32; 4]) {
        if s[2] == 0.0 || s[3] == 0.0 || d[2] == 0.0 || d[3] == 0.0 {
            return;
        }
        let Some(p) = Self::rect_path(d[0], d[1], d[2], d[3]) else { return };
        let (dx, dw) = if d[2] < 0.0 { (d[0] + d[2], -d[2]) } else { (d[0], d[2]) };
        let (dy, dh) = if d[3] < 0.0 { (d[1] + d[3], -d[3]) } else { (d[1], d[3]) };
        let (mut img, mut s) = (img.clone(), s);
        let saved = self.state.quality;
        let c = self.state.ctm.as_coeffs();
        let to_device = (c[0].hypot(c[1]) as f32 * dw / s[2].abs(), c[2].hypot(c[3]) as f32 * dh / s[3].abs());
        if self.state.mipmaps && to_device.0.max(to_device.1) < 1.0 {
            self.state.quality = FilterQuality::Bilinear;
            let (w, h) = (img.width(), img.height());
            let level = ve_image::mip::level_for((w, h), (w as f32 * to_device.0, h as f32 * to_device.1));
            if level > 0 {
                let (rgba, lw, lh) = ve_image::mip::level(img.data(), w, h, level);
                if let Some(p) = tiny_skia::IntSize::from_wh(lw, lh).and_then(|size| Pixmap::from_vec(rgba, size)) {
                    let (kx, ky) = (lw as f32 / w as f32, lh as f32 / h as f32);
                    s = [s[0] * kx, s[1] * ky, s[2] * kx, s[3] * ky];
                    img = Arc::new(p);
                }
            }
        }
        let m = Transform::from_translate(dx, dy).pre_scale(dw / s[2].abs(), dh / s[3].abs()).pre_translate(-s[0], -s[1]);
        let src = Source::Pattern { image: img, repeat_x: false, repeat_y: false };
        let view = ImageView { src, map: m };
        self.draw_view(&p, view);
        self.state.quality = saved;
    }

    pub fn put_image_data(&mut self, data: &[u8], w: u32, h: u32, dx: i32, dy: i32) {
        self.touch();
        write_pixels(&mut self.pixmap, data, (w, h), (dx, dy));
    }

    /// Straight (not premultiplied) RGBA of a rectangle; pixels outside the canvas are transparent black.
    pub fn get_image_data(&self, x: i32, y: i32, w: u32, h: u32) -> Vec<u8> {
        read_pixels(&self.pixmap, (x, y), (w, h))
    }
}

pub(crate) fn write_pixels(pixmap: &mut Pixmap, data: &[u8], (w, h): (u32, u32), (dx, dy): (i32, i32)) {
    let (cw, ch) = (pixmap.width() as i32, pixmap.height() as i32);
    let px = pixmap.data_mut();
    for y in 0..h as i32 {
        let ty = dy + y;
        if ty < 0 || ty >= ch {
            continue;
        }
        for x in 0..w as i32 {
            let tx = dx + x;
            if tx < 0 || tx >= cw {
                continue;
            }
            let s = ((y as u32 * w + x as u32) * 4) as usize;
            let d = ((ty * cw + tx) * 4) as usize;
            let a = data[s + 3] as u32;
            let pm = |c: u8| ((c as u32 * a + 127) / 255) as u8;
            px[d] = pm(data[s]);
            px[d + 1] = pm(data[s + 1]);
            px[d + 2] = pm(data[s + 2]);
            px[d + 3] = a as u8;
        }
    }
}

pub(crate) fn read_pixels(pixmap: &Pixmap, (x, y): (i32, i32), (w, h): (u32, u32)) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let (cw, ch) = (pixmap.width() as i32, pixmap.height() as i32);
    let px = pixmap.data();
    for j in 0..h as i32 {
        let sy = y + j;
        if sy < 0 || sy >= ch {
            continue;
        }
        for i in 0..w as i32 {
            let sx = x + i;
            if sx < 0 || sx >= cw {
                continue;
            }
            let s = ((sy * cw + sx) * 4) as usize;
            let d = ((j as u32 * w + i as u32) * 4) as usize;
            let a = px[s + 3] as u32;
            if a == 0 {
                continue;
            }
            let un = |c: u8| (((c as u32 * 255) + a / 2) / a).min(255) as u8;
            out[d] = un(px[s]);
            out[d + 1] = un(px[s + 1]);
            out[d + 2] = un(px[s + 2]);
            out[d + 3] = a as u8;
        }
    }
    out
}

pub(crate) struct ImageView {
    src: Source,
    map: Transform,
}

impl Canvas {
    /// Draws `path` filled with an image placed by `view.map` (image pixels to user space).
    fn draw_view(&mut self, path: &Path, view: ImageView) {
        if !tf(self.state.ctm).is_finite() {
            return;
        }
        let Source::Pattern { image, .. } = &view.src else { return };
        // The pattern is sampled in user space: bake `map` into a one-off canvas-space source by transforming the path instead.
        let inv = view.map.invert();
        let Some(inv) = inv else { return };
        let mut p = path.clone();
        p = match p.transform(inv) {
            Some(p) => p,
            None => return,
        };
        let saved = self.state.ctm;
        self.state.ctm =
            saved * Affine::new([view.map.sx as f64, view.map.ky as f64, view.map.kx as f64, view.map.sy as f64, view.map.tx as f64, view.map.ty as f64]);
        let src = Source::Pattern { image: image.clone(), repeat_x: false, repeat_y: false };
        self.draw(&p, Kind::Fill(FillRule::Winding), &src);
        self.state.ctm = saved;
    }
}
