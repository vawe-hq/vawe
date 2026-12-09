//! Svg filter primitives on premultiplied RGBA8 pixels, shared by both compositors so a filter gives the same bytes on the GPU
//! path and the CPU path. The images between primitives are 8-bit premultiplied like Chrome's, in the colour space the primitive
//! asked for (`color-interpolation-filters`); the maths inside a primitive is f32 (feTurbulence is f64, as the spec's code is).
//!
//! usvg resolves the filter: units, subregions, default inputs and `result` names. This module only runs it.

use crate::turbulence::{self, Noise};
use std::sync::OnceLock;
use usvg::BlendMode;
use usvg::filter::{ColorChannel, ColorInterpolation, ColorMatrixKind, CompositeOperator, Filter, Input, Kind, Primitive, TransferFunction, TurbulenceKind};

/// Where the noise of feTurbulence is sampled inside a device pixel, in pixels. Chrome samples at the pixel corner.
const NOISE_OFFSET: f64 = 0.0;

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
    rows(&mut out.d, src.w, |_, row| {
        for p in row.chunks_exact_mut(4) {
            if p[3] == 0 {
                continue;
            }
            let mut c = unpremul(p);
            for v in c.iter_mut().take(3) {
                *v = interp(table, n, *v);
            }
            put_premul(p, c);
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
                0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.0, 0.0,
                0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.0, 0.0,
                0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s, 0.0, 0.0,
                0.0, 0.0, 0.0, 1.0, 0.0,
            ]
        }
        ColorMatrixKind::HueRotate(deg) => {
            let (s, c) = deg.to_radians().sin_cos();
            [
                0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928, 0.0, 0.0,
                0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283, 0.0, 0.0,
                0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072, 0.0, 0.0,
                0.0, 0.0, 0.0, 1.0, 0.0,
            ]
        }
        ColorMatrixKind::LuminanceToAlpha => [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2125, 0.7154, 0.0721, 0.0, 0.0,
        ],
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
    results: Vec<(String, Img)>,
}

impl Run<'_> {
    fn input(&self, i: &Input, linear: bool, last: Option<&Img>) -> Result<Img, String> {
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
            Input::Reference(name) => self.results.iter().rev().find(|(n, _)| n == name).map(|(_, v)| v).or(last),
        };
        let src = src.ok_or_else(|| "a filter primitive reads a result that does not exist".to_string())?;
        Ok(convert(src, linear))
    }

    fn primitive(&self, p: &Primitive, last: Option<&Img>) -> Result<Img, String> {
        let c = self.ctx;
        let linear = p.color_interpolation() == ColorInterpolation::LinearRGB;
        let (w, h) = (c.w, c.h);
        let inp = |i: &Input| self.input(i, linear, last);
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
            Kind::Offset(o) => {
                let src = inp(o.input())?;
                let (dx, dy) = ((o.dx() as f64 * c.sx).round() as i64, (o.dy() as f64 * c.sy).round() as i64);
                let mut img = Img::clear(w, h, linear);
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
            Kind::GaussianBlur(b) => {
                let src = inp(b.input())?;
                let sigma = b.std_dev_x().get() * c.sx as f32;
                let mut buf: Vec<f32> = src.d.iter().map(|v| *v as f32 / 255.0).collect();
                let mut scratch = Vec::new();
                crate::blur::gaussian(&mut buf, &mut scratch, w, h, sigma);
                let mut img = Img::clear(w, h, linear);
                for (d, v) in img.d.iter_mut().zip(&buf) {
                    *d = (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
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
                                let mut r = [0.0f32; 4];
                                for ch in 0..3 {
                                    r[ch] = (1.0 - a_b) * cs[ch] + (1.0 - a_s) * cb[ch] + a_s * a_b * blend_channel(mode, ub[ch], us[ch]);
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
            other => return Err(format!("the filter primitive {} is not supported", kind_name(other))),
        };
        out.linear = linear;
        clip_to(&mut out, c.pixel_rect(p.rect()));
        Ok(out)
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
            let uy = (y as f64 + NOISE_OFFSET - c.oy) / c.sy;
            for x in x0..x1 {
                let ux = (x as f64 + NOISE_OFFSET - c.ox) / c.sx;
                let [r, g, b, a] = params.pixel(&noise, [ux, uy]);
                let ap = a as u32;
                let pm = |v: u8| ((v as u32 * ap + 127) / 255) as u8;
                row[x * 4..x * 4 + 4].copy_from_slice(&[pm(r), pm(g), pm(b), a]);
            }
        });
        img
    }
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

fn reads(i: &Input) -> bool {
    matches!(i, Input::SourceGraphic | Input::SourceAlpha)
}

/// Whether any primitive reads the element's own pixels. A filter that does not (grain from feTurbulence alone) needs no readback.
pub fn reads_source(f: &Filter) -> bool {
    f.primitives().iter().any(|p| match p.kind() {
        Kind::Blend(b) => reads(b.input1()) || reads(b.input2()),
        Kind::ColorMatrix(m) => reads(m.input()),
        Kind::ComponentTransfer(t) => reads(t.input()),
        Kind::Composite(c) => reads(c.input1()) || reads(c.input2()),
        Kind::DisplacementMap(d) => reads(d.input1()) || reads(d.input2()),
        Kind::GaussianBlur(b) => reads(b.input()),
        Kind::Merge(m) => m.inputs().iter().any(reads),
        Kind::Offset(o) => reads(o.input()),
        Kind::Flood(_) | Kind::Turbulence(_) => false,
        Kind::ConvolveMatrix(_) | Kind::DiffuseLighting(_) | Kind::DropShadow(_) | Kind::Image(_) | Kind::Morphology(_) | Kind::SpecularLighting(_) | Kind::Tile(_) => true,
    })
}

/// Runs `filter` on `px`, the premultiplied RGBA8 pixels (`w` x `h`) of the element's layer, in place. `to_texture` maps the
/// filter's user space to these pixels; it must be a scale and a translation.
pub fn apply(filter: &Filter, to_texture: [f64; 6], px: &mut [u8], w: usize, h: usize) -> Result<(), String> {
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
    let mut run = Run { ctx: &ctx, source: &source, results: Vec::new() };
    let mut last: Option<Img> = None;
    for p in filter.primitives() {
        let out = run.primitive(p, last.as_ref())?;
        let stored = Img { w: out.w, h: out.h, d: out.d.clone(), linear: out.linear };
        run.results.push((p.result().to_string(), stored));
        last = Some(out);
    }
    let Some(result) = last else { return Ok(()) };
    let result = convert(&result, false);
    for y in 0..rh {
        let s = ((y0 + y) * w + x0) * 4;
        px[s..s + rw * 4].copy_from_slice(&result.d[y * rw * 4..(y + 1) * rw * 4]);
    }
    Ok(())
}
