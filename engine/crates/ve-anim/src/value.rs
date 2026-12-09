//! Typed animation values: parse a CSS value text for a property, interpolate two of them, print one back.
//! Anything the parser does not know becomes `Discrete`, which flips at 50%.

use std::fmt::Write as _;

pub fn fmt_num(n: f64) -> String {
    if !n.is_finite() {
        return "0".to_string();
    }
    let s = format!("{n:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".to_string() } else { s.to_string() }
}

/// A sum of dimensions, `calc(10% + 5px)`. A term with unit `""` is a plain number.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Calc {
    pub terms: Vec<(String, f64)>,
}

impl Calc {
    pub fn px(v: f64) -> Calc {
        Calc { terms: vec![("px".into(), v)] }
    }

    pub fn single(unit: &str, v: f64) -> Calc {
        Calc { terms: vec![(unit.into(), v)] }
    }

    pub fn zero() -> Calc {
        Calc::px(0.0)
    }

    fn norm(mut self) -> Calc {
        self.terms.sort_by(|a, b| unit_rank(&a.0).cmp(&unit_rank(&b.0)).then(a.0.cmp(&b.0)));
        let mut out: Vec<(String, f64)> = Vec::new();
        for (u, v) in self.terms {
            match out.last_mut() {
                Some(last) if last.0 == u => last.1 += v,
                _ => out.push((u, v)),
            }
        }
        if out.iter().any(|t| t.1 != 0.0) {
            out.retain(|t| t.1 != 0.0);
        }
        Calc { terms: out }
    }

    pub fn as_number(&self) -> Option<f64> {
        match self.terms.as_slice() {
            [(u, v)] if u.is_empty() => Some(*v),
            [] => Some(0.0),
            _ => None,
        }
    }

    pub fn as_px(&self) -> Option<f64> {
        match self.terms.as_slice() {
            [(u, v)] if u == "px" => Some(*v),
            _ => None,
        }
    }

    fn is_zero(&self) -> bool {
        self.terms.iter().all(|t| t.1 == 0.0)
    }

    pub fn lerp(&self, other: &Calc, t: f64) -> Calc {
        let mut terms = Vec::new();
        for (u, v) in &self.terms {
            terms.push((u.clone(), v * (1.0 - t)));
        }
        for (u, v) in &other.terms {
            terms.push((u.clone(), v * t));
        }
        Calc { terms }.norm()
    }

    pub fn css(&self) -> String {
        match self.terms.as_slice() {
            [] => "0px".into(),
            [(u, v)] => format!("{}{}", fmt_num(*v), u),
            many => {
                let mut s = String::from("calc(");
                for (i, (u, v)) in many.iter().enumerate() {
                    if i == 0 {
                        let _ = write!(s, "{}{}", fmt_num(*v), u);
                    } else if *v < 0.0 {
                        let _ = write!(s, " - {}{}", fmt_num(-*v), u);
                    } else {
                        let _ = write!(s, " + {}{}", fmt_num(*v), u);
                    }
                }
                s.push(')');
                s
            }
        }
    }
}

