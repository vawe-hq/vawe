//! The command stream a page script records (`["fillRect", x, y, w, h]`, ...) and its replay on a `Canvas`.

use std::sync::Arc;

use kurbo::{Affine, BezPath, Shape};
use serde_json::{Value, json};
use tiny_skia::{BlendMode, FillRule, FilterQuality, LineCap, LineJoin, Pixmap};

use crate::path::Pen;
use crate::style::{Source, parse_color};
use crate::text::{glyph_path, parse_font};
use crate::{Align, Baseline, Canvas, Env, ImageRef, Kind, filter, to_skia};

fn n(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn nums<const N: usize>(a: &[Value]) -> Option<[f64; N]> {
    if a.len() < N {
        return None;
    }
    let mut out = [0.0; N];
    for (o, v) in out.iter_mut().zip(a) {
        *o = n(v);
        if !o.is_finite() {
            return None;
        }
    }
    Some(out)
}

fn rule(v: Option<&Value>) -> FillRule {
    if v.and_then(Value::as_str) == Some("evenodd") { FillRule::EvenOdd } else { FillRule::Winding }
}

fn blend(name: &str) -> Option<BlendMode> {
    Some(match name {
        "source-over" => BlendMode::SourceOver,
        "source-in" => BlendMode::SourceIn,
        "source-out" => BlendMode::SourceOut,
        "source-atop" => BlendMode::SourceAtop,
        "destination-over" => BlendMode::DestinationOver,
        "destination-in" => BlendMode::DestinationIn,
        "destination-out" => BlendMode::DestinationOut,
        "destination-atop" => BlendMode::DestinationAtop,
        "lighter" => BlendMode::Plus,
        "copy" => BlendMode::Source,
        "xor" => BlendMode::Xor,
        "multiply" => BlendMode::Multiply,
        "screen" => BlendMode::Screen,
        "overlay" => BlendMode::Overlay,
        "darken" => BlendMode::Darken,
        "lighten" => BlendMode::Lighten,
        "color-dodge" => BlendMode::ColorDodge,
        "color-burn" => BlendMode::ColorBurn,
        "hard-light" => BlendMode::HardLight,
        "soft-light" => BlendMode::SoftLight,
        "difference" => BlendMode::Difference,
        "exclusion" => BlendMode::Exclusion,
        "hue" => BlendMode::Hue,
        "saturation" => BlendMode::Saturation,
        "color" => BlendMode::Color,
        "luminosity" => BlendMode::Luminosity,
        _ => return None,
    })
}

fn stops(v: Option<&Value>) -> Vec<(f32, tiny_skia::Color)> {
    let mut out: Vec<(f32, tiny_skia::Color)> = v
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|s| Some((s.get(0)?.as_f64()? as f32, parse_color(s.get(1)?.as_str()?)?))).collect())
        .unwrap_or_default();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

pub(crate) fn image_ref(v: &Value) -> Option<ImageRef> {
    if let Some(u) = v.get("u").and_then(Value::as_str) {
        return Some(ImageRef::Url(u.to_string()));
    }
    let id = |key: &str| v.get(key).and_then(Value::as_u64).map(|n| n as u32);
    id("c").map(ImageRef::Canvas).or_else(|| id("k").map(ImageRef::Kept))
}

/// A style value: a colour string, or a gradient or pattern object a script made.
fn source(v: &Value, env: &mut dyn Env) -> Option<Source> {
    if let Some(s) = v.as_str() {
        return parse_color(s).map(Source::Color);
    }
    let c: Vec<f32> = v.get("c").and_then(Value::as_array).map(|a| a.iter().map(|x| n(x) as f32).collect()).unwrap_or_default();
    let st = stops(v.get("s"));
    match v.get("t")?.as_str()? {
        "lin" if c.len() == 4 => Some(Source::Linear { line: [c[0], c[1], c[2], c[3]], stops: st }),
        "rad" if c.len() == 6 => Some(Source::Radial { circles: [c[0], c[1], c[2], c[3], c[4], c[5]], stops: st }),
        "con" if c.len() == 3 => Some(Source::Conic { angle: c[0], center: [c[1], c[2]], stops: st }),
        "pat" => {
            let image = env.image(&image_ref(v.get("i")?)?)?;
            let rep = v.get("r").and_then(Value::as_str).unwrap_or("repeat");
            Some(Source::Pattern { image, repeat_x: matches!(rep, "repeat" | "repeat-x"), repeat_y: matches!(rep, "repeat" | "repeat-y") })
        }
        _ => None,
    }
}

