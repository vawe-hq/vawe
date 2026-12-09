//! Small CSS value parsers for the properties paint reads. Input is css text, so it works with `Value::Raw`
//! and with typed values rendered back to text by `value_text`.

use crate::{Affine, CornerRadii, GradientStop};
use ve_layout::Rect;
use ve_style::{Length, Rgba, Value};

pub fn value_text(v: &Value) -> String {
    match v {
        Value::Keyword(s) | Value::Raw(s) => s.clone(),
        Value::Number(n) => format!("{n}"),
        Value::Length(l) => length_text(*l),
        Value::Color(c) => format!("rgba({},{},{},{})", c.r, c.g, c.b, c.a as f32 / 255.0),
        Value::List(items) => {
            let nested = items.iter().any(|i| matches!(i, Value::List(_)));
            let parts: Vec<String> = items.iter().map(value_text).collect();
            parts.join(if nested { ", " } else { " " })
        }
    }
}

fn length_text(l: Length) -> String {
    match l {
        Length::Px(v) => format!("{v}px"),
        Length::Percent(v) => format!("{v}%"),
        Length::Em(v) => format!("{v}em"),
        Length::Rem(v) => format!("{v}rem"),
        Length::Vw(v) => format!("{v}vw"),
        Length::Vh(v) => format!("{v}vh"),
        Length::Auto => "auto".into(),
        Length::Calc { px, pct } => format!("calc({px}px + {pct}%)"),
    }
}

/// What a length needs to resolve: the percentage base, the font size and the viewport.
#[derive(Clone, Copy, Debug)]
pub struct LenCtx {
    pub percent_base: f32,
    pub font_size: f32,
    pub vw: f32,
    pub vh: f32,
}

pub fn parse_len(s: &str, cx: &LenCtx) -> Option<f32> {
    let s = s.trim();
    if let Some(inner) = s.strip_prefix("calc(").and_then(|r| r.strip_suffix(')')) {
        let (a, b) = inner.split_once(" + ")?;
        return Some(parse_len(a, cx)? + parse_len(b, cx)?);
    }
    if s == "0" {
        return Some(0.0);
    }
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))?;
    let (num, unit) = s.split_at(split);
    let n: f32 = num.parse().ok()?;
    Some(match unit.to_ascii_lowercase().as_str() {
        "px" => n,
        "%" => n / 100.0 * cx.percent_base,
        "em" => n * cx.font_size,
        "rem" => n * 16.0,
        "vw" => n / 100.0 * cx.vw,
        "vh" => n / 100.0 * cx.vh,
        "vmin" => n / 100.0 * cx.vw.min(cx.vh),
        "vmax" => n / 100.0 * cx.vw.max(cx.vh),
        "pt" => n * 96.0 / 72.0,
        _ => return None,
    })
}

pub fn parse_angle(s: &str) -> Option<f32> {
    let s = s.trim().to_ascii_lowercase();
    if s == "0" {
        return Some(0.0);
    }
    let split = s.find(|c: char| c.is_ascii_alphabetic())?;
    let n: f32 = s[..split].parse().ok()?;
    match &s[split..] {
        "deg" => Some(n.to_radians()),
        "rad" => Some(n),
        "turn" => Some(n * std::f32::consts::TAU),
        "grad" => Some(n * std::f32::consts::PI / 200.0),
        _ => None,
    }
}