fn unit_rank(u: &str) -> u8 {
    if u == "%" { 0 } else { 1 }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub fn to_rgba8(self) -> [u8; 4] {
        let c = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        [c(self.r), c(self.g), c(self.b), (self.a.clamp(0.0, 1.0) * 255.0).round() as u8]
    }

    pub fn css(&self) -> String {
        let [r, g, b, a] = self.to_rgba8();
        if a == 255 {
            format!("rgb({r}, {g}, {b})")
        } else {
            format!("rgba({r}, {g}, {b}, {})", fmt_num((a as f64 / 255.0 * 1000.0).round() / 1000.0))
        }
    }

    fn lerp(&self, o: &Color, t: f64) -> Color {
        let (pa, pb) = (self.a.clamp(0.0, 1.0), o.a.clamp(0.0, 1.0));
        let a = pa + (pb - pa) * t;
        if a <= 0.0 {
            return Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
        }
        let ch = |x: f64, y: f64| (x * pa + (y * pb - x * pa) * t) / a;
        Color { r: ch(self.r, o.r), g: ch(self.g, o.g), b: ch(self.b, o.b), a }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TFn {
    Translate(Calc, Calc),
    Translate3d(Calc, Calc, Calc),
    Scale(f64, f64),
    Scale3d(f64, f64, f64),
    Rotate(f64),
    RotateX(f64),
    RotateY(f64),
    Skew(f64, f64),
    Perspective(Calc),
    Matrix([f64; 6]),
    Matrix3d(Box<[f64; 16]>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum FuncArg {
    Dim(Calc),
    Num(f64),
    Angle(f64),
    Color(Color),
    Kw(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FuncCall {
    pub name: String,
    pub groups: Vec<Vec<FuncArg>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AnimValue {
    Number(f64),
    Dim(Calc),
    DimList(Vec<Calc>),
    Color(Color),
    Transform(Vec<TFn>),
    Angle(f64),
    /// `scale`: always three numbers.
    Scale([f64; 3]),
    /// `filter` and `backdrop-filter` (identity-padded) or `clip-path` shapes (not padded).
    Funcs { list: Vec<FuncCall>, filter: bool },
    Discrete(String),
}

const NUMBER_PROPS: &[&str] = &[
    "opacity", "fill-opacity", "stroke-opacity", "flood-opacity", "stop-opacity", "flex-grow", "flex-shrink", "font-weight", "z-index", "order",
    "stroke-miterlimit", "line-height", "zoom", "orphans", "widows", "font-size-adjust", "tab-size",
];
const PERCENT_NUMBER_PROPS: &[&str] = &["opacity", "fill-opacity", "stroke-opacity", "flood-opacity", "stop-opacity"];
const INTEGER_PROPS: &[&str] = &["z-index", "order"];

fn is_color_prop(p: &str) -> bool {
    matches!(p, "color" | "fill" | "stroke" | "stop-color" | "flood-color" | "lighting-color" | "caret-color" | "accent-color" | "text-decoration-color" | "column-rule-color")
        || p.ends_with("-color")
}

pub fn camel_to_kebab(name: &str) -> String {
    if name.starts_with("--") {
        return name.to_string();
    }
    if name == "cssFloat" {
        return "float".into();
    }
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i == 0 && name.starts_with("Webkit") {
                out.push('-');
            } else if i > 0 {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn parse_value(prop: &str, text: &str) -> AnimValue {
    let text = text.trim();
    let lower = text.to_ascii_lowercase();
    if matches!(lower.as_str(), "inherit" | "initial" | "unset" | "revert" | "currentcolor") || lower.contains("var(") {
        return AnimValue::Discrete(text.to_string());
    }
    let parsed = match prop {
        "transform" => parse_transform(text).map(AnimValue::Transform),
        "translate" => parse_translate(text),
        "rotate" => parse_rotate(text),
        "scale" => parse_scale(text),
        "filter" | "backdrop-filter" | "-webkit-backdrop-filter" => parse_funcs(text, true),
        "clip-path" => parse_funcs(text, false),
        _ => parse_generic(prop, text),
    };
    parsed.unwrap_or_else(|| AnimValue::Discrete(text.to_string()))
}

fn parse_generic(prop: &str, text: &str) -> Option<AnimValue> {
    let lower = text.to_ascii_lowercase();
    if NUMBER_PROPS.contains(&prop) {
        if let Some(n) = lower.parse::<f64>().ok().filter(|n| n.is_finite()) {
            return Some(AnimValue::Number(n));
        }
        if PERCENT_NUMBER_PROPS.contains(&prop)
            && let Some(p) = lower.strip_suffix('%').and_then(|n| n.trim().parse::<f64>().ok()) {
                return Some(AnimValue::Number(p / 100.0));
            }
    }
    if is_color_prop(prop)
        && let Some(c) = parse_color(text) {
            return Some(AnimValue::Color(c));
        }
    if let Some(c) = parse_calc_value(text) {
        return Some(match c.as_number() {
            Some(n) if !(n == 0.0 && is_lengthy(prop)) => AnimValue::Number(n),
            _ => AnimValue::Dim(c),
        });
    }
    let toks = split_top(text, ' ');
    if toks.len() > 1 && toks.len() <= 4 {
        let dims: Option<Vec<Calc>> = toks.iter().map(|t| parse_calc_value(t).map(|c| if c.as_number() == Some(0.0) { Calc::zero() } else { c })).collect();
        if let Some(d) = dims
            && d.iter().all(|c| c.as_number().is_none()) {
                return Some(AnimValue::DimList(d));
            }
    }
    parse_color(text).map(AnimValue::Color)
}

fn is_lengthy(prop: &str) -> bool {
    !NUMBER_PROPS.contains(&prop)
}

/// Splits on `sep` outside parentheses; runs of the separator count once for whitespace.
pub fn split_top(text: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in text.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            c if depth == 0 && (c == sep || (sep == ' ' && c.is_whitespace())) => {
                if sep != ' ' || !cur.is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            c => cur.push(c),
        }
    }
    if sep != ' ' || !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn unit_scale(unit: &str) -> Option<(&'static str, f64)> {
    Some(match unit {
        "px" => ("px", 1.0),
        "%" => ("%", 1.0),
        "em" => ("em", 1.0),
        "rem" => ("rem", 1.0),
        "vw" => ("vw", 1.0),
        "vh" => ("vh", 1.0),
        "vmin" => ("vmin", 1.0),
        "vmax" => ("vmax", 1.0),
        "svh" | "lvh" | "dvh" => ("vh", 1.0),
        "svw" | "lvw" | "dvw" => ("vw", 1.0),
        "ch" => ("ch", 1.0),
        "ex" => ("ex", 1.0),
        "lh" => ("lh", 1.0),
        "pt" => ("px", 96.0 / 72.0),
        "pc" => ("px", 16.0),
        "in" => ("px", 96.0),
        "cm" => ("px", 96.0 / 2.54),
        "mm" => ("px", 96.0 / 25.4),
        "q" => ("px", 96.0 / 101.6),
        _ => return None,
    })
}

fn split_number(tok: &str) -> Option<(f64, &str)> {
    let b = tok.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits_from = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut n_digits = i - digits_from;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let frac_from = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        n_digits += i - frac_from;
    }
    if n_digits == 0 {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        if j < b.len() && b[j].is_ascii_digit() {
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            i = j;
        }
    }
    tok[..i].parse().ok().map(|n| (n, &tok[i..]))
}

pub fn parse_angle(tok: &str) -> Option<f64> {
    let tok = tok.trim().to_ascii_lowercase();
    let (n, unit) = split_number(&tok)?;
    match unit {
        "deg" => Some(n),
        "rad" => Some(n.to_degrees()),
        "turn" => Some(n * 360.0),
        "grad" => Some(n * 0.9),
        "" if n == 0.0 => Some(0.0),
        _ => None,
    }
}

/// A length, percentage, number or `calc()` as a sum of units; `None` if the text is anything else.
pub fn parse_calc_value(text: &str) -> Option<Calc> {
    let text = text.trim().to_ascii_lowercase();
    let mut p = CalcParser { s: text.as_bytes(), i: 0, text: &text };
    let v = p.expr_top()?;
    p.ws();
    if p.i != p.s.len() {
        return None;
    }
    Some(v.norm())
}

struct CalcParser<'a> {
    s: &'a [u8],
    i: usize,
    text: &'a str,
}

impl CalcParser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn expr_top(&mut self) -> Option<Calc> {
        self.ws();
        if self.text[self.i..].starts_with("calc(") {
            self.i += 5;
            let v = self.expr()?;
            self.ws();
            if self.s.get(self.i) != Some(&b')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        self.atom()
    }

    fn expr(&mut self) -> Option<Calc> {
        let mut acc = self.term()?;
        loop {
            self.ws();
            let op = match self.s.get(self.i) {
                Some(b'+') => 1.0,
                Some(b'-') => -1.0,
                _ => return Some(acc),
            };
            self.i += 1;
            let rhs = self.term()?;
            let mixed = (acc.as_number().is_some() && rhs.as_number().is_none() && !acc.is_zero()) || (rhs.as_number().is_some() && acc.as_number().is_none() && !rhs.is_zero());
            if mixed {
                return None;
            }
            for (u, v) in rhs.terms {
                acc.terms.push((u, v * op));
            }
            acc = acc.norm();
        }
    }

    fn term(&mut self) -> Option<Calc> {
        let mut acc = self.factor()?;
        loop {
            self.ws();
            match self.s.get(self.i) {
                Some(b'*') => {
                    self.i += 1;
                    let rhs = self.factor()?;
                    acc = if let Some(k) = rhs.as_number() {
                        scale_calc(acc, k)
                    } else {
                        let k = acc.as_number()?;
                        scale_calc(rhs, k)
                    };
                }
                Some(b'/') => {
                    self.i += 1;
                    let rhs = self.factor()?;
                    let k = rhs.as_number()?;
                    if k == 0.0 {
                        return None;
                    }
                    acc = scale_calc(acc, 1.0 / k);
                }
                _ => return Some(acc),
            }
        }
    }

    fn factor(&mut self) -> Option<Calc> {
        self.ws();
        if self.s.get(self.i) == Some(&b'(') {
            self.i += 1;
            let v = self.expr()?;
            self.ws();
            if self.s.get(self.i) != Some(&b')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        if self.text[self.i..].starts_with("calc(") {
            return self.expr_top();
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<Calc> {
        self.ws();
        let rest = &self.text[self.i..];
        let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '*' | '/' | '(' | ')')).unwrap_or(rest.len());
        let tok = &rest[..end];
        if tok.is_empty() {
            return None;
        }
        self.i += end;
        let (n, unit) = split_number(tok)?;
        if unit.is_empty() {
            return Some(Calc::single("", n));
        }
        let (u, k) = unit_scale(unit)?;
        Some(Calc::single(u, n * k))
    }
}

fn scale_calc(c: Calc, k: f64) -> Calc {
    Calc { terms: c.terms.into_iter().map(|(u, v)| (u, v * k)).collect() }
}

// ---- colour ------------------------------------------------------------------------------------------------------

const NAMED: &[(&str, [u8; 3])] = &[
    ("black", [0, 0, 0]),
    ("white", [255, 255, 255]),
    ("red", [255, 0, 0]),
    ("lime", [0, 255, 0]),
    ("green", [0, 128, 0]),
    ("blue", [0, 0, 255]),
    ("yellow", [255, 255, 0]),
    ("cyan", [0, 255, 255]),
    ("aqua", [0, 255, 255]),
    ("magenta", [255, 0, 255]),
    ("fuchsia", [255, 0, 255]),
    ("gray", [128, 128, 128]),
    ("grey", [128, 128, 128]),
    ("silver", [192, 192, 192]),
    ("maroon", [128, 0, 0]),
    ("olive", [128, 128, 0]),
    ("purple", [128, 0, 128]),
    ("teal", [0, 128, 128]),
    ("navy", [0, 0, 128]),
    ("orange", [255, 165, 0]),
    ("pink", [255, 192, 203]),
    ("gold", [255, 215, 0]),
    ("coral", [255, 127, 80]),
    ("tomato", [255, 99, 71]),
    ("crimson", [220, 20, 60]),
    ("indigo", [75, 0, 130]),
    ("violet", [238, 130, 238]),
    ("brown", [165, 42, 42]),
    ("lightgray", [211, 211, 211]),
    ("lightgrey", [211, 211, 211]),
    ("darkgray", [169, 169, 169]),
    ("darkgrey", [169, 169, 169]),
    ("rebeccapurple", [102, 51, 153]),
];

pub fn parse_color(text: &str) -> Option<Color> {
    let t = text.trim().to_ascii_lowercase();
    if t == "transparent" {
        return Some(Color::default());
    }
    if let Some(hex) = t.strip_prefix('#') {
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let h = |s: &str| u8::from_str_radix(s, 16).ok().map(f64::from);
        return match hex.len() {
            3 | 4 => {
                let d: Vec<String> = hex.chars().map(|c| format!("{c}{c}")).collect();
                Some(Color { r: h(&d[0])?, g: h(&d[1])?, b: h(&d[2])?, a: d.get(3).map_or(Some(1.0), |a| h(a).map(|v| v / 255.0))? })
            }
            6 | 8 => Some(Color { r: h(&hex[0..2])?, g: h(&hex[2..4])?, b: h(&hex[4..6])?, a: if hex.len() == 8 { h(&hex[6..8])? / 255.0 } else { 1.0 } }),
            _ => None,
        };
    }
    if let Some((name, args)) = t.strip_suffix(')').and_then(|s| s.split_once('(')) {
        let args = args.replace(['/', ','], " ");
        let parts: Vec<&str> = args.split_whitespace().collect();
        if parts.len() < 3 || parts.len() > 4 {
            return None;
        }
        let alpha = match parts.get(3) {
            Some(a) => match a.strip_suffix('%') {
                Some(p) => p.parse::<f64>().ok()? / 100.0,
                None => a.parse::<f64>().ok()?,
            },
            None => 1.0,
        };
        let chan = |s: &str| -> Option<f64> {
            match s.strip_suffix('%') {
                Some(p) => Some(p.parse::<f64>().ok()? * 2.55),
                None => s.parse::<f64>().ok(),
            }
        };
        match name.trim() {
            "rgb" | "rgba" => return Some(Color { r: chan(parts[0])?, g: chan(parts[1])?, b: chan(parts[2])?, a: alpha }),
            "hsl" | "hsla" => {
                let h = parse_angle(parts[0]).or_else(|| parts[0].parse::<f64>().ok())?;
                let s = parts[1].strip_suffix('%')?.parse::<f64>().ok()? / 100.0;
                let l = parts[2].strip_suffix('%')?.parse::<f64>().ok()? / 100.0;
                let (r, g, b) = hsl_to_rgb(h, s, l);
                return Some(Color { r, g, b, a: alpha });
            }
            _ => return None,
        }
    }
    NAMED.iter().find(|(n, _)| *n == t).map(|(_, c)| Color { r: c[0] as f64, g: c[1] as f64, b: c[2] as f64, a: 1.0 })
}

fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let h = h.rem_euclid(360.0) / 360.0;
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hue = |mut t: f64| {
        t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        v * 255.0
    };
    (hue(h + 1.0 / 3.0), hue(h), hue(h - 1.0 / 3.0))
}

// ---- transform ---------------------------------------------------------------------------------------------------

fn func_parts(tok: &str) -> Option<(String, Vec<String>)> {
    let tok = tok.trim();
    let open = tok.find('(')?;
    let inner = tok[open + 1..].strip_suffix(')')?;
    Some((tok[..open].trim().to_ascii_lowercase(), split_top(inner, ',')))
}

fn dim_arg(s: &str) -> Option<Calc> {
    let c = parse_calc_value(s)?;
    match c.as_number() {
        Some(n) if n == 0.0 => Some(Calc::zero()),
        Some(_) => None,
        None => Some(c),
    }
}

fn num_arg(s: &str) -> Option<f64> {
    parse_calc_value(s)?.as_number()
}

pub fn parse_transform(text: &str) -> Option<Vec<TFn>> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(vec![]);
    }
    let mut out = Vec::new();
    for tok in split_top(t, ' ') {
        let (name, a) = func_parts(&tok)?;
        let f = match (name.as_str(), a.len()) {
            ("translate", 1) => TFn::Translate(dim_arg(&a[0])?, Calc::zero()),
            ("translate", 2) => TFn::Translate(dim_arg(&a[0])?, dim_arg(&a[1])?),
            ("translatex", 1) => TFn::Translate(dim_arg(&a[0])?, Calc::zero()),
            ("translatey", 1) => TFn::Translate(Calc::zero(), dim_arg(&a[0])?),
            ("translatez", 1) => TFn::Translate3d(Calc::zero(), Calc::zero(), dim_arg(&a[0])?),
            ("translate3d", 3) => TFn::Translate3d(dim_arg(&a[0])?, dim_arg(&a[1])?, dim_arg(&a[2])?),
            ("scale", 1) => {
                let s = num_arg(&a[0])?;
                TFn::Scale(s, s)
            }
            ("scale", 2) => TFn::Scale(num_arg(&a[0])?, num_arg(&a[1])?),
            ("scalex", 1) => TFn::Scale(num_arg(&a[0])?, 1.0),
            ("scaley", 1) => TFn::Scale(1.0, num_arg(&a[0])?),
            ("scalez", 1) => TFn::Scale3d(1.0, 1.0, num_arg(&a[0])?),
            ("scale3d", 3) => TFn::Scale3d(num_arg(&a[0])?, num_arg(&a[1])?, num_arg(&a[2])?),
            ("rotate" | "rotatez", 1) => TFn::Rotate(parse_angle(&a[0])?),
            ("rotatex", 1) => TFn::RotateX(parse_angle(&a[0])?),
            ("rotatey", 1) => TFn::RotateY(parse_angle(&a[0])?),
            ("skew", 1) => TFn::Skew(parse_angle(&a[0])?, 0.0),
            ("skew", 2) => TFn::Skew(parse_angle(&a[0])?, parse_angle(&a[1])?),
            ("skewx", 1) => TFn::Skew(parse_angle(&a[0])?, 0.0),
            ("skewy", 1) => TFn::Skew(0.0, parse_angle(&a[0])?),
            ("perspective", 1) => TFn::Perspective(dim_arg(&a[0])?),
            ("matrix", 6) => {
                let mut m = [0.0; 6];
                for (i, v) in a.iter().enumerate() {
                    m[i] = num_arg(v)?;
                }
                TFn::Matrix(m)
            }
            ("matrix3d", 16) => {
                let mut m = Box::new([0.0; 16]);
                for (i, v) in a.iter().enumerate() {
                    m[i] = num_arg(v)?;
                }
                TFn::Matrix3d(m)
            }
            _ => return None,
        };
        out.push(f);
    }
    Some(out)
}

fn tfn_css(f: &TFn) -> String {
    match f {
        TFn::Translate(x, y) => format!("translate({}, {})", x.css(), y.css()),
        TFn::Translate3d(x, y, z) => format!("translate3d({}, {}, {})", x.css(), y.css(), z.css()),
        TFn::Scale(x, y) => format!("scale({}, {})", fmt_num(*x), fmt_num(*y)),
        TFn::Scale3d(x, y, z) => format!("scale3d({}, {}, {})", fmt_num(*x), fmt_num(*y), fmt_num(*z)),
        TFn::Rotate(a) => format!("rotate({}deg)", fmt_num(*a)),
        TFn::RotateX(a) => format!("rotateX({}deg)", fmt_num(*a)),
        TFn::RotateY(a) => format!("rotateY({}deg)", fmt_num(*a)),
        TFn::Skew(x, y) => format!("skew({}deg, {}deg)", fmt_num(*x), fmt_num(*y)),
        TFn::Perspective(d) => format!("perspective({})", d.css()),
        TFn::Matrix(m) => format!("matrix({})", m.iter().map(|v| fmt_num(*v)).collect::<Vec<_>>().join(", ")),
        TFn::Matrix3d(m) => format!("matrix3d({})", m.iter().map(|v| fmt_num(*v)).collect::<Vec<_>>().join(", ")),
    }
}

fn identity_of(f: &TFn) -> TFn {
    match f {
        TFn::Translate(..) => TFn::Translate(Calc::zero(), Calc::zero()),
        TFn::Translate3d(..) => TFn::Translate3d(Calc::zero(), Calc::zero(), Calc::zero()),
        TFn::Scale(..) => TFn::Scale(1.0, 1.0),
        TFn::Scale3d(..) => TFn::Scale3d(1.0, 1.0, 1.0),
        TFn::Rotate(_) => TFn::Rotate(0.0),
        TFn::RotateX(_) => TFn::RotateX(0.0),
        TFn::RotateY(_) => TFn::RotateY(0.0),
        TFn::Skew(..) => TFn::Skew(0.0, 0.0),
        TFn::Perspective(_) => TFn::Perspective(Calc::single("px", f64::INFINITY)),
        TFn::Matrix(_) => TFn::Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        TFn::Matrix3d(_) => {
            let mut m = Box::new([0.0; 16]);
            for i in 0..4 {
                m[i * 5] = 1.0;
            }
            TFn::Matrix3d(m)
        }
    }
}

fn lerp_f(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn lerp_tfn(a: &TFn, b: &TFn, t: f64) -> Option<TFn> {
    Some(match (a, b) {
        (TFn::Translate(ax, ay), TFn::Translate(bx, by)) => TFn::Translate(ax.lerp(bx, t), ay.lerp(by, t)),
        (TFn::Translate3d(ax, ay, az), TFn::Translate3d(bx, by, bz)) => TFn::Translate3d(ax.lerp(bx, t), ay.lerp(by, t), az.lerp(bz, t)),
        (TFn::Translate(ax, ay), TFn::Translate3d(..)) => return lerp_tfn(&TFn::Translate3d(ax.clone(), ay.clone(), Calc::zero()), b, t),
        (TFn::Translate3d(..), TFn::Translate(bx, by)) => return lerp_tfn(a, &TFn::Translate3d(bx.clone(), by.clone(), Calc::zero()), t),
        (TFn::Scale(ax, ay), TFn::Scale(bx, by)) => TFn::Scale(lerp_f(*ax, *bx, t), lerp_f(*ay, *by, t)),
        (TFn::Scale3d(ax, ay, az), TFn::Scale3d(bx, by, bz)) => TFn::Scale3d(lerp_f(*ax, *bx, t), lerp_f(*ay, *by, t), lerp_f(*az, *bz, t)),
        (TFn::Scale(ax, ay), TFn::Scale3d(..)) => return lerp_tfn(&TFn::Scale3d(*ax, *ay, 1.0), b, t),
        (TFn::Scale3d(..), TFn::Scale(bx, by)) => return lerp_tfn(a, &TFn::Scale3d(*bx, *by, 1.0), t),
        (TFn::Rotate(x), TFn::Rotate(y)) => TFn::Rotate(lerp_f(*x, *y, t)),
        (TFn::RotateX(x), TFn::RotateX(y)) => TFn::RotateX(lerp_f(*x, *y, t)),
        (TFn::RotateY(x), TFn::RotateY(y)) => TFn::RotateY(lerp_f(*x, *y, t)),
        (TFn::Skew(ax, ay), TFn::Skew(bx, by)) => TFn::Skew(lerp_f(*ax, *bx, t), lerp_f(*ay, *by, t)),
        (TFn::Perspective(x), TFn::Perspective(y)) => TFn::Perspective(x.lerp(y, t)),
        (TFn::Matrix(x), TFn::Matrix(y)) => {
            let mut m = [0.0; 6];
            for i in 0..6 {
                m[i] = lerp_f(x[i], y[i], t);
            }
            TFn::Matrix(m)
        }
        (TFn::Matrix3d(x), TFn::Matrix3d(y)) => {
            let mut m = Box::new([0.0; 16]);
            for i in 0..16 {
                m[i] = lerp_f(x[i], y[i], t);
            }
            TFn::Matrix3d(m)
        }
        _ => return None,
    })
}

fn lerp_transform(a: &[TFn], b: &[TFn], t: f64) -> Option<Vec<TFn>> {
    let common = a.len().min(b.len());
    let mut out = Vec::new();
    for i in 0..common {
        out.push(lerp_tfn(&a[i], &b[i], t)?);
    }
    for f in &a[common..] {
        out.push(lerp_tfn(f, &identity_of(f), t)?);
    }
    for f in &b[common..] {
        out.push(lerp_tfn(&identity_of(f), f, t)?);
    }
    Some(out)
}

fn parse_translate(text: &str) -> Option<AnimValue> {
    if text.trim().eq_ignore_ascii_case("none") {
        return Some(AnimValue::DimList(vec![Calc::zero(), Calc::zero()]));
    }
    let toks = split_top(text, ' ');
    if toks.is_empty() || toks.len() > 3 {
        return None;
    }
    let mut dims: Vec<Calc> = toks.iter().map(|t| dim_arg(t)).collect::<Option<_>>()?;
    while dims.len() < 2 {
        dims.push(Calc::zero());
    }
    Some(AnimValue::DimList(dims))
}

fn parse_rotate(text: &str) -> Option<AnimValue> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(AnimValue::Angle(0.0));
    }
    parse_angle(t).map(AnimValue::Angle)
}

fn parse_scale(text: &str) -> Option<AnimValue> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(AnimValue::Scale([1.0, 1.0, 1.0]));
    }
    let n: Vec<f64> = split_top(t, ' ').iter().map(|s| num_arg(s)).collect::<Option<_>>()?;
    match n.as_slice() {
        [x] => Some(AnimValue::Scale([*x, *x, 1.0])),
        [x, y] => Some(AnimValue::Scale([*x, *y, 1.0])),
        [x, y, z] => Some(AnimValue::Scale([*x, *y, *z])),
        _ => None,
    }
}

// ---- filter and shape functions ----------------------------------------------------------------------------------

const AMOUNT_FILTERS: &[&str] = &["brightness", "contrast", "grayscale", "invert", "opacity", "saturate", "sepia"];

fn parse_func_arg(name: &str, tok: &str) -> Option<FuncArg> {
    let low = tok.to_ascii_lowercase();
    if let Some(a) = parse_angle(&low)
        && (low.ends_with("deg") || low.ends_with("rad") || low.ends_with("turn") || low.ends_with("grad")) {
            return Some(FuncArg::Angle(a));
        }
    if AMOUNT_FILTERS.contains(&name) {
        if let Some(p) = low.strip_suffix('%') {
            return Some(FuncArg::Num(p.parse::<f64>().ok()? / 100.0));
        }
        return Some(FuncArg::Num(low.parse().ok()?));
    }
    if let Some(c) = parse_calc_value(tok) {
        return Some(match c.as_number() {
            Some(n) if n == 0.0 && name != "hue-rotate" => FuncArg::Dim(Calc::zero()),
            Some(n) => FuncArg::Num(n),
            None => FuncArg::Dim(c),
        });
    }
    if let Some(c) = parse_color(tok) {
        return Some(FuncArg::Color(c));
    }
    if low.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
        return Some(FuncArg::Kw(low));
    }
    None
}

fn parse_funcs(text: &str, filter: bool) -> Option<AnimValue> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some(AnimValue::Funcs { list: vec![], filter });
    }
    let mut list = Vec::new();
    for tok in split_top(t, ' ') {
        let (name, groups_raw) = func_parts(&tok)?;
        let mut groups = Vec::new();
        for g in &groups_raw {
            let mut args = Vec::new();
            for a in split_top(g, ' ') {
                args.push(parse_func_arg(&name, &a)?);
            }
            groups.push(args);
        }
        if name == "inset" {
            groups = canonical_inset(groups)?;
        }
        list.push(FuncCall { name, groups });
    }
    if list.is_empty() {
        return None;
    }
    Some(AnimValue::Funcs { list, filter })
}

