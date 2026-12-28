//! Svg filter primitives on premultiplied RGBA8 pixels, shared by both compositors so a filter gives the same bytes on the GPU
//! path and the CPU path. The images between primitives are 8-bit premultiplied like Chrome's, in the colour space the primitive
//! asked for (`color-interpolation-filters`); the maths inside a primitive is f32 (feTurbulence is f64, as the spec's code is).
//!
//! usvg resolves the filter: units, subregions, default inputs and `result` names. This module only runs it.

use crate::lighting::{Light, Shading};
use crate::turbulence::{self, Noise};
use std::sync::OnceLock;
use usvg::BlendMode;
use usvg::filter::{
    ColorChannel, ColorInterpolation, ColorMatrixKind, CompositeOperator, EdgeMode, Filter, Input, Kind, LightSource, MorphologyOperator, Primitive,
    TransferFunction, TurbulenceKind,
};
use ve_paint::blur_sigma;
use ve_paint::svgfilter::{Facts, SvgFilter, inputs};

struct Img {
    w: usize,
    h: usize,
    /// Premultiplied RGBA8.
    d: Vec<u8>,
    linear: bool,
}

impl Img {
    fn clear(w: usize, h: usize, linear: bool) -> Img {
        Img { w, h, d: vec![0; w * h * 4], linear }
    }
}

struct Luts {
    s2l: Vec<f32>,
    l2s: Vec<f32>,
}

const S2L: usize = 1024;
const L2S: usize = 4096;

fn luts() -> &'static Luts {
    static L: OnceLock<Luts> = OnceLock::new();
    L.get_or_init(|| {
        let s2l = (0..=S2L)
            .map(|i| {
                let v = i as f64 / S2L as f64;
                (if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }) as f32
            })
            .collect();
        let l2s = (0..=L2S)
            .map(|i| {
                let v = i as f64 / L2S as f64;
                (if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) as f32
            })
            .collect();
        Luts { s2l, l2s }
    })
}

fn interp(table: &[f32], n: usize, v: f32) -> f32 {
    let x = v.clamp(0.0, 1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    let f = x - i as f32;
    table[i] + (table[i + 1] - table[i]) * f
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8)
}

/// Runs `f(row, row_bytes)` on every row, spread over threads. Each row is independent, so the order does not matter.
fn rows(data: &mut [u8], w: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let stride = w * 4;
    if stride == 0 {
        return;
    }
    let h = data.len() / stride;
    let n = threads().min(h.max(1));
    if n <= 1 || h < 32 {
        for (y, row) in data.chunks_exact_mut(stride).enumerate() {
            f(y, row);
        }
        return;
    }
    let per = h.div_ceil(n);
    std::thread::scope(|s| {
        for (k, chunk) in data.chunks_mut(per * stride).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (i, row) in chunk.chunks_exact_mut(stride).enumerate() {
                    f(k * per + i, row);
                }
            });
        }
    });
}

fn unpremul(p: &[u8]) -> [f32; 4] {
    let a = p[3] as f32 / 255.0;
    if p[3] == 0 {
        return [0.0; 4];
    }
    let k = 255.0 / p[3] as f32;
    [(p[0] as f32 * k / 255.0).min(1.0), (p[1] as f32 * k / 255.0).min(1.0), (p[2] as f32 * k / 255.0).min(1.0), a]
}