/// Splits at top-level `sep` (outside parentheses), trimming each part. Empty input gives no parts.
pub fn split_top(s: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            c if c == sep && depth == 0 => {
                out.push(s[start..i].trim());
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    let last = s[start..].trim();
    if !last.is_empty() || !out.is_empty() {
        out.push(last);
    }
    out
}

/// Splits at top-level whitespace.
pub fn split_ws(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start: Option<usize> = None;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if c.is_whitespace() && depth == 0 {
            if let Some(st) = start.take() {
                out.push(&s[st..i]);
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(st) = start {
        out.push(&s[st..]);
    }
    out
}

/// Splits `name(args)` into `("name", "args")`.
pub fn func(s: &str) -> Option<(&str, &str)> {
    let s = s.trim();
    let open = s.find('(')?;
    if !s.ends_with(')') {
        return None;
    }
    Some((s[..open].trim(), &s[open + 1..s.len() - 1]))
}

fn hex_digit(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

fn channel(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(p) = s.strip_suffix('%') {
        return Some(p.parse::<f32>().ok()? / 100.0 * 255.0);
    }
    s.parse().ok()
}

fn alpha(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(p) = s.strip_suffix('%') {
        return Some(p.parse::<f32>().ok()? / 100.0);
    }
    s.parse().ok()
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h6 = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h6 % 2.0 - 1.0).abs());
    let (r, g, b) = match h6 as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    (r + m, g + m, b + m)
}

fn q(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Parses a css colour. `currentcolor` returns `None`; the caller substitutes the text colour.
pub fn parse_color(s: &str) -> Option<Rgba> {
    let s = s.trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        let b = h.as_bytes();
        let d: Option<Vec<u8>> = b.iter().map(|c| hex_digit(*c)).collect();
        let d = d?;
        return match d.len() {
            3 => Some(Rgba::new(d[0] * 17, d[1] * 17, d[2] * 17, 255)),
            4 => Some(Rgba::new(d[0] * 17, d[1] * 17, d[2] * 17, d[3] * 17)),
            6 => Some(Rgba::new(d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], 255)),
            8 => Some(Rgba::new(d[0] * 16 + d[1], d[2] * 16 + d[3], d[4] * 16 + d[5], d[6] * 16 + d[7])),
            _ => None,
        };
    }
    if let Some((name, args)) = func(&s) {
        let norm = args.replace(['/', ','], " ");
        let p: Vec<&str> = norm.split_whitespace().collect();
        if p.len() < 3 {
            return None;
        }
        let a = if p.len() > 3 { alpha(p[3])? } else { 1.0 };
        let a = q(a * 255.0);
        return match name {
            "rgb" | "rgba" => Some(Rgba::new(q(channel(p[0])?), q(channel(p[1])?), q(channel(p[2])?), a)),
            "hsl" | "hsla" => {
                let h = p[0].trim_end_matches("deg").parse::<f32>().ok()?;
                let sat = p[1].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
                let l = p[2].trim_end_matches('%').parse::<f32>().ok()? / 100.0;
                let (r, g, b) = hsl_to_rgb(h, sat, l);
                Some(Rgba::new(q(r * 255.0), q(g * 255.0), q(b * 255.0), a))
            }
            _ => None,
        };
    }
    let rgb = |r, g, b| Some(Rgba::new(r, g, b, 255));
    match s.as_str() {
        "transparent" => Some(Rgba::TRANSPARENT),
        "black" => rgb(0, 0, 0),
        "white" => rgb(255, 255, 255),
        "red" => rgb(255, 0, 0),
        "green" => rgb(0, 128, 0),
        "lime" => rgb(0, 255, 0),
        "blue" => rgb(0, 0, 255),
        "yellow" => rgb(255, 255, 0),
        "cyan" | "aqua" => rgb(0, 255, 255),
        "magenta" | "fuchsia" => rgb(255, 0, 255),
        "gray" | "grey" => rgb(128, 128, 128),
        "silver" => rgb(192, 192, 192),
        "orange" => rgb(255, 165, 0),
        "purple" => rgb(128, 0, 128),
        "pink" => rgb(255, 192, 203),
        "navy" => rgb(0, 0, 128),
        "teal" => rgb(0, 128, 128),
        "maroon" => rgb(128, 0, 0),
        "olive" => rgb(128, 128, 0),
        "gold" => rgb(255, 215, 0),
        "coral" => rgb(255, 127, 80),
        "tomato" => rgb(255, 99, 71),
        "crimson" => rgb(220, 20, 60),
        "indigo" => rgb(75, 0, 130),
        "violet" => rgb(238, 130, 238),
        "brown" => rgb(165, 42, 42),
        "whitesmoke" => rgb(245, 245, 245),
        "lightgray" | "lightgrey" => rgb(211, 211, 211),
        "darkgray" | "darkgrey" => rgb(169, 169, 169),
        _ => None,
    }
}

impl Affine {
    /// `self` applied after `rhs` (matrix product `self * rhs`).
    pub fn then_after(self, rhs: Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = rhs.0;
        Affine([
            a * a2 + c * b2,
            b * a2 + d * b2,
            a * c2 + c * d2,
            b * c2 + d * d2,
            a * e2 + c * f2 + e,
            b * e2 + d * f2 + f,
        ])
    }

    pub fn translate(x: f64, y: f64) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn is_identity(&self) -> bool {
        self.0 == Affine::IDENTITY.0
    }
}

/// `transform` value to a matrix about the box origin (before `transform-origin` is applied).
pub fn parse_transform(s: &str, w: f32, h: f32, cx: &LenCtx) -> Affine {
    let mut m = Affine::IDENTITY;
    let s = s.trim();
    if s.is_empty() || s == "none" {
        return m;
    }
    let cx_w = LenCtx { percent_base: w, ..*cx };
    let cx_h = LenCtx { percent_base: h, ..*cx };
    let mut rest = s;
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().to_ascii_lowercase();
        let Some(close) = rest.find(')') else { break };
        let args: Vec<&str> = rest[open + 1..close].split(',').map(str::trim).collect();
        rest = &rest[close + 1..];
        let num = |i: usize, d: f32| args.get(i).and_then(|a| a.parse::<f32>().ok()).unwrap_or(d) as f64;
        let ang = |i: usize| args.get(i).and_then(|a| parse_angle(a)).unwrap_or(0.0) as f64;
        let lx = |i: usize| args.get(i).and_then(|a| parse_len(a, &cx_w)).unwrap_or(0.0) as f64;
        let ly = |i: usize| args.get(i).and_then(|a| parse_len(a, &cx_h)).unwrap_or(0.0) as f64;
        let t = match name.as_str() {
            "translate" | "translate3d" => Affine::translate(lx(0), ly(1)),
            "translatex" => Affine::translate(lx(0), 0.0),
            "translatey" => Affine::translate(0.0, ly(0)),
            "scale" | "scale3d" => {
                let sx = num(0, 1.0);
                Affine([sx, 0.0, 0.0, num(1, sx as f32), 0.0, 0.0])
            }
            "scalex" => Affine([num(0, 1.0), 0.0, 0.0, 1.0, 0.0, 0.0]),
            "scaley" => Affine([1.0, 0.0, 0.0, num(0, 1.0), 0.0, 0.0]),
            "rotate" | "rotatez" => {
                let (sn, cs) = ang(0).sin_cos();
                Affine([cs, sn, -sn, cs, 0.0, 0.0])
            }
            "skew" => Affine([1.0, ang(1).tan(), ang(0).tan(), 1.0, 0.0, 0.0]),
            "skewx" => Affine([1.0, 0.0, ang(0).tan(), 1.0, 0.0, 0.0]),
            "skewy" => Affine([1.0, ang(0).tan(), 0.0, 1.0, 0.0, 0.0]),
            "matrix" => Affine([num(0, 1.0), num(1, 0.0), num(2, 0.0), num(3, 1.0), num(4, 0.0), num(5, 0.0)]),
            _ => Affine::IDENTITY,
        };
        m = m.then_after(t);
    }
    m
}