/// Builds a path from recorded path commands (the `Path2D` of a script) in user space.
pub fn path_from(cmds: &Value) -> BezPath {
    let mut path = BezPath::new();
    let mut pen = Pen { path: &mut path, ctm: Affine::IDENTITY };
    for c in cmds.as_array().into_iter().flatten() {
        if let Some(a) = c.as_array() {
            apply_path(&mut pen, a);
        }
    }
    path
}

fn apply_path(pen: &mut Pen, a: &[Value]) -> bool {
    let name = a.first().and_then(Value::as_str).unwrap_or("");
    let args = &a[1.min(a.len())..];
    match name {
        "moveTo" => {
            if let Some([x, y]) = nums(args) {
                pen.move_to(x, y)
            }
        }
        "lineTo" => {
            if let Some([x, y]) = nums(args) {
                pen.line_to(x, y)
            }
        }
        "closePath" => pen.close(),
        "quadraticCurveTo" => {
            if let Some([a, b, c, d]) = nums(args) {
                pen.quad_to(a, b, c, d)
            }
        }
        "bezierCurveTo" => {
            if let Some([a, b, c, d, e, f]) = nums(args) {
                pen.bezier_to(a, b, c, d, e, f)
            }
        }
        "arc" => {
            if let Some([x, y, r, a0, a1]) = nums(args) {
                pen.arc(x, y, r, a0, a1, args.get(5).and_then(Value::as_bool).unwrap_or(false))
            }
        }
        "ellipse" => {
            if let Some([x, y, rx, ry, rot, a0, a1]) = nums(args) {
                pen.ellipse(x, y, rx, ry, rot, a0, a1, args.get(7).and_then(Value::as_bool).unwrap_or(false))
            }
        }
        "arcTo" => {
            if let Some([a, b, c, d, r]) = nums(args) {
                pen.arc_to(a, b, c, d, r)
            }
        }
        "rect" => {
            if let Some([x, y, w, h]) = nums(args) {
                pen.rect(x, y, w, h)
            }
        }
        "roundRect" => {
            if let Some([x, y, w, h]) = nums(args) {
                let radii: Vec<f64> = match args.get(4) {
                    Some(Value::Array(r)) => r.iter().map(n).collect(),
                    Some(v) => vec![n(v)],
                    None => vec![0.0],
                };
                pen.round_rect(x, y, w, h, &radii)
            }
        }
        _ => return false,
    }
    true
}

const DRAWS: [&str; 10] = ["fillRect", "strokeRect", "clearRect", "fill", "stroke", "fillPath", "strokePath", "fillText", "strokeText", "drawImage"];

impl Canvas {
    /// The command replaces every pixel of a canvas of `size`, and the state has no clip that a later `restore` could bring back.
    pub(crate) fn wiped_by(&self, cmd: &Value, (w, h): (u32, u32)) -> bool {
        let name = cmd.get(0).and_then(Value::as_str);
        if !(name == Some("clearRect") || name == Some("fillRect") && self.state.fills_opaque()) {
            return false;
        }
        if self.state.clip.is_some() || self.stack.iter().any(|s| s.clip.is_some()) {
            return false;
        }
        let Some([x, y, rw, rh]) = cmd.as_array().and_then(|a| nums(&a[1..])) else { return false };
        let [a, b, c, d, ..] = self.state.ctm.as_coeffs();
        if !(b == 0.0 && c == 0.0 || a == 0.0 && d == 0.0) {
            return false;
        }
        let r = self.state.ctm.transform_rect_bbox(kurbo::Rect::new(x, y, x + rw, y + rh));
        r.x0 <= 0.0 && r.y0 <= 0.0 && r.x1 >= w as f64 && r.y1 >= h as f64
    }