fn put_premul(p: &mut [u8], c: [f32; 4]) {
    let a = c[3].clamp(0.0, 1.0);
    p[3] = (a * 255.0 + 0.5) as u8;
    for k in 0..3 {
        p[k] = (c[k].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    }
}

/// `src` as `linear` or sRGB.
fn convert(src: &Img, linear: bool) -> Img {
    if src.linear == linear {
        return Img { w: src.w, h: src.h, d: src.d.clone(), linear };
    }
    let mut out = Img { w: src.w, h: src.h, d: src.d.clone(), linear };
    let l = luts();
    let table: &[f32] = if linear { &l.s2l } else { &l.l2s };
    let n = if linear { S2L } else { L2S };
    let one = |p: &mut [u8]| {
        let mut c = unpremul(p);
        for v in c.iter_mut().take(3) {
            *v = interp(table, n, *v);
        }
        put_premul(p, c);
    };
    let opaque: [u8; 256] = std::array::from_fn(|v| {
        let mut p = [v as u8, 0, 0, 255];
        one(&mut p);
        p[0]
    });
    rows(&mut out.d, src.w, |_, row| {
        for p in row.chunks_exact_mut(4) {
            match p[3] {
                0 => {}
                255 => p[..3].iter_mut().for_each(|v| *v = opaque[*v as usize]),
                _ => one(p),
            }
        }
    });
    out
}

/// A pixel map on the unpremultiplied colours.
fn map(src: &Img, f: impl Fn([f32; 4]) -> [f32; 4] + Sync) -> Img {
    let mut out = Img { w: src.w, h: src.h, d: src.d.clone(), linear: src.linear };
    rows(&mut out.d, src.w, |_, row| {
        for p in row.chunks_exact_mut(4) {
            put_premul(p, f(unpremul(p)));
        }
    });
    out
}

/// The sRGB colour of a flood in the working space.
fn flood_color(c: [f32; 3], linear: bool) -> [f32; 3] {
    if !linear {
        return c;
    }
    let l = luts();
    c.map(|v| interp(&l.s2l, S2L, v))
}

fn matrix_of(kind: &ColorMatrixKind) -> [f32; 20] {
    match kind {
        ColorMatrixKind::Matrix(m) => {
            let mut out = [0.0; 20];
            for (o, v) in out.iter_mut().zip(m) {
                *o = *v;
            }
            out
        }
        ColorMatrixKind::Saturate(s) => {
            let s = s.get();
            [
                0.213 + 0.787 * s,
                0.715 - 0.715 * s,
                0.072 - 0.072 * s,
                0.0,
                0.0,
                0.213 - 0.213 * s,
                0.715 + 0.285 * s,
                0.072 - 0.072 * s,
                0.0,
                0.0,
                0.213 - 0.213 * s,
                0.715 - 0.715 * s,
                0.072 + 0.928 * s,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ]
        }
        ColorMatrixKind::HueRotate(deg) => {
            let (s, c) = deg.to_radians().sin_cos();
            [
                0.213 + c * 0.787 - s * 0.213,
                0.715 - c * 0.715 - s * 0.715,
                0.072 - c * 0.072 + s * 0.928,
                0.0,
                0.0,
                0.213 - c * 0.213 + s * 0.143,
                0.715 + c * 0.285 + s * 0.140,
                0.072 - c * 0.072 - s * 0.283,
                0.0,
                0.0,
                0.213 - c * 0.213 - s * 0.787,
                0.715 - c * 0.715 + s * 0.715,
                0.072 + c * 0.928 + s * 0.072,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                0.0,
            ]
        }
        ColorMatrixKind::LuminanceToAlpha => [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2125, 0.7154, 0.0721, 0.0, 0.0],
    }
}

fn transfer(f: &TransferFunction, v: f32) -> f32 {
    match f {
        TransferFunction::Identity => v,
        TransferFunction::Table(t) => {
            let n = t.len() - 1;
            if n == 0 {
                return t[0];
            }
            let k = ((v * n as f32) as usize).min(n - 1);
            t[k] + (v - k as f32 / n as f32) * n as f32 * (t[k + 1] - t[k])
        }
        TransferFunction::Discrete(t) => {
            let n = t.len();
            t[((v * n as f32) as usize).min(n - 1)]
        }
        TransferFunction::Linear { slope, intercept } => slope * v + intercept,
        TransferFunction::Gamma { amplitude, exponent, offset } => amplitude * v.powf(*exponent) + offset,
    }
}

fn blend_channel(mode: BlendMode, cb: f32, cs: f32) -> f32 {
    match mode {
        BlendMode::Normal => cs,
        BlendMode::Multiply => cb * cs,
        BlendMode::Screen => cb + cs - cb * cs,
        BlendMode::Overlay => blend_channel(BlendMode::HardLight, cs, cb),
        BlendMode::Darken => cb.min(cs),
        BlendMode::Lighten => cb.max(cs),
        BlendMode::ColorDodge => {
            if cb == 0.0 {
                0.0
            } else if cs >= 1.0 {
                1.0
            } else {
                (cb / (1.0 - cs)).min(1.0)
            }
        }
        BlendMode::ColorBurn => {
            if cb >= 1.0 {
                1.0
            } else if cs <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - cb) / cs).min(1.0)
            }
        }
        BlendMode::HardLight => {
            if cs <= 0.5 {
                cb * 2.0 * cs
            } else {
                let s = 2.0 * cs - 1.0;
                cb + s - cb * s
            }
        }
        BlendMode::SoftLight => {
            if cs <= 0.5 {
                cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
            } else {
                let d = if cb <= 0.25 { ((16.0 * cb - 12.0) * cb + 4.0) * cb } else { cb.sqrt() };
                cb + (2.0 * cs - 1.0) * (d - cb)
            }
        }
        BlendMode::Difference => (cb - cs).abs(),
        BlendMode::Exclusion => cb + cs - 2.0 * cb * cs,
        BlendMode::Hue | BlendMode::Saturation | BlendMode::Color | BlendMode::Luminosity => cs,
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    let mut c = c;
    if n < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let (n, x) = (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]));
    if x > n { c.map(|v| (v - n) * s / (x - n)) } else { [0.0; 3] }
}

/// The blend function `B(cb, cs)` of the compositing spec on unpremultiplied colours, the non-separable modes included.
fn blend_rgb(mode: BlendMode, cb: [f32; 3], cs: [f32; 3]) -> [f32; 3] {
    match mode {
        BlendMode::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
        BlendMode::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
        BlendMode::Color => set_lum(cs, lum(cb)),
        BlendMode::Luminosity => set_lum(cb, lum(cs)),
        _ => [0, 1, 2].map(|k| blend_channel(mode, cb[k], cs[k])),
    }
}

fn pix(img: &Img, i: usize) -> [f32; 4] {
    let p = &img.d[i * 4..i * 4 + 4];
    [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]
}

fn put(out: &mut [u8], c: [f32; 4]) {
    let a = c[3].clamp(0.0, 1.0);
    for k in 0..3 {
        out[k] = (c[k].clamp(0.0, a) * 255.0 + 0.5) as u8;
    }
    out[3] = (a * 255.0 + 0.5) as u8;
}

/// `a` over `b`, premultiplied.
fn over(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let k = 1.0 - a[3];
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k, a[3] + b[3] * k]
}

struct Ctx {
    w: usize,
    h: usize,
    /// Filter user space to region pixels: `x * sx + ox`, `y * sy + oy`.
    sx: f64,
    sy: f64,
    ox: f64,
    oy: f64,
}