/// `transform-origin` in px relative to the box top left.
pub fn parse_origin(s: &str, w: f32, h: f32, cx: &LenCtx) -> (f32, f32) {
    let toks = split_ws(s);
    let one = |t: &str, base: f32, horiz: bool| -> Option<f32> {
        match t {
            "left" if horiz => Some(0.0),
            "right" if horiz => Some(base),
            "top" if !horiz => Some(0.0),
            "bottom" if !horiz => Some(base),
            "center" => Some(base / 2.0),
            _ => parse_len(t, &LenCtx { percent_base: base, ..*cx }),
        }
    };
    let (mut x, mut y) = (w / 2.0, h / 2.0);
    match toks.as_slice() {
        [a] => {
            if matches!(*a, "top" | "bottom") {
                y = one(a, h, false).unwrap_or(y);
            } else {
                x = one(a, w, true).unwrap_or(x);
            }
        }
        [a, b, ..] => {
            let swap = matches!(*a, "top" | "bottom") || matches!(*b, "left" | "right");
            let (ax, by) = if swap { (b, a) } else { (a, b) };
            x = one(ax, w, true).unwrap_or(x);
            y = one(by, h, false).unwrap_or(y);
        }
        [] => {}
    }
    (x, y)
}

pub fn parse_radii(s: &str, w: f32, h: f32, cx: &LenCtx) -> CornerRadii {
    let first = s.split('/').next().unwrap_or("");
    let base = w.min(h);
    let c = LenCtx { percent_base: base, ..*cx };
    let v: Vec<f32> = split_ws(first).iter().filter_map(|t| parse_len(t, &c)).map(|r| r.max(0.0)).collect();
    let (tl, tr, br, bl) = match v.as_slice() {
        [] => (0.0, 0.0, 0.0, 0.0),
        [a] => (*a, *a, *a, *a),
        [a, b] => (*a, *b, *a, *b),
        [a, b, c] => (*a, *b, *c, *b),
        [a, b, c, d, ..] => (*a, *b, *c, *d),
    };
    clamp_radii(CornerRadii { top_left: tl, top_right: tr, bottom_right: br, bottom_left: bl }, w, h)
}