fn expand4(v: &[FuncArg]) -> Option<Vec<FuncArg>> {
    Some(match v {
        [a] => vec![a.clone(), a.clone(), a.clone(), a.clone()],
        [a, b] => vec![a.clone(), b.clone(), a.clone(), b.clone()],
        [a, b, c] => vec![a.clone(), b.clone(), c.clone(), b.clone()],
        [a, b, c, d] => vec![a.clone(), b.clone(), c.clone(), d.clone()],
        _ => return None,
    })
}

fn canonical_inset(groups: Vec<Vec<FuncArg>>) -> Option<Vec<Vec<FuncArg>>> {
    let [g] = groups.as_slice() else { return None };
    let split = g.iter().position(|a| matches!(a, FuncArg::Kw(k) if k == "round"));
    let (edges, round) = match split {
        Some(i) => (&g[..i], Some(&g[i + 1..])),
        None => (&g[..], None),
    };
    let mut out = expand4(edges)?;
    if let Some(r) = round {
        out.push(FuncArg::Kw("round".into()));
        out.extend(expand4(r)?);
    }
    Some(vec![out])
}

fn identity_func(name: &str) -> Option<FuncCall> {
    let arg = match name {
        "blur" => FuncArg::Dim(Calc::zero()),
        "brightness" | "contrast" | "opacity" | "saturate" => FuncArg::Num(1.0),
        "grayscale" | "invert" | "sepia" => FuncArg::Num(0.0),
        "hue-rotate" => FuncArg::Angle(0.0),
        _ => return None,
    };
    Some(FuncCall { name: name.into(), groups: vec![vec![arg]] })
}