impl Ctx {
    /// A user space rectangle as the pixel rectangle `(x0, y0, x1, y1)` of the region, clipped to it.
    fn pixel_rect(&self, r: usvg::NonZeroRect) -> (usize, usize, usize, usize) {
        let x0 = (r.x() as f64 * self.sx + self.ox).floor().max(0.0) as usize;
        let y0 = (r.y() as f64 * self.sy + self.oy).floor().max(0.0) as usize;
        let x1 = (((r.x() + r.width()) as f64 * self.sx + self.ox).ceil().max(0.0) as usize).min(self.w);
        let y1 = (((r.y() + r.height()) as f64 * self.sy + self.oy).ceil().max(0.0) as usize).min(self.h);
        (x0.min(x1), y0.min(y1), x1, y1)
    }
}

fn clip_to(img: &mut Img, (x0, y0, x1, y1): (usize, usize, usize, usize)) {
    let w = img.w;
    rows(&mut img.d, w, |y, row| {
        for (x, p) in row.chunks_exact_mut(4).enumerate() {
            if x < x0 || x >= x1 || y < y0 || y >= y1 {
                p.fill(0);
            }
        }
    });
}

struct Run<'a> {
    ctx: &'a Ctx,
    source: &'a Img,
    region: usvg::NonZeroRect,
    /// Each primitive's `result` name, image and subregion.
    results: Vec<(String, Img, usvg::NonZeroRect)>,
}