pub fn clamp_radii(r: CornerRadii, w: f32, h: f32) -> CornerRadii {
    let ratio = |side: f32, a: f32, b: f32| if a + b > side && a + b > 0.0 { side / (a + b) } else { 1.0 };
    let f = ratio(w, r.top_left, r.top_right)
        .min(ratio(w, r.bottom_left, r.bottom_right))
        .min(ratio(h, r.top_left, r.bottom_left))
        .min(ratio(h, r.top_right, r.bottom_right));
    CornerRadii {
        top_left: r.top_left * f,
        top_right: r.top_right * f,
        bottom_right: r.bottom_right * f,
        bottom_left: r.bottom_left * f,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShadowSpec {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
    pub inset: bool,
}

pub fn parse_shadows(s: &str, current: Rgba, cx: &LenCtx) -> Vec<ShadowSpec> {
    if s.trim() == "none" {
        return vec![];
    }
    let mut out = Vec::new();
    for part in split_top(s, ',') {
        let mut nums = Vec::new();
        let mut color = current;
        let mut inset = false;
        for t in split_ws(part) {
            if t == "inset" {
                inset = true;
            } else if let Some(c) = parse_color(t) {
                color = c;
            } else if let Some(v) = parse_len(t, cx) {
                nums.push(v);
            }
        }
        if nums.len() >= 2 {
            out.push(ShadowSpec {
                dx: nums[0],
                dy: nums[1],
                blur: nums.get(2).copied().unwrap_or(0.0).max(0.0),
                spread: nums.get(3).copied().unwrap_or(0.0),
                color,
                inset,
            });
        }
    }
    out
}

pub fn parse_filters(s: &str, current: Rgba, cx: &LenCtx) -> Vec<crate::Filter> {
    let mut out = Vec::new();
    let mut rest = s.trim();
    while let Some(open) = rest.find('(') {
        let name = rest[..open].trim().to_ascii_lowercase();
        let mut depth = 0;
        let mut end = None;
        for (i, c) in rest.char_indices().skip(open) {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let args = &rest[open + 1..end];
        rest = &rest[end + 1..];
        match name.as_str() {
            "blur" => {
                if let Some(r) = parse_len(args, cx) {
                    out.push(crate::Filter::Blur(r.max(0.0)));
                }
            }
            "drop-shadow" => {
                let sh = parse_shadows(args, current, cx);
                if let Some(sh) = sh.first() {
                    out.push(crate::Filter::DropShadow { dx: sh.dx, dy: sh.dy, blur: sh.blur, color: sh.color });
                }
            }
            _ => {}
        }
    }
    out
}

fn pos_stop(tok: &str, line_len: f32, cx: &LenCtx) -> Option<f32> {
    if let Some(p) = tok.strip_suffix('%') {
        return Some(p.parse::<f32>().ok()? / 100.0);
    }
    let l = parse_len(tok, &LenCtx { percent_base: line_len, ..*cx })?;
    Some(if line_len > 0.0 { l / line_len } else { 0.0 })
}

/// Parses colour stops (`red`, `#fff 20%`, `blue 10px 30%`). `line_len` converts px positions to fractions.
pub fn parse_stops(parts: &[&str], line_len: f32, current: Rgba, cx: &LenCtx) -> Vec<GradientStop> {
    let mut raw: Vec<(Rgba, Option<f32>)> = Vec::new();
    for part in parts {
        let toks = split_ws(part);
        let Some(first) = toks.first() else { continue };
        let color = if first.eq_ignore_ascii_case("currentcolor") { Some(current) } else { parse_color(first) };
        let Some(color) = color else { continue };
        let positions: Vec<f32> = toks[1..].iter().filter_map(|t| pos_stop(t, line_len, cx)).collect();
        if positions.is_empty() {
            raw.push((color, None));
        } else {
            for p in positions.iter().take(2) {
                raw.push((color, Some(*p)));
            }
        }
    }
    if raw.is_empty() {
        return vec![];
    }
    let last = raw.len() - 1;
    if raw[0].1.is_none() {
        raw[0].1 = Some(0.0);
    }
    if raw[last].1.is_none() {
        raw[last].1 = Some(1.0);
    }
    let mut prev = 0usize;
    let mut i = 1;
    while i <= last {
        if raw[i].1.is_some() {
            let (a, b) = (raw[prev].1.unwrap(), raw[i].1.unwrap());
            for (k, stop) in raw.iter_mut().enumerate().take(i).skip(prev + 1) {
                stop.1 = Some(a + (b - a) * (k - prev) as f32 / (i - prev) as f32);
            }
            prev = i;
        }
        i += 1;
    }
    let mut max = 0.0f32;
    raw.into_iter()
        .map(|(color, p)| {
            max = max.max(p.unwrap_or(0.0));
            GradientStop { offset: max, color }
        })
        .collect()
}

/// Splits a `background`-like value into its top-level layers, keeping gradient functions whole.
pub fn gradient_layers(s: &str) -> Vec<&str> {
    split_top(s, ',')
}

#[allow(dead_code)]
pub fn rect_corners(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x + r.w, r.y + r.h), (r.x, r.y + r.h)]
}

fn pt(x: f32, y: f32) -> (f32, f32) {
    (x, y)
}

/// Resolves a gradient function (`linear-gradient(...)`, `radial-gradient(...)`) for a box in page pixels.
pub fn parse_gradient(s: &str, rect: Rect, current: Rgba, cx: &LenCtx) -> Option<crate::Brush> {
    let (name, args) = func(s)?;
    let name = name.to_ascii_lowercase();
    let parts = split_top(args, ',');
    let (w, h) = (rect.w, rect.h);
    let (ccx, ccy) = (rect.x + w / 2.0, rect.y + h / 2.0);
    match name.as_str() {
        "linear-gradient" => {
            let first = parts.first()?.to_ascii_lowercase();
            let mut rest = &parts[..];
            let mut dir = (0.0f32, 1.0f32);
            if let Some(corner) = first.strip_prefix("to ") {
                let c: Vec<&str> = corner.split_whitespace().collect();
                let has = |k: &str| c.contains(&k);
                let (dx, dy) = match (has("left"), has("right"), has("top"), has("bottom")) {
                    (false, false, true, false) => (0.0, -1.0),
                    (false, false, false, true) => (0.0, 1.0),
                    (true, false, false, false) => (-1.0, 0.0),
                    (false, true, false, false) => (1.0, 0.0),
                    (false, true, true, false) => (h, -w),
                    (false, true, false, true) => (h, w),
                    (true, false, false, true) => (-h, w),
                    (true, false, true, false) => (-h, -w),
                    _ => (0.0, 1.0),
                };
                let n = (dx * dx + dy * dy).sqrt().max(1e-6);
                dir = (dx / n, dy / n);
                rest = &parts[1..];
            } else if let Some(a) = parse_angle(&first) {
                dir = (a.sin(), -a.cos());
                rest = &parts[1..];
            }
            let len = (w * dir.0).abs() + (h * dir.1).abs();
            let stops = parse_stops(rest, len, current, cx);
            if stops.len() < 2 && stops.is_empty() {
                return None;
            }
            let start = pt(ccx - dir.0 * len / 2.0, ccy - dir.1 * len / 2.0);
            let end = pt(ccx + dir.0 * len / 2.0, ccy + dir.1 * len / 2.0);
            Some(crate::Brush::Linear { start, end, stops })
        }
        "radial-gradient" => {
            let first = parts.first()?.to_ascii_lowercase();
            let has_prelude = parse_color(&first).is_none() && !first.starts_with("currentcolor") && split_ws(&first).first().is_some_and(|t| parse_color(t).is_none());
            let (shape_txt, at_txt) = if has_prelude {
                match first.split_once(" at ") {
                    Some((a, b)) => (a.to_string(), Some(b.to_string())),
                    None => match first.strip_prefix("at ") {
                        Some(b) => (String::new(), Some(b.to_string())),
                        None => (first.clone(), None),
                    },
                }
            } else {
                (String::new(), None)
            };
            let (ox, oy) = at_txt.map(|a| parse_origin(&a, w, h, cx)).unwrap_or((w / 2.0, h / 2.0));
            let (px, py) = (rect.x + ox, rect.y + oy);
            let toks = split_ws(&shape_txt);
            let circle = toks.contains(&"circle");
            let lens: Vec<f32> = toks.iter().enumerate().filter_map(|(i, t)| parse_len(t, &LenCtx { percent_base: if i == 0 { w } else { h }, ..*cx })).collect();
            let (dl, dr, dt, db) = (ox, w - ox, oy, h - oy);
            let (rx, ry) = if let Some(&a) = lens.first() {
                (a, lens.get(1).copied().unwrap_or(a))
            } else {
                let kw = toks.iter().find(|t| t.ends_with("-side") || t.ends_with("-corner")).copied().unwrap_or("farthest-corner");
                match (kw, circle) {
                    ("closest-side", false) => (dl.min(dr), dt.min(db)),
                    ("closest-side", true) => {
                        let r = dl.min(dr).min(dt).min(db);
                        (r, r)
                    }
                    ("farthest-side", false) => (dl.max(dr), dt.max(db)),
                    ("farthest-side", true) => {
                        let r = dl.max(dr).max(dt).max(db);
                        (r, r)
                    }
                    ("closest-corner", true) => {
                        let r = dl.min(dr).hypot(dt.min(db));
                        (r, r)
                    }
                    ("closest-corner", false) => (dl.min(dr) * 2f32.sqrt(), dt.min(db) * 2f32.sqrt()),
                    (_, true) => {
                        let r = dl.max(dr).hypot(dt.max(db));
                        (r, r)
                    }
                    _ => (dl.max(dr) * 2f32.sqrt(), dt.max(db) * 2f32.sqrt()),
                }
            };
            let rx = rx.max(0.01);
            let ry = ry.max(0.01);
            let stops = parse_stops(if has_prelude { &parts[1..] } else { &parts[..] }, rx, current, cx);
            if stops.is_empty() {
                return None;
            }
            Some(crate::Brush::Radial { center: (px, py), radius: rx, ratio: ry / rx, stops })
        }
        _ => None,
    }
}

/// `clip-path` basic shape to a clip in the element's local page coordinates.
pub fn parse_clip_path(s: &str, rect: Rect, cx: &LenCtx) -> Option<crate::Clip> {
    let (name, args) = func(s)?;
    let (w, h) = (rect.w, rect.h);
    let lw = LenCtx { percent_base: w, ..*cx };
    let lh = LenCtx { percent_base: h, ..*cx };
    let diag = LenCtx { percent_base: ((w * w + h * h) / 2.0).sqrt(), ..*cx };
    match name.to_ascii_lowercase().as_str() {
        "inset" => {
            let (edges, round) = match args.split_once(" round ") {
                Some((a, b)) => (a, Some(b)),
                None => (args, None),
            };
            let toks = split_ws(edges);
            let get = |i: usize, vertical: bool| -> f32 { toks.get(i).and_then(|t| parse_len(t, if vertical { &lh } else { &lw })).unwrap_or(0.0) };
            let (t, r, b, l) = match toks.len() {
                1 => (get(0, true), get(0, false), get(0, true), get(0, false)),
                2 => (get(0, true), get(1, false), get(0, true), get(1, false)),
                3 => (get(0, true), get(1, false), get(2, true), get(1, false)),
                _ => (get(0, true), get(1, false), get(2, true), get(3, false)),
            };
            let inner = Rect { x: rect.x + l, y: rect.y + t, w: (w - l - r).max(0.0), h: (h - t - b).max(0.0) };
            let radii = round.map(|r| parse_radii(r, inner.w, inner.h, cx)).unwrap_or_default();
            Some(crate::Clip::Rect { rect: inner, radii })
        }
        "circle" | "ellipse" => {
            let circle = name.eq_ignore_ascii_case("circle");
            let (shape, at) = match args.split_once(" at ") {
                Some((a, b)) => (a.trim(), Some(b)),
                None => (args.trim(), None),
            };
            let (ox, oy) = at.map(|a| parse_origin(a, w, h, cx)).unwrap_or((w / 2.0, h / 2.0));
            let (cxp, cyp) = (rect.x + ox, rect.y + oy);
            let toks = split_ws(shape);
            let side = |k: &str, horiz: bool| -> f32 {
                let (a, b) = if horiz { (ox, w - ox) } else { (oy, h - oy) };
                if k == "closest-side" { a.min(b) } else { a.max(b) }
            };
            let (rx, ry) = if circle {
                let r = match toks.first() {
                    Some(&k @ ("closest-side" | "farthest-side")) => {
                        if k == "closest-side" { ox.min(w - ox).min(oy).min(h - oy) } else { ox.max(w - ox).max(oy).max(h - oy) }
                    }
                    Some(t) => parse_len(t, &diag).unwrap_or(0.0),
                    None => ox.min(w - ox).min(oy).min(h - oy),
                };
                (r, r)
            } else {
                let rr = |i: usize, horiz: bool| match toks.get(i) {
                    Some(&k @ ("closest-side" | "farthest-side")) => side(k, horiz),
                    Some(t) => parse_len(t, if horiz { &lw } else { &lh }).unwrap_or(0.0),
                    None => side("closest-side", horiz),
                };
                (rr(0, true), rr(1, false))
            };
            let d = format!(
                "M {} {} A {rx} {ry} 0 1 0 {} {} A {rx} {ry} 0 1 0 {} {} Z",
                cxp - rx,
                cyp,
                cxp + rx,
                cyp,
                cxp - rx,
                cyp
            );
            Some(crate::Clip::Path(d))
        }
        "polygon" => {
            let mut pts = split_top(args, ',');
            if pts.first().is_some_and(|p| *p == "evenodd" || *p == "nonzero") {
                pts.remove(0);
            }
            let mut d = String::new();
            for (i, p) in pts.iter().enumerate() {
                let t = split_ws(p);
                let x = t.first().and_then(|t| parse_len(t, &lw))?;
                let y = t.get(1).and_then(|t| parse_len(t, &lh))?;
                d.push_str(&format!("{} {} {} ", if i == 0 { "M" } else { "L" }, rect.x + x, rect.y + y));
            }
            d.push('Z');
            Some(crate::Clip::Path(d))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CX: LenCtx = LenCtx { percent_base: 100.0, font_size: 16.0, vw: 1920.0, vh: 1080.0 };

    #[test]
    fn colors() {
        assert_eq!(parse_color("#f00"), Some(Rgba::new(255, 0, 0, 255)));
        assert_eq!(parse_color("rgba(10, 20, 30, 0.5)"), Some(Rgba::new(10, 20, 30, 128)));
        assert_eq!(parse_color("rgb(10 20 30 / 50%)"), Some(Rgba::new(10, 20, 30, 128)));
        assert_eq!(parse_color("hsl(120, 100%, 50%)"), Some(Rgba::new(0, 255, 0, 255)));
        assert_eq!(parse_color("currentcolor"), None);
    }

    #[test]
    fn top_level_split_keeps_functions() {
        assert_eq!(split_top("rgba(1,2,3,1) 0%, red", ','), vec!["rgba(1,2,3,1) 0%", "red"]);
        assert_eq!(split_ws("1px solid rgba(1, 2, 3, 1)"), vec!["1px", "solid", "rgba(1, 2, 3, 1)"]);
    }

    #[test]
    fn transform_composes_left_to_right() {
        let m = parse_transform("translate(10px, 20px) scale(2)", 100.0, 100.0, &CX);
        assert_eq!(m.0, [2.0, 0.0, 0.0, 2.0, 10.0, 20.0]);
        let m = parse_transform("translate(50%, 0)", 200.0, 100.0, &CX);
        assert_eq!(m.0[4], 100.0);
    }

    #[test]
    fn origin_keywords() {
        assert_eq!(parse_origin("left top", 100.0, 50.0, &CX), (0.0, 0.0));
        assert_eq!(parse_origin("top left", 100.0, 50.0, &CX), (0.0, 0.0));
        assert_eq!(parse_origin("50% 100%", 100.0, 50.0, &CX), (50.0, 50.0));
    }

    #[test]
    fn radii_clamp_and_expand() {
        let r = parse_radii("10px 20px", 100.0, 100.0, &CX);
        assert_eq!((r.top_left, r.top_right, r.bottom_right, r.bottom_left), (10.0, 20.0, 10.0, 20.0));
        let r = parse_radii("100px", 100.0, 40.0, &CX);
        assert_eq!(r.top_left, 20.0);
    }

    #[test]
    fn stops_fill_missing_positions() {
        let s = parse_stops(&["red", "blue", "lime"], 100.0, Rgba::BLACK, &CX);
        assert_eq!(s.iter().map(|g| g.offset).collect::<Vec<_>>(), vec![0.0, 0.5, 1.0]);
    }

    #[test]
    fn shadows_and_filters() {
        let s = parse_shadows("0 10px 30px rgba(0,0,0,0.5), inset 0 0 4px 2px red", Rgba::BLACK, &CX);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].dy, s[0].blur), (10.0, 30.0));
        assert!(s[1].inset);
        assert_eq!(s[1].spread, 2.0);
        let f = parse_filters("blur(8px) drop-shadow(2px 3px 4px red)", Rgba::BLACK, &CX);
        assert_eq!(f.len(), 2);
    }
}