fn lerp_arg(a: &FuncArg, b: &FuncArg, t: f64) -> Option<FuncArg> {
    Some(match (a, b) {
        (FuncArg::Dim(x), FuncArg::Dim(y)) => FuncArg::Dim(x.lerp(y, t)),
        (FuncArg::Num(x), FuncArg::Num(y)) => FuncArg::Num(lerp_f(*x, *y, t)),
        (FuncArg::Angle(x), FuncArg::Angle(y)) => FuncArg::Angle(lerp_f(*x, *y, t)),
        (FuncArg::Color(x), FuncArg::Color(y)) => FuncArg::Color(x.lerp(y, t)),
        (FuncArg::Kw(x), FuncArg::Kw(y)) if x == y => a.clone(),
        _ => return None,
    })
}

fn lerp_func(a: &FuncCall, b: &FuncCall, t: f64) -> Option<FuncCall> {
    if a.name != b.name {
        return None;
    }
    let (ga, gb) = (&a.groups, &b.groups);
    if a.name == "inset" && ga[0].len() != gb[0].len() {
        let pad = |g: &Vec<FuncArg>| -> Vec<FuncArg> {
            let mut g = g.clone();
            if g.len() == 4 {
                g.push(FuncArg::Kw("round".into()));
                g.extend(std::iter::repeat_n(FuncArg::Dim(Calc::zero()), 4));
            }
            g
        };
        return lerp_func(&FuncCall { name: a.name.clone(), groups: vec![pad(&ga[0])] }, &FuncCall { name: b.name.clone(), groups: vec![pad(&gb[0])] }, t);
    }
    if ga.len() != gb.len() {
        return None;
    }
    let mut groups = Vec::new();
    for (x, y) in ga.iter().zip(gb) {
        if x.len() != y.len() {
            return None;
        }
        groups.push(x.iter().zip(y).map(|(p, q)| lerp_arg(p, q, t)).collect::<Option<Vec<_>>>()?);
    }
    Some(FuncCall { name: a.name.clone(), groups })
}