impl Run<'_> {
    fn input(&self, i: &Input, linear: bool) -> Result<Img, String> {
        let src = match i {
            Input::SourceGraphic => Some(self.source),
            Input::SourceAlpha => {
                let mut a = Img { w: self.source.w, h: self.source.h, d: self.source.d.clone(), linear: false };
                for p in a.d.chunks_exact_mut(4) {
                    p[0] = 0;
                    p[1] = 0;
                    p[2] = 0;
                }
                return Ok(convert(&Img { linear, ..a }, linear));
            }
            Input::Reference(name) => self.results.iter().rev().find(|(n, ..)| n == name).or(self.results.last()).map(|(_, v, _)| v),
        };
        let src = src.ok_or_else(|| "a filter primitive reads a result that does not exist".to_string())?;
        Ok(convert(src, linear))
    }

    /// The subregion of the primitive an input names.
    fn input_rect(&self, i: &Input) -> usvg::NonZeroRect {
        match i {
            Input::SourceGraphic | Input::SourceAlpha => self.region,
            Input::Reference(name) => self.results.iter().rev().find(|(n, ..)| n == name).or(self.results.last()).map_or(self.region, |r| r.2),
        }
    }

    fn primitive(&self, p: &Primitive, facts: &Facts) -> Result<Img, String> {
        let c = self.ctx;
        let linear = p.color_interpolation() == ColorInterpolation::LinearRGB;
        let (w, h) = (c.w, c.h);
        let inp = |i: &Input| self.input(i, linear);
        let mut out = match p.kind() {
            Kind::Flood(f) => {
                let col = flood_color([f.color().red as f32 / 255.0, f.color().green as f32 / 255.0, f.color().blue as f32 / 255.0], linear);
                let a = f.opacity().get();
                let mut img = Img::clear(w, h, linear);
                let px = {
                    let mut q = [0u8; 4];
                    put_premul(&mut q, [col[0], col[1], col[2], a]);
                    q
                };
                for p in img.d.chunks_exact_mut(4) {
                    p.copy_from_slice(&px);
                }
                img
            }
            Kind::Offset(o) => shifted(&inp(o.input())?, ((o.dx() as f64 * c.sx).round() as i64, (o.dy() as f64 * c.sy).round() as i64)),
            Kind::GaussianBlur(b) => blurred(&inp(b.input())?, blur_sigma(b.std_dev_x().get(), c.sx), blur_sigma(b.std_dev_y().get(), c.sy)),
            Kind::DropShadow(d) => {
                let src = inp(d.input())?;
                let blur = blurred(&src, blur_sigma(d.std_dev_x().get(), c.sx), blur_sigma(d.std_dev_y().get(), c.sy));
                let shadow = shifted(&blur, ((d.dx() as f64 * c.sx).round() as i64, (d.dy() as f64 * c.sy).round() as i64));
                let col = flood_color([d.color().red as f32 / 255.0, d.color().green as f32 / 255.0, d.color().blue as f32 / 255.0], linear);
                let k = d.opacity().get();
                let mut img = Img::clear(w, h, linear);
                for (i, out) in img.d.chunks_exact_mut(4).enumerate() {
                    let a = shadow.d[i * 4 + 3] as f32 / 255.0 * k;
                    put(out, over(pix(&src, i), [col[0] * a, col[1] * a, col[2] * a, a]));
                }
                img
            }
            Kind::Morphology(m) => {
                let r = |flat: bool, v: f32, s: f64| if flat { 0 } else { (v as f64 * s).round() as usize };
                morphology(
                    &inp(m.input())?,
                    m.operator() == MorphologyOperator::Dilate,
                    (r(facts.flat.0, m.radius_x().get(), c.sx), r(facts.flat.1, m.radius_y().get(), c.sy)),
                )
            }
            Kind::ConvolveMatrix(m) => convolve(&inp(m.input())?, m, c.pixel_rect(self.input_rect(m.input()))),
            Kind::Tile(t) => {
                let src = inp(t.input())?;
                let (tx0, ty0, tx1, ty1) = c.pixel_rect(self.input_rect(t.input()));
                let (tw, th) = (tx1.saturating_sub(tx0), ty1.saturating_sub(ty0));
                let mut img = Img::clear(w, h, linear);
                if tw > 0 && th > 0 {
                    for y in 0..h {
                        let sy = ty0 + (y + th - ty0 % th) % th;
                        for x in 0..w {
                            let sx = tx0 + (x + tw - tx0 % tw) % tw;
                            let (s, o) = ((sy * w + sx) * 4, (y * w + x) * 4);
                            img.d[o..o + 4].copy_from_slice(&src.d[s..s + 4]);
                        }
                    }
                }
                img
            }
            Kind::ColorMatrix(m) => {
                let src = inp(m.input())?;
                let k = matrix_of(m.kind());
                let mut img = map(&src, |c| {
                    let [r, g, b, a] = c;
                    let row = |i: usize| k[i * 5] * r + k[i * 5 + 1] * g + k[i * 5 + 2] * b + k[i * 5 + 3] * a + k[i * 5 + 4];
                    [row(0), row(1), row(2), row(3)]
                });
                img.linear = linear;
                img
            }
            Kind::ComponentTransfer(t) => {
                let src = inp(t.input())?;
                let mut img = map(&src, |c| [transfer(t.func_r(), c[0]), transfer(t.func_g(), c[1]), transfer(t.func_b(), c[2]), transfer(t.func_a(), c[3])]);
                img.linear = linear;
                img
            }
            Kind::Blend(b) => {
                let (top, bottom) = (inp(b.input1())?, inp(b.input2())?);
                let mode = b.mode();
                let mut img = Img::clear(w, h, linear);
                let n = threads().min(h.max(1));
                let per = h.div_ceil(n.max(1)).max(1) * w * 4;
                std::thread::scope(|s| {
                    for (k, chunk) in img.d.chunks_mut(per).enumerate() {
                        let (top, bottom) = (&top, &bottom);
                        s.spawn(move || {
                            for (i, out) in chunk.chunks_exact_mut(4).enumerate() {
                                let idx = k * per / 4 + i;
                                let (cs, cb) = (pix(top, idx), pix(bottom, idx));
                                let (a_s, a_b) = (cs[3], cb[3]);
                                let un = |c: [f32; 4]| if c[3] > 0.0 { [c[0] / c[3], c[1] / c[3], c[2] / c[3]] } else { [0.0; 3] };
                                let (us, ub) = (un(cs), un(cb));
                                let mixed = blend_rgb(mode, ub, us);
                                let mut r = [0.0f32; 4];
                                for ch in 0..3 {
                                    r[ch] = (1.0 - a_b) * cs[ch] + (1.0 - a_s) * cb[ch] + a_s * a_b * mixed[ch];
                                }
                                r[3] = a_s + a_b - a_s * a_b;
                                put(out, r);
                            }
                        });
                    }
                });
                img
            }
            Kind::Composite(cp) => {
                let (a, b) = (inp(cp.input1())?, inp(cp.input2())?);
                let op = cp.operator();
                let mut img = Img::clear(w, h, linear);
                for (i, out) in img.d.chunks_exact_mut(4).enumerate() {
                    let (pa, pb) = (pix(&a, i), pix(&b, i));
                    let (aa, ab) = (pa[3], pb[3]);
                    let r = match op {
                        CompositeOperator::Over => over(pa, pb),
                        CompositeOperator::In => pa.map(|v| v * ab),
                        CompositeOperator::Out => pa.map(|v| v * (1.0 - ab)),
                        CompositeOperator::Atop => [0, 1, 2, 3].map(|k| pa[k] * ab + pb[k] * (1.0 - aa)),
                        CompositeOperator::Xor => [0, 1, 2, 3].map(|k| pa[k] * (1.0 - ab) + pb[k] * (1.0 - aa)),
                        CompositeOperator::Arithmetic { k1, k2, k3, k4 } => {
                            let mut r = [0.0f32; 4];
                            for k in 0..4 {
                                r[k] = (k1 * pa[k] * pb[k] + k2 * pa[k] + k3 * pb[k] + k4).clamp(0.0, 1.0);
                            }
                            r
                        }
                    };
                    put(out, r);
                }
                img
            }
            Kind::Merge(m) => {
                let mut img = Img::clear(w, h, linear);
                for i in m.inputs() {
                    let src = inp(i)?;
                    for (k, out) in img.d.chunks_exact_mut(4).enumerate() {
                        let r = over(pix(&src, k), pix_slice(out));
                        put(out, r);
                    }
                }
                img
            }
            Kind::DisplacementMap(d) => {
                let (src, map) = (inp(d.input1())?, inp(d.input2())?);
                let (sx, sy) = (d.scale() as f64 * c.sx, d.scale() as f64 * c.sy);
                let chan = |c: ColorChannel, m: [f32; 4]| match c {
                    ColorChannel::R => m[0],
                    ColorChannel::G => m[1],
                    ColorChannel::B => m[2],
                    ColorChannel::A => m[3],
                } as f64;
                let mut img = Img::clear(w, h, linear);
                for y in 0..h {
                    for x in 0..w {
                        let m = unpremul(&map.d[(y * w + x) * 4..(y * w + x) * 4 + 4]);
                        let px = (x as f64 + sx * (chan(d.x_channel_selector(), m) - 0.5)).round() as i64;
                        let py = (y as f64 + sy * (chan(d.y_channel_selector(), m) - 0.5)).round() as i64;
                        if px >= 0 && py >= 0 && px < w as i64 && py < h as i64 {
                            let s = (py as usize * w + px as usize) * 4;
                            let o = (y * w + x) * 4;
                            img.d[o..o + 4].copy_from_slice(&src.d[s..s + 4]);
                        }
                    }
                }
                img
            }
            Kind::Turbulence(t) => self.turbulence(t, p.rect(), linear),
            Kind::DiffuseLighting(l) => {
                self.lighting(&inp(l.input())?, (l.surface_scale(), l.diffuse_constant(), None), l.lighting_color(), l.light_source(), linear)
            }
            Kind::SpecularLighting(l) => self.lighting(
                &inp(l.input())?,
                (l.surface_scale(), 1.0, Some((l.specular_constant(), l.specular_exponent()))),
                l.lighting_color(),
                l.light_source(),
                linear,
            ),
            other => return Err(format!("the filter primitive {} is not supported", kind_name(other))),
        };
        out.linear = linear;
        clip_to(&mut out, c.pixel_rect(facts.subregion));
        Ok(out)
    }

    /// `(surface_scale, kd, specular)` as in `lighting::Shading`.
    fn lighting(&self, src: &Img, (surface_scale, kd, specular): (f32, f32, Option<(f32, f32)>), color: usvg::Color, source: LightSource, linear: bool) -> Img {
        let c = self.ctx;
        let to_px = |x: f32, y: f32, z: f32| [(x as f64 * c.sx + c.ox) as f32, (y as f64 * c.sy + c.oy) as f32, (z as f64 * (c.sx + c.sy) / 2.0) as f32];
        let light = match source {
            LightSource::DistantLight(d) => {
                let (az, el) = (d.azimuth.to_radians(), d.elevation.to_radians());
                Light::Distant([az.cos() * el.cos(), az.sin() * el.cos(), el.sin()])
            }
            LightSource::PointLight(p) => Light::Point(to_px(p.x, p.y, p.z)),
            LightSource::SpotLight(s) => {
                let at = to_px(s.x, s.y, s.z);
                let to = to_px(s.points_at_x, s.points_at_y, s.points_at_z);
                let dir = [to[0] - at[0], to[1] - at[1], to[2] - at[2]];
                let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(f32::MIN_POSITIVE);
                let cone = s.limiting_cone_angle.map_or(90.0, f32::abs);
                Light::Spot { at, dir: dir.map(|v| v / len), exponent: s.specular_exponent.get().clamp(1.0, 128.0), cos_outer: cone.to_radians().cos() }
            }
        };
        // Skia maps surfaceScale into layer pixels like a z length, so the relief looks the same at any resolution.
        let surface_scale = (surface_scale as f64 * (c.sx + c.sy) / 2.0) as f32;
        let shading = Shading {
            surface_scale,
            kd,
            specular,
            color: flood_color([color.red as f32 / 255.0, color.green as f32 / 255.0, color.blue as f32 / 255.0], linear),
        };
        Img { w: src.w, h: src.h, d: crate::lighting::light(&src.d, src.w, src.h, &shading, light), linear }
    }

    fn turbulence(&self, t: &usvg::filter::Turbulence, sub: usvg::NonZeroRect, linear: bool) -> Img {
        let c = self.ctx;
        let noise = Noise::new(t.seed() as i64);
        let params = turbulence::Params {
            base_x: t.base_frequency_x().get() as f64,
            base_y: t.base_frequency_y().get() as f64,
            octaves: t.num_octaves(),
            fractal_sum: t.kind() == TurbulenceKind::FractalNoise,
            stitch: t.stitch_tiles(),
            tile: [sub.x() as f64, sub.y() as f64, sub.width() as f64, sub.height() as f64],
        };
        let (x0, y0, x1, y1) = c.pixel_rect(sub);
        let mut img = Img::clear(c.w, c.h, linear);
        let w = c.w;
        rows(&mut img.d, w, |y, row| {
            if y < y0 || y >= y1 {
                return;
            }
            let uy = (y as f64 + 0.5 - c.oy) / c.sy + 0.5;
            for x in x0..x1 {
                let ux = (x as f64 + 0.5 - c.ox) / c.sx + 0.5;
                let [r, g, b, a] = params.pixel(&noise, [ux, uy]);
                let ap = a as u32;
                let pm = |v: u8| ((v as u32 * ap + 127) / 255) as u8;
                row[x * 4..x * 4 + 4].copy_from_slice(&[pm(r), pm(g), pm(b), a]);
            }
        });
        img
    }
}