    /// Runs one command. Queries (`measureText`, `getTransform`, `isPointInPath`) return their answer, the rest `null`.
    pub fn exec(&mut self, cmd: &Value, env: &mut dyn Env) -> Value {
        let Some(a) = cmd.as_array() else { return Value::Null };
        let name = a.first().and_then(Value::as_str).unwrap_or("");
        let args = &a[1.min(a.len())..];
        let ctm = self.state.ctm;
        if !matches!(name, "fillRect" | "strokeRect" | "clearRect") {
            let mut path = std::mem::take(&mut self.path);
            let handled = apply_path(&mut Pen { path: &mut path, ctm }, a);
            self.path = path;
            if handled {
                return Value::Null;
            }
        }
        if self.state_only {
            if DRAWS.contains(&name) {
                self.touch();
                return Value::Null;
            }
            if matches!(name, "clip" | "clipPath") {
                self.state.clip = tiny_skia::Mask::new(1, 1).map(Arc::new);
                return Value::Null;
            }
        }
        let f = |i: usize| args.get(i).map(n).unwrap_or(f64::NAN);
        match name {
            "save" => self.save(),
            "restore" => self.restore(),
            "beginPath" => self.path = BezPath::new(),
            "fillRect" => {
                if let Some([x, y, w, h]) = nums(args) {
                    self.fill_rect(x as f32, y as f32, w as f32, h as f32)
                }
            }
            "strokeRect" => {
                if let Some([x, y, w, h]) = nums(args) {
                    self.stroke_rect(x as f32, y as f32, w as f32, h as f32)
                }
            }
            "clearRect" => {
                if let Some([x, y, w, h]) = nums(args) {
                    self.clear_rect(x as f32, y as f32, w as f32, h as f32)
                }
            }
            "fill" => self.fill(rule(args.first()), None),
            "stroke" => self.stroke(None),
            "clip" => self.clip(rule(args.first()), None),
            "fillPath" => self.fill(rule(args.get(1)), Some(&path_from(&args[0]))),
            "strokePath" => self.stroke(Some(&path_from(&args[0]))),
            "clipPath" => self.clip(rule(args.get(1)), Some(&path_from(&args[0]))),
            "translate" | "scale" | "rotate" | "transform" | "setTransform" | "resetTransform" => self.transform_cmd(name, args),
            "fillStyle" | "strokeStyle" => {
                if let Some(s) = args.first().and_then(|v| source(v, env)) {
                    if name == "fillStyle" { self.state.fill = s } else { self.state.stroke = s }
                }
            }
            "lineWidth" => {
                if f(0).is_finite() && f(0) > 0.0 {
                    self.state.line_width = f(0) as f32
                }
            }
            "lineCap" => {
                self.state.cap = match args.first().and_then(Value::as_str) {
                    Some("round") => LineCap::Round,
                    Some("square") => LineCap::Square,
                    Some("butt") => LineCap::Butt,
                    _ => self.state.cap,
                }
            }
            "lineJoin" => {
                self.state.join = match args.first().and_then(Value::as_str) {
                    Some("round") => LineJoin::Round,
                    Some("bevel") => LineJoin::Bevel,
                    Some("miter") => LineJoin::Miter,
                    _ => self.state.join,
                }
            }
            "miterLimit" => {
                if f(0).is_finite() && f(0) > 0.0 {
                    self.state.miter = f(0) as f32
                }
            }
            "lineDashOffset" => {
                if f(0).is_finite() {
                    self.state.dash_offset = f(0) as f32
                }
            }
            "setLineDash" => {
                let d: Vec<f32> = args.first().and_then(Value::as_array).map(|a| a.iter().map(|v| n(v) as f32).collect()).unwrap_or_default();
                if d.iter().all(|v| v.is_finite() && *v >= 0.0) {
                    self.state.dash = if d.iter().sum::<f32>() > 0.0 { d } else { Vec::new() };
                }
            }
            "globalAlpha" => {
                if (0.0..=1.0).contains(&f(0)) {
                    self.state.alpha = f(0) as f32
                }
            }
            "globalCompositeOperation" => {
                if let Some(b) = args.first().and_then(Value::as_str).and_then(blend) {
                    self.state.blend = b
                }
            }
            "shadowColor" => {
                if let Some(c) = args.first().and_then(Value::as_str).and_then(parse_color) {
                    self.state.shadow_color = c
                }
            }
            "shadowBlur" => {
                if f(0).is_finite() && f(0) >= 0.0 {
                    self.state.shadow_blur = f(0) as f32
                }
            }
            "shadowOffsetX" => {
                if f(0).is_finite() {
                    self.state.shadow_dx = f(0) as f32
                }
            }
            "shadowOffsetY" => {
                if f(0).is_finite() {
                    self.state.shadow_dy = f(0) as f32
                }
            }
            "font" => {
                if let Some(font) = args.first().and_then(Value::as_str).and_then(|s| parse_font(s, &self.state.font)) {
                    self.state.font = font
                }
            }
            "letterSpacing" => {
                if let Some(px) = args.first().and_then(Value::as_str).and_then(|s| s.trim().strip_suffix("px")).and_then(|s| s.trim().parse::<f32>().ok()) {
                    self.state.font.letter_spacing = px
                }
            }
            "textAlign" => {
                self.state.align = match args.first().and_then(Value::as_str) {
                    Some("left") => Align::Left,
                    Some("right") => Align::Right,
                    Some("center") => Align::Center,
                    Some("end") => Align::End,
                    Some("start") => Align::Start,
                    _ => self.state.align,
                }
            }
            "textBaseline" => {
                self.state.baseline = match args.first().and_then(Value::as_str) {
                    Some("top") => Baseline::Top,
                    Some("hanging") => Baseline::Hanging,
                    Some("middle") => Baseline::Middle,
                    Some("alphabetic") => Baseline::Alphabetic,
                    Some("ideographic") => Baseline::Ideographic,
                    Some("bottom") => Baseline::Bottom,
                    _ => self.state.baseline,
                }
            }
            "imageSmoothingEnabled" => self.state.smoothing = args.first().and_then(Value::as_bool).unwrap_or(true),
            "imageSmoothingQuality" => {
                let q = args.first().and_then(Value::as_str);
                self.state.quality = if q == Some("high") { FilterQuality::Bicubic } else { FilterQuality::Bilinear };
                self.state.mipmaps = matches!(q, Some("medium" | "high"));
            }
            "filter" => {
                if let Some(s) = args.first().and_then(Value::as_str) {
                    self.state.filter = filter::parse(s)
                }
            }
            "fillText" | "strokeText" => {
                if let Some(t) = args.first().and_then(Value::as_str) {
                    self.draw_text(env, t, f(1), f(2), args.get(3).map(n), name == "strokeText");
                }
            }
            "drawImage" => self.draw_image_cmd(env, args),
            "putImageData" => {}
            "measureText" => return args.first().and_then(Value::as_str).map(|t| self.measure(env, t)).unwrap_or(Value::Null),
            "getTransform" => {
                let c = self.state.ctm.as_coeffs();
                return json!([c[0], c[1], c[2], c[3], c[4], c[5]]);
            }
            "isPointInPath" => return json!(self.point_in_path(f(0), f(1), rule(args.get(2)), args.get(3))),
            _ => {}
        }
        Value::Null
    }