fn arg_css(a: &FuncArg) -> String {
    match a {
        FuncArg::Dim(c) => c.css(),
        FuncArg::Num(n) => fmt_num(*n),
        FuncArg::Angle(a) => format!("{}deg", fmt_num(*a)),
        FuncArg::Color(c) => c.css(),
        FuncArg::Kw(k) => k.clone(),
    }
}

fn funcs_css(list: &[FuncCall]) -> String {
    if list.is_empty() {
        return "none".into();
    }
    list.iter()
        .map(|f| format!("{}({})", f.name, f.groups.iter().map(|g| g.iter().map(arg_css).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(", ")))
        .collect::<Vec<_>>()
        .join(" ")
}

fn lerp_funcs(a: &[FuncCall], b: &[FuncCall], filter: bool, t: f64) -> Option<Vec<FuncCall>> {
    if a.len() != b.len() {
        if !filter {
            return None;
        }
        let common = a.len().min(b.len());
        let mut out = Vec::new();
        for i in 0..common {
            out.push(lerp_func(&a[i], &b[i], t)?);
        }
        for f in &a[common..] {
            out.push(lerp_func(f, &identity_func(&f.name)?, t)?);
        }
        for f in &b[common..] {
            out.push(lerp_func(&identity_func(&f.name)?, f, t)?);
        }
        return Some(out);
    }
    a.iter().zip(b).map(|(x, y)| lerp_func(x, y, t)).collect()
}

// ---- interpolate and print ---------------------------------------------------------------------------------------

impl AnimValue {
    pub fn css(&self) -> String {
        match self {
            AnimValue::Number(n) => fmt_num(*n),
            AnimValue::Dim(c) => c.css(),
            AnimValue::DimList(l) => l.iter().map(Calc::css).collect::<Vec<_>>().join(" "),
            AnimValue::Color(c) => c.css(),
            AnimValue::Transform(l) => {
                if l.is_empty() {
                    "none".into()
                } else {
                    l.iter().map(tfn_css).collect::<Vec<_>>().join(" ")
                }
            }
            AnimValue::Angle(a) => format!("{}deg", fmt_num(*a)),
            AnimValue::Scale([x, y, z]) => {
                if *z != 1.0 {
                    format!("{} {} {}", fmt_num(*x), fmt_num(*y), fmt_num(*z))
                } else if x == y {
                    fmt_num(*x)
                } else {
                    format!("{} {}", fmt_num(*x), fmt_num(*y))
                }
            }
            AnimValue::Funcs { list, .. } => funcs_css(list),
            AnimValue::Discrete(s) => s.clone(),
        }
    }
}

fn discrete(prop: &str, a: &AnimValue, b: &AnimValue, t: f64) -> AnimValue {
    if matches!(prop, "visibility" | "display") {
        let (sa, sb) = (a.css(), b.css());
        let off = if prop == "visibility" { "hidden" } else { "none" };
        let (a_on, b_on) = (sa != off, sb != off);
        if a_on != b_on && t > 0.0 && t < 1.0 {
            return if a_on { a.clone() } else { b.clone() };
        }
    }
    if t < 0.5 { a.clone() } else { b.clone() }
}

/// Interpolates `a` to `b` at `t` (outside `0..=1` extrapolates where the type allows it).
pub fn interpolate(prop: &str, a: &AnimValue, b: &AnimValue, t: f64) -> AnimValue {
    let fix_int = |v: f64| if INTEGER_PROPS.contains(&prop) { v.round() } else { v };
    let r = match (a, b) {
        (AnimValue::Number(x), AnimValue::Number(y)) => Some(AnimValue::Number(fix_int(lerp_f(*x, *y, t)))),
        (AnimValue::Dim(x), AnimValue::Dim(y)) => Some(AnimValue::Dim(x.lerp(y, t))),
        (AnimValue::Number(n), AnimValue::Dim(y)) if *n == 0.0 => Some(AnimValue::Dim(Calc::zero().lerp(y, t))),
        (AnimValue::Dim(x), AnimValue::Number(n)) if *n == 0.0 => Some(AnimValue::Dim(x.lerp(&Calc::zero(), t))),
        (AnimValue::DimList(x), AnimValue::DimList(y)) if x.len() == y.len() => Some(AnimValue::DimList(x.iter().zip(y).map(|(p, q)| p.lerp(q, t)).collect())),
        (AnimValue::DimList(x), AnimValue::DimList(y)) if prop == "translate" => {
            let n = x.len().max(y.len());
            let get = |l: &Vec<Calc>, i: usize| l.get(i).cloned().unwrap_or_else(Calc::zero);
            Some(AnimValue::DimList((0..n).map(|i| get(x, i).lerp(&get(y, i), t)).collect()))
        }
        (AnimValue::Color(x), AnimValue::Color(y)) => Some(AnimValue::Color(x.lerp(y, t))),
        (AnimValue::Transform(x), AnimValue::Transform(y)) => lerp_transform(x, y, t).map(AnimValue::Transform),
        (AnimValue::Angle(x), AnimValue::Angle(y)) => Some(AnimValue::Angle(lerp_f(*x, *y, t))),
        (AnimValue::Scale(x), AnimValue::Scale(y)) => Some(AnimValue::Scale([lerp_f(x[0], y[0], t), lerp_f(x[1], y[1], t), lerp_f(x[2], y[2], t)])),
        (AnimValue::Funcs { list: x, filter: f1 }, AnimValue::Funcs { list: y, filter: f2 }) if f1 == f2 => {
            lerp_funcs(x, y, *f1, t).map(|list| AnimValue::Funcs { list, filter: *f1 })
        }
        _ => None,
    };
    r.unwrap_or_else(|| discrete(prop, a, b, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calc_with_units_and_scalars() {
        let c = parse_calc_value("calc(1920px * 0.05)").unwrap();
        assert_eq!(c.as_px(), Some(96.0));
        assert_eq!(parse_calc_value("calc(10% + 5px)").unwrap().css(), "calc(10% + 5px)");
        assert_eq!(parse_calc_value("calc(100% - 2 * 5px)").unwrap().css(), "calc(100% - 10px)");
        assert!(parse_calc_value("calc(1px * 2px)").is_none());
        assert_eq!(parse_calc_value("12pt").unwrap().as_px(), Some(16.0));
    }

    #[test]
    fn lengths_across_units_make_calc() {
        let a = parse_value("width", "10px");
        let b = parse_value("width", "50%");
        assert_eq!(interpolate("width", &a, &b, 0.5).css(), "calc(25% + 5px)");
    }

    #[test]
    fn colours_premultiplied() {
        let a = parse_value("color", "rgba(255, 0, 0, 0)");
        let b = parse_value("color", "#0000ff");
        assert_eq!(interpolate("color", &a, &b, 0.5).css(), "rgba(0, 0, 255, 0.502)");
        let c = interpolate("color", &parse_value("color", "#000"), &parse_value("color", "#fff"), 0.5);
        assert_eq!(c.css(), "rgb(128, 128, 128)");
    }

    #[test]
    fn transform_lists_pad_with_identity() {
        let a = parse_value("transform", "translateX(10px)");
        let b = parse_value("transform", "translateX(20px) rotate(90deg)");
        assert_eq!(interpolate("transform", &a, &b, 0.5).css(), "translate(15px, 0px) rotate(45deg)");
        let none = parse_value("transform", "none");
        assert_eq!(interpolate("transform", &none, &b, 1.0).css(), "translate(20px, 0px) rotate(90deg)");
    }

    #[test]
    fn individual_transform_properties() {
        let a = parse_value("translate", "0 0");
        let b = parse_value("translate", "calc(1920px * 0.05) 10%");
        assert_eq!(interpolate("translate", &a, &b, 0.5).css(), "48px 5%");
        assert_eq!(interpolate("scale", &parse_value("scale", "1"), &parse_value("scale", "2"), 0.5).css(), "1.5");
        assert_eq!(interpolate("rotate", &parse_value("rotate", "0deg"), &parse_value("rotate", "0.5turn"), 0.5).css(), "90deg");
    }

    #[test]
    fn filter_and_clip_path() {
        let a = parse_value("filter", "blur(10px)");
        let b = parse_value("filter", "blur(0px)");
        assert_eq!(interpolate("filter", &a, &b, 0.3).css(), "blur(7px)");
        assert_eq!(interpolate("filter", &parse_value("filter", "none"), &a, 0.5).css(), "blur(5px)");
        let c = parse_value("clip-path", "inset(0 100% 0 0)");
        let d = parse_value("clip-path", "inset(0 0% 0 0)");
        assert_eq!(interpolate("clip-path", &c, &d, 0.25).css(), "inset(0px 75% 0px 0px)");
        let r = parse_value("clip-path", "inset(10px round 4px)");
        assert_eq!(r.css(), "inset(10px 10px 10px 10px round 4px 4px 4px 4px)");
    }

    #[test]
    fn visibility_steps() {
        let hidden = parse_value("visibility", "hidden");
        let visible = parse_value("visibility", "visible");
        assert_eq!(interpolate("visibility", &hidden, &visible, 0.0).css(), "hidden");
        assert_eq!(interpolate("visibility", &hidden, &visible, 0.01).css(), "visible");
        assert_eq!(interpolate("visibility", &visible, &hidden, 0.99).css(), "visible");
        assert_eq!(interpolate("visibility", &visible, &hidden, 1.0).css(), "hidden");
    }

    #[test]
    fn numbers_and_letter_spacing() {
        assert_eq!(interpolate("opacity", &parse_value("opacity", "0"), &parse_value("opacity", "1"), 0.25).css(), "0.25");
        let a = parse_value("letter-spacing", "-0.02em");
        let b = parse_value("letter-spacing", "0.025em");
        assert_eq!(interpolate("letter-spacing", &a, &b, 0.0).css(), "-0.02em");
        assert_eq!(parse_value("font-weight", "800").css(), "800");
    }

    #[test]
    fn camel_case_names() {
        assert_eq!(camel_to_kebab("letterSpacing"), "letter-spacing");
        assert_eq!(camel_to_kebab("backgroundColor"), "background-color");
        assert_eq!(camel_to_kebab("--x"), "--x");
        assert_eq!(camel_to_kebab("opacity"), "opacity");
    }
}