/// The rectangle `(x0, y0, x1, y1)` that holds every pixel with something in it.
fn ink(img: &Img) -> Option<(usize, usize, usize, usize)> {
    let mut found: Option<(usize, usize, usize, usize)> = None;
    for (y, row) in img.d.chunks_exact(img.w.max(1) * 4).enumerate() {
        let Some(first) = row.iter().position(|v| *v != 0) else { continue };
        let last = row.iter().rposition(|v| *v != 0).unwrap_or(first);
        let (x0, x1) = (first / 4, last / 4 + 1);
        found = Some(found.map_or((x0, y, x1, y + 1), |f| (f.0.min(x0), f.1, f.2.max(x1), y + 1)));
    }
    found
}

fn blurred(src: &Img, sx: f32, sy: f32) -> Img {
    let mut img = Img::clear(src.w, src.h, src.linear);
    let Some((x0, y0, x1, y1)) = ink(src) else { return img };
    let reach = |sigma: f32| if sigma > 0.0 { crate::blur::reach(sigma) as usize } else { 0 };
    let (rx, ry) = (reach(sx), reach(sy));
    let (x0, y0, x1, y1) = (x0.saturating_sub(rx), y0.saturating_sub(ry), (x1 + rx).min(src.w), (y1 + ry).min(src.h));
    let (w, h) = (x1 - x0, y1 - y0);
    let part = |y: usize| ((y0 + y) * src.w + x0) * 4..((y0 + y) * src.w + x1) * 4;
    let mut buf: Vec<f32> = (0..h).flat_map(|y| &src.d[part(y)]).map(|v| *v as f32 / 255.0).collect();
    crate::blur::gaussian_xy(&mut buf, w, h, sx, sy);
    for (y, row) in buf.chunks_exact(w * 4).enumerate() {
        for (d, v) in img.d[part(y)].iter_mut().zip(row) {
            *d = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    img
}

/// `src` moved by whole pixels; what comes in from outside is transparent.
fn shifted(src: &Img, (dx, dy): (i64, i64)) -> Img {
    let (w, h) = (src.w, src.h);
    let mut img = Img::clear(w, h, src.linear);
    for y in 0..h as i64 {
        let sy = y - dy;
        if sy < 0 || sy >= h as i64 {
            continue;
        }
        for x in 0..w as i64 {
            let sx = x - dx;
            if sx >= 0 && sx < w as i64 {
                let (s, d) = ((sy as usize * w + sx as usize) * 4, (y as usize * w + x as usize) * 4);
                img.d[d..d + 4].copy_from_slice(&src.d[s..s + 4]);
            }
        }
    }
    img
}

/// feMorphology: the per-channel minimum (erode) or maximum (dilate) over a `2r + 1` window, one axis after the other, the
/// window cut at the image edge as Skia does.
fn morphology(src: &Img, dilate: bool, (rx, ry): (usize, usize)) -> Img {
    let (w, h) = (src.w, src.h);
    let pick = |a: u8, b: u8| if dilate { a.max(b) } else { a.min(b) };
    let mut mid = Img { w, h, d: src.d.clone(), linear: src.linear };
    if rx > 0 {
        rows(&mut mid.d, w, |y, row| {
            let srow = &src.d[y * w * 4..(y + 1) * w * 4];
            for x in 0..w {
                let (lo, hi) = (x.saturating_sub(rx), (x + rx).min(w - 1));
                for c in 0..4 {
                    row[x * 4 + c] = (lo..=hi).map(|i| srow[i * 4 + c]).reduce(pick).unwrap_or(0);
                }
            }
        });
    }
    if ry == 0 {
        return mid;
    }
    let mut out = Img::clear(w, h, src.linear);
    rows(&mut out.d, w, |y, row| {
        let (lo, hi) = (y.saturating_sub(ry), (y + ry).min(h - 1));
        for (i, v) in row.iter_mut().enumerate() {
            *v = (lo..=hi).map(|j| mid.d[j * w * 4 + i]).reduce(pick).unwrap_or(0);
        }
    });
    out
}

/// feConvolveMatrix as Blink runs it through Skia: the kernel turned half a circle, `kernelUnitLength` ignored (one device
/// pixel per cell), the edge mode applied at the input's subregion. With `preserveAlpha` the colours are convolved
/// unpremultiplied and keep the source alpha.
fn convolve(src: &Img, m: &usvg::filter::ConvolveMatrix, (ex0, ey0, ex1, ey1): (usize, usize, usize, usize)) -> Img {
    let (w, h) = (src.w, src.h);
    let k = m.matrix();
    let (cols, rws) = (k.columns() as i64, k.rows() as i64);
    let (tx, ty) = (k.target_x() as i64, k.target_y() as i64);
    let gain = 1.0 / m.divisor().get();
    let bias = m.bias();
    let preserve = m.preserve_alpha();
    let mut out = Img::clear(w, h, src.linear);
    if ex1 <= ex0 || ey1 <= ey0 {
        return out;
    }
    let (ew, eh) = ((ex1 - ex0) as i64, (ey1 - ey0) as i64);
    let fetch = |x: i64, y: i64| -> Option<[f32; 4]> {
        let (lx, ly) = (x - ex0 as i64, y - ey0 as i64);
        let (lx, ly) = match m.edge_mode() {
            EdgeMode::None => {
                if lx < 0 || ly < 0 || lx >= ew || ly >= eh {
                    return None;
                }
                (lx, ly)
            }
            EdgeMode::Duplicate => (lx.clamp(0, ew - 1), ly.clamp(0, eh - 1)),
            EdgeMode::Wrap => (lx.rem_euclid(ew), ly.rem_euclid(eh)),
        };
        let i = (ly as usize + ey0) * w + lx as usize + ex0;
        Some(if preserve { unpremul(&src.d[i * 4..i * 4 + 4]) } else { pix(src, i) })
    };
    rows(&mut out.d, w, |y, row| {
        for x in 0..w {
            let mut sum = [0.0f32; 4];
            for cy in 0..rws {
                for cx in 0..cols {
                    let weight = k.get((cols - 1 - cx) as u32, (rws - 1 - cy) as u32);
                    if let Some(p) = fetch(x as i64 + cx - tx, y as i64 + cy - ty) {
                        for c in 0..4 {
                            sum[c] += p[c] * weight;
                        }
                    }
                }
            }
            let px = &mut row[x * 4..x * 4 + 4];
            if preserve {
                let a = src.d[(y * w + x) * 4 + 3] as f32 / 255.0;
                put_premul(px, [sum[0] * gain + bias, sum[1] * gain + bias, sum[2] * gain + bias, a]);
            } else {
                put(px, sum.map(|v| v * gain + bias));
            }
        }
    });
    out
}

fn pix_slice(p: &[u8]) -> [f32; 4] {
    [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, p[3] as f32 / 255.0]
}

fn kind_name(k: &Kind) -> &'static str {
    match k {
        Kind::Blend(_) => "feBlend",
        Kind::ColorMatrix(_) => "feColorMatrix",
        Kind::ComponentTransfer(_) => "feComponentTransfer",
        Kind::Composite(_) => "feComposite",
        Kind::ConvolveMatrix(_) => "feConvolveMatrix",
        Kind::DiffuseLighting(_) => "feDiffuseLighting",
        Kind::DisplacementMap(_) => "feDisplacementMap",
        Kind::DropShadow(_) => "feDropShadow",
        Kind::Flood(_) => "feFlood",
        Kind::GaussianBlur(_) => "feGaussianBlur",
        Kind::Image(_) => "feImage",
        Kind::Merge(_) => "feMerge",
        Kind::Morphology(_) => "feMorphology",
        Kind::Offset(_) => "feOffset",
        Kind::SpecularLighting(_) => "feSpecularLighting",
        Kind::Tile(_) => "feTile",
        Kind::Turbulence(_) => "feTurbulence",
    }
}

/// Whether any primitive reads the element's own pixels. A filter that does not (grain from feTurbulence alone) needs no readback.
pub fn reads_source(f: &Filter) -> bool {
    f.primitives().iter().any(|p| inputs(p.kind()).iter().any(|i| matches!(i, Input::SourceGraphic | Input::SourceAlpha)))
}

/// Runs `filter` on `px`, the premultiplied RGBA8 pixels (`w` x `h`) of the element's layer, in place. `to_texture` maps the
/// filter's user space to these pixels; it must be a scale and a translation.
pub fn apply(svg: &SvgFilter, to_texture: [f64; 6], px: &mut [u8], w: usize, h: usize) -> Result<(), String> {
    let filter = &*svg.filter;
    let [a, b, c, d, e, f] = to_texture;
    if b.abs() > 1e-6 || c.abs() > 1e-6 || a <= 0.0 || d <= 0.0 {
        return Err("an svg filter on an element that is rotated, skewed or mirrored is not supported".into());
    }
    let r = filter.rect();
    let x0 = ((r.x() as f64 * a + e).floor().max(0.0) as usize).min(w);
    let y0 = ((r.y() as f64 * d + f).floor().max(0.0) as usize).min(h);
    let x1 = (((r.x() + r.width()) as f64 * a + e).ceil().max(0.0) as usize).min(w);
    let y1 = (((r.y() + r.height()) as f64 * d + f).ceil().max(0.0) as usize).min(h);
    let (rw, rh) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
    let mut source = Img::clear(rw, rh, false);
    for y in 0..rh {
        let s = ((y0 + y) * w + x0) * 4;
        source.d[y * rw * 4..(y + 1) * rw * 4].copy_from_slice(&px[s..s + rw * 4]);
    }
    px.fill(0);
    if rw == 0 || rh == 0 {
        return Ok(());
    }
    let ctx = Ctx { w: rw, h: rh, sx: a, sy: d, ox: e - x0 as f64, oy: f - y0 as f64 };
    let mut run = Run { ctx: &ctx, source: &source, region: r, results: Vec::new() };
    for (p, facts) in filter.primitives().iter().zip(svg.facts.iter()) {
        let out = run.primitive(p, facts)?;
        run.results.push((p.result().to_string(), out, facts.subregion));
    }
    let Some((_, result, _)) = run.results.last() else { return Ok(()) };
    let result = convert(result, false);
    for y in 0..rh {
        let s = ((y0 + y) * w + x0) * 4;
        px[s..s + rw * 4].copy_from_slice(&result.d[y * rw * 4..(y + 1) * rw * 4]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: usize = 9;

    /// Runs the primitives `body` on an `N` x `N` image whose pixels are `src`, in sRGB, over the whole image.
    fn run(body: &str, src: impl Fn(usize, usize) -> [u8; 4]) -> Vec<[u8; 4]> {
        let markup = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{N}' height='{N}'><filter id='f' x='0' y='0' width='100%' height='100%' color-interpolation-filters='sRGB'>{body}</filter><rect width='{N}' height='{N}' filter='url(#f)'/></svg>"
        );
        let (f, _) = ve_paint::svgfilter::resolve(&markup, (0.0, 0.0)).unwrap();
        let mut px: Vec<u8> = (0..N * N).flat_map(|i| src(i % N, i / N)).collect();
        apply(&f, f.to_layer, &mut px, N, N).unwrap();
        px.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect()
    }

    fn dot(x: usize, y: usize) -> [u8; 4] {
        if (x, y) == (4, 4) { [255; 4] } else { [0; 4] }
    }

    fn lit(img: &[[u8; 4]]) -> Vec<(usize, usize)> {
        (0..N * N).filter(|i| img[*i][3] > 0).map(|i| (i % N, i / N)).collect()
    }

    #[test]
    fn non_separable_blends_follow_the_compositing_spec() {
        let (gray, red) = ([0.5f32; 3], [1.0f32, 0.0, 0.0]);
        let l = blend_rgb(BlendMode::Luminosity, gray, red);
        assert!(l.iter().all(|v| (v - 0.3).abs() < 1e-6), "{l:?}");
        assert_eq!(blend_rgb(BlendMode::Saturation, red, gray), set_lum([0.0; 3], lum(red)));
        let c = blend_rgb(BlendMode::Color, gray, red);
        assert!((lum(c) - 0.5).abs() < 1e-5 && c[0] > c[1] && c[1] == c[2], "{c:?}");
        let h = blend_rgb(BlendMode::Hue, [0.2, 0.6, 0.4], [0.0, 0.0, 1.0]);
        assert!((lum(h) - lum([0.2, 0.6, 0.4])).abs() < 1e-5 && (sat(h) - 0.4).abs() < 1e-5 && h[2] > h[0], "{h:?}");
    }

    #[test]
    fn a_blur_of_the_part_with_ink_is_the_blur_of_the_whole_image() {
        let (w, h) = (97, 61);
        let mut img = Img::clear(w, h, false);
        for (x, y) in (40..70).flat_map(|x| (20..33).map(move |y| (x, y))) {
            let a = (x * 7 + y * 13) as u8;
            img.d[(y * w + x) * 4..][..4].copy_from_slice(&[a / 2, a / 3, a, a]);
        }
        for (sx, sy) in [(0.0, 0.0), (2.0, 0.0), (0.0, 7.0), (6.5, 1.5), (12.0, 9.0)] {
            let mut buf: Vec<f32> = img.d.iter().map(|v| *v as f32 / 255.0).collect();
            crate::blur::gaussian_xy(&mut buf, w, h, sx, sy);
            let whole: Vec<u8> = buf.iter().map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8).collect();
            assert_eq!(blurred(&img, sx, sy).d, whole, "deviation {sx} {sy}");
        }
        assert!(blurred(&Img::clear(4, 4, false), 3.0, 3.0).d.iter().all(|v| *v == 0));
    }

    #[test]
    fn a_blur_with_one_zero_deviation_stays_on_its_axis() {
        let row = lit(&run("<feGaussianBlur stdDeviation='1.5 0'/>", dot));
        assert!(row.len() > 3 && row.iter().all(|p| p.1 == 4), "{row:?}");
        let col = lit(&run("<feGaussianBlur stdDeviation='0 1.5'/>", dot));
        assert!(col.len() > 3 && col.iter().all(|p| p.0 == 4), "{col:?}");
    }

    #[test]
    fn morphology_grows_by_its_radius_and_a_zero_axis_stays() {
        assert_eq!(lit(&run("<feMorphology operator='dilate' radius='1'/>", dot)).len(), 9);
        assert_eq!(lit(&run("<feMorphology operator='dilate' radius='0 2'/>", dot)), (2..7).map(|y| (4, y)).collect::<Vec<_>>());
        assert_eq!(lit(&run("<feMorphology operator='dilate'/>", dot)), vec![(4, 4)]);
        let square = |x: usize, y: usize| if (2..7).contains(&x) && (2..7).contains(&y) { [255; 4] } else { [0; 4] };
        assert_eq!(lit(&run("<feMorphology radius='1'/>", square)).len(), 9);
    }

    #[test]
    fn a_drop_shadow_lies_under_its_source_moved_by_dx_dy() {
        let img = run("<feDropShadow dx='2' dy='1' stdDeviation='0' flood-color='#00ff00'/>", dot);
        assert_eq!(img[4 * N + 4], [255; 4]);
        assert_eq!(img[5 * N + 6], [0, 255, 0, 255]);
        assert_eq!(lit(&img).len(), 2);
    }

    #[test]
    fn the_convolution_kernel_is_turned_half_a_circle() {
        let img = run("<feConvolveMatrix order='3' kernelMatrix='1 0 0 0 0 0 0 0 0' edgeMode='none'/>", dot);
        assert_eq!(lit(&img), vec![(3, 3)]);
        let same = run("<feConvolveMatrix order='3' kernelMatrix='0 0 0 0 1 0 0 0 0'/>", dot);
        assert_eq!(lit(&same), vec![(4, 4)]);
        let biased = run("<feConvolveMatrix order='1' kernelMatrix='1' bias='0.5' preserveAlpha='true'/>", |_, _| [0, 0, 0, 128]);
        assert_eq!(biased[0], [64, 64, 64, 128]);
    }

    #[test]
    fn a_tile_repeats_the_subregion_of_its_input() {
        let img = run("<feOffset x='4' y='4' width='2' height='2' result='t'/><feTile in='t'/>", dot);
        assert_eq!(lit(&img), [0, 2, 4, 6, 8].iter().flat_map(|y| [0, 2, 4, 6, 8].map(|x| (x, *y))).collect::<Vec<_>>());
    }

    #[test]
    fn a_primitive_without_a_subregion_takes_the_union_of_its_inputs() {
        let img = run("<feFlood x='3' y='3' width='3' height='3' flood-color='#fff' result='f'/><feGaussianBlur in='f' stdDeviation='2'/>", |_, _| [0; 4]);
        assert!(lit(&img).iter().all(|(x, y)| (3..6).contains(x) && (3..6).contains(y)));
    }
}