    fn transform_cmd(&mut self, name: &str, a: &[Value]) {
        let m = match name {
            "translate" => nums::<2>(a).map(|[x, y]| Affine::translate((x, y))),
            "scale" => nums::<2>(a).map(|[x, y]| Affine::scale_non_uniform(x, y)),
            "rotate" => nums::<1>(a).map(|[r]| Affine::rotate(r)),
            "transform" | "setTransform" => nums::<6>(a).map(Affine::new),
            _ => Some(Affine::IDENTITY),
        };
        let Some(m) = m else { return };
        self.state.ctm = match name {
            "setTransform" | "resetTransform" => m,
            _ => self.state.ctm * m,
        };
    }

    fn point_in_path(&self, x: f64, y: f64, rule: FillRule, path: Option<&Value>) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        let p = match path {
            Some(v) if !v.is_null() => self.state.ctm * path_from(v),
            _ => self.path.clone(),
        };
        let w = p.winding(kurbo::Point::new(x, y));
        if rule == FillRule::EvenOdd { w % 2 != 0 } else { w != 0 }
    }

    fn draw_image_cmd(&mut self, env: &mut dyn Env, a: &[Value]) {
        let Some(r) = a.first().and_then(image_ref) else { return };
        let img: Option<Arc<Pixmap>> = match r {
            ImageRef::Canvas(id) if id == self.id => Some(Arc::new(self.pixmap.clone())),
            other => env.image(&other),
        };
        let Some(img) = img else { return };
        let v: Vec<f32> = a[1..].iter().map(|x| n(x) as f32).collect();
        if v.iter().any(|x| !x.is_finite()) {
            return;
        }
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        match v.len() {
            2 => self.draw_image(&img, [0.0, 0.0, iw, ih], [v[0], v[1], iw, ih]),
            4 => self.draw_image(&img, [0.0, 0.0, iw, ih], [v[0], v[1], v[2], v[3]]),
            8 => self.draw_image(&img, [v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]]),
            _ => {}
        }
    }

    fn shaped(&self, env: &mut dyn Env, text: &str) -> Option<crate::ShapedText> {
        let t: String = text.chars().map(|c| if matches!(c, '\t' | '\n' | '\r' | '\u{c}' | '\u{b}') { ' ' } else { c }).collect();
        env.shape(&t, &self.state.font)
    }

    fn text_origin(&self, s: &crate::ShapedText, x: f32, y: f32) -> (f32, f32) {
        let dx = match self.state.align {
            Align::Left | Align::Start => 0.0,
            Align::Right | Align::End => -s.width,
            Align::Center => -s.width / 2.0,
        };
        let dy = match self.state.baseline {
            Baseline::Alphabetic => 0.0,
            Baseline::Top => s.ascent,
            Baseline::Hanging => s.ascent * 0.8,
            Baseline::Middle => (s.ascent - s.descent) / 2.0,
            Baseline::Ideographic | Baseline::Bottom => -s.descent,
        };
        (x + dx, y + dy)
    }

    fn draw_text(&mut self, env: &mut dyn Env, text: &str, x: f64, y: f64, max: Option<f64>, stroke: bool) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let Some(s) = self.shaped(env, text) else { return };
        let (ox, oy) = self.text_origin(&s, x as f32, y as f32);
        let Some(path) = glyph_path(&s, ox, oy) else { return };
        let path = match max {
            Some(m) if m.is_finite() && m > 0.0 && (s.width as f64) > m => {
                let k = (m / s.width as f64) as f32;
                let t = tiny_skia::Transform::from_translate(ox, 0.0).pre_scale(k, 1.0).pre_translate(-ox, 0.0);
                match path.transform(t) {
                    Some(p) => p,
                    None => return,
                }
            }
            Some(m) if m.is_nan() || m <= 0.0 => return,
            _ => path,
        };
        let (src, kind) = if stroke { (self.state.stroke.clone(), Kind::Stroke) } else { (self.state.fill.clone(), Kind::Fill(FillRule::Winding)) };
        self.draw(&path, kind, &src);
    }

    fn measure(&self, env: &mut dyn Env, text: &str) -> Value {
        let Some(s) = self.shaped(env, text) else { return Value::Null };
        let (ox, oy) = self.text_origin(&s, 0.0, 0.0);
        let ink = glyph_path(&s, ox, oy).map(|p| p.bounds()).map(|b| (b.left(), b.top(), b.right(), b.bottom())).unwrap_or((ox, oy, ox, oy));
        let _ = to_skia;
        json!([s.width, -ink.0, ink.2, -ink.1, ink.3, s.ascent - oy, s.descent + oy, s.ascent, s.descent])
    }
}
