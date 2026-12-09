//! Parsing of css value text into lengths, numbers and colours, plus `calc()` evaluation.

use lightningcss::traits::Parse;
use lightningcss::values::color::CssColor;

use crate::{Length, Rgba};

/// What a length unit needs to become pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LengthCtx {
    pub font_size: f32,
    pub root_font_size: f32,
    pub vw: f32,
    pub vh: f32,
}

impl Default for LengthCtx {
    fn default() -> Self {
        LengthCtx { font_size: 16.0, root_font_size: 16.0, vw: 1920.0, vh: 1080.0 }
    }
}

/// A length as `px + pct% of the containing block`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dim {
    pub px: f32,
    pub pct: f32,
}

#[derive(Clone, Copy, Debug)]
struct Quantity {
    v: Dim,
    /// A plain number: `v.px` holds it.
    unitless: bool,
}

impl Quantity {
    fn number(n: f32) -> Self {
        Quantity { v: Dim { px: n, pct: 0.0 }, unitless: true }
    }
    fn length(d: Dim) -> Self {
        Quantity { v: d, unitless: false }
    }
}

struct Scanner<'a> {
    s: &'a [u8],
    i: usize,
    ctx: LengthCtx,
}

impl Scanner<'_> {
    fn skip_ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.i).copied()
    }

    fn expr(&mut self) -> Option<Quantity> {
        let mut acc = self.term()?;
        loop {
            match self.peek() {
                Some(b'+') => {
                    self.i += 1;
                    let r = self.term()?;
                    acc = add(acc, r, 1.0)?;
                }
                Some(b'-') => {
                    self.i += 1;
                    let r = self.term()?;
                    acc = add(acc, r, -1.0)?;
                }
                _ => return Some(acc),
            }
        }
    }

    fn term(&mut self) -> Option<Quantity> {
        let mut acc = self.factor()?;
        loop {
            match self.peek() {
                Some(b'*') => {
                    self.i += 1;
                    let r = self.factor()?;
                    acc = match (acc.unitless, r.unitless) {
                        (_, true) => Quantity { v: Dim { px: acc.v.px * r.v.px, pct: acc.v.pct * r.v.px }, unitless: acc.unitless },
                        (true, false) => Quantity { v: Dim { px: r.v.px * acc.v.px, pct: r.v.pct * acc.v.px }, unitless: false },
                        _ => return None,
                    };
                }
                Some(b'/') => {
                    self.i += 1;
                    let r = self.factor()?;
                    if !r.unitless || r.v.px == 0.0 {
                        return None;
                    }
                    acc = Quantity { v: Dim { px: acc.v.px / r.v.px, pct: acc.v.pct / r.v.px }, unitless: acc.unitless };
                }
                _ => return Some(acc),
            }
        }
    }

    fn factor(&mut self) -> Option<Quantity> {
        match self.peek()? {
            b'(' => {
                self.i += 1;
                let q = self.expr()?;
                (self.peek()? == b')').then_some(())?;
                self.i += 1;
                Some(q)
            }
            b'-' => {
                self.i += 1;
                let q = self.factor()?;
                Some(Quantity { v: Dim { px: -q.v.px, pct: -q.v.pct }, unitless: q.unitless })
            }
            b'+' => {
                self.i += 1;
                self.factor()
            }
            c if c.is_ascii_digit() || c == b'.' => self.dimension(),
            c if c.is_ascii_alphabetic() => self.function(),
            _ => None,
        }
    }

    fn dimension(&mut self) -> Option<Quantity> {
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
            self.i += 1;
        }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) && matches!(self.s.get(self.i + 1), Some(c) if c.is_ascii_digit() || *c == b'-' || *c == b'+') {
            self.i += 2;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
            }
        }
        let n: f32 = std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()?;
        let ustart = self.i;
        if self.s.get(self.i) == Some(&b'%') {
            self.i += 1;
            return Some(Quantity::length(Dim { px: 0.0, pct: n }));
        }
        while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
            self.i += 1;
        }
        let unit = std::str::from_utf8(&self.s[ustart..self.i]).ok()?.to_ascii_lowercase();
        let c = self.ctx;
        let px = match unit.as_str() {
            "" => return Some(Quantity::number(n)),
            "px" => n,
            "em" => n * c.font_size,
            "rem" => n * c.root_font_size,
            "ch" | "ex" => n * c.font_size * 0.5,
            "vw" => n * c.vw / 100.0,
            "vh" => n * c.vh / 100.0,
            "vmin" => n * c.vw.min(c.vh) / 100.0,
            "vmax" => n * c.vw.max(c.vh) / 100.0,
            "pt" => n * 4.0 / 3.0,
            "pc" => n * 16.0,
            "in" => n * 96.0,
            "cm" => n * 96.0 / 2.54,
            "mm" => n * 96.0 / 25.4,
            "q" => n * 96.0 / 101.6,
            _ => return None,
        };
        Some(Quantity::length(Dim { px, pct: 0.0 }))
    }

    fn function(&mut self) -> Option<Quantity> {
        let start = self.i;
        while self.i < self.s.len() && (self.s[self.i].is_ascii_alphanumeric() || self.s[self.i] == b'-') {
            self.i += 1;
        }
        let name = std::str::from_utf8(&self.s[start..self.i]).ok()?.to_ascii_lowercase();
        (self.s.get(self.i) == Some(&b'(')).then_some(())?;
        self.i += 1;
        let mut args = vec![self.expr()?];
        while self.peek()? == b',' {
            self.i += 1;
            args.push(self.expr()?);
        }
        (self.peek()? == b')').then_some(())?;
        self.i += 1;
        match name.as_str() {
            "calc" if args.len() == 1 => Some(args[0]),
            "min" | "max" => fold_minmax(&args, name == "max"),
            "clamp" if args.len() == 3 => {
                let lo = fold_minmax(&[args[1], args[0]], true)?;
                fold_minmax(&[lo, args[2]], false)
            }
            _ => None,
        }
    }
}

fn add(a: Quantity, b: Quantity, sign: f32) -> Option<Quantity> {
    if a.unitless != b.unitless {
        return None;
    }
    Some(Quantity { v: Dim { px: a.v.px + sign * b.v.px, pct: a.v.pct + sign * b.v.pct }, unitless: a.unitless })
}

fn fold_minmax(args: &[Quantity], max: bool) -> Option<Quantity> {
    let first = args[0];
    if args.iter().any(|a| a.unitless != first.unitless || a.v.pct != 0.0) {
        return None;
    }
    let pick = args.iter().map(|a| a.v.px).fold(first.v.px, |m, v| if max { m.max(v) } else { m.min(v) });
    Some(Quantity { v: Dim { px: pick, pct: 0.0 }, unitless: first.unitless })
}

fn eval(text: &str, ctx: LengthCtx) -> Option<Quantity> {
    let mut sc = Scanner { s: text.as_bytes(), i: 0, ctx };
    let q = sc.expr()?;
    sc.skip_ws();
    (sc.i == sc.s.len()).then_some(q)
}

/// A length or calc expression as `px + pct`. A bare `0` is accepted.
pub fn eval_dim(text: &str, ctx: LengthCtx) -> Option<Dim> {
    let q = eval(text, ctx)?;
    (!q.unitless || q.v.px == 0.0).then_some(q.v)
}

/// A unitless number or a calc expression that reduces to one.
pub fn parse_number(text: &str) -> Option<f32> {
    let q = eval(text, LengthCtx::default())?;
    q.unitless.then_some(q.v.px)
}

pub fn parse_length(text: &str, ctx: LengthCtx) -> Option<Length> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(Length::Auto);
    }
    let d = eval_dim(t, ctx)?;
    Some(match (d.px == 0.0, d.pct == 0.0) {
        (_, true) => Length::Px(d.px),
        (true, false) => Length::Percent(d.pct),
        _ => Length::Calc { px: d.px, pct: d.pct },
    })
}

/// Colour text to sRGB. `currentcolor` takes `current`.
pub fn parse_color(text: &str, current: Rgba) -> Option<Rgba> {
    let t = text.trim();
    if t.eq_ignore_ascii_case("currentcolor") {
        return Some(current);
    }
    to_rgba(&CssColor::parse_string(t).ok()?)
}

pub fn to_rgba(c: &CssColor) -> Option<Rgba> {
    match c.to_rgb().ok()? {
        CssColor::RGBA(c) => Some(Rgba::new(c.red, c.green, c.blue, c.alpha)),
        _ => None,
    }
}

fn fmt_px(n: f32) -> String {
    let r = (n * 1000.0).round() / 1000.0;
    if r == r.trunc() { format!("{}px", r as i64) } else { format!("{r}px") }
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b'#' || b == b'%'
}

/// Rewrites every length with a relative unit (`em`, `rem`, `vw`, `vh`, ...) and every `calc()`/`min()`/`max()`/`clamp()`
/// to pixels, inside a value that stays text (transform, filter, box-shadow, gradients). Quoted text and `url()` are kept.
pub fn normalize_lengths(text: &str, ctx: LengthCtx) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let prev_ident = i > 0 && is_ident_byte(b[i - 1]);
        if c == b'"' || c == b'\'' {
            let end = text[i + 1..].find(c as char).map(|p| i + 1 + p + 1).unwrap_or(b.len());
            out.push_str(&text[i..end]);
            i = end;
            continue;
        }
        if !prev_ident && text[i..].to_ascii_lowercase().starts_with("url(") {
            let end = matching_paren(b, i + 3).map(|e| e + 1).unwrap_or(b.len());
            out.push_str(&text[i..end]);
            i = end;
            continue;
        }
        if !prev_ident && c.is_ascii_alphabetic() {
            let lower = text[i..].to_ascii_lowercase();
            if ["calc(", "min(", "max(", "clamp("].iter().any(|f| lower.starts_with(f)) {
                let open = i + text[i..].find('(').unwrap_or(0);
                if let Some(close) = matching_paren(b, open) {
                    let expr = &text[i..=close];
                    if let Some(q) = eval(expr, ctx) {
                        if q.unitless {
                            out.push_str(&format!("{}", q.v.px));
                        } else if q.v.pct == 0.0 {
                            out.push_str(&fmt_px(q.v.px));
                        } else if q.v.px == 0.0 {
                            out.push_str(&format!("{}%", q.v.pct));
                        } else {
                            out.push_str(&format!("calc({} + {}%)", fmt_px(q.v.px), q.v.pct));
                        }
                    } else {
                        out.push_str(expr);
                    }
                    i = close + 1;
                    continue;
                }
            }
        }
        let starts_number = c.is_ascii_digit() || c == b'.' || ((c == b'-' || c == b'+') && matches!(b.get(i + 1), Some(d) if d.is_ascii_digit() || *d == b'.'));
        if starts_number && !prev_ident {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            let uend = {
                let mut k = j;
                while k < b.len() && b[k].is_ascii_alphabetic() {
                    k += 1;
                }
                k
            };
            let unit = text[j..uend].to_ascii_lowercase();
            if matches!(unit.as_str(), "em" | "rem" | "vw" | "vh" | "vmin" | "vmax" | "pt" | "pc" | "in" | "cm" | "mm" | "q" | "ch" | "ex")
                && let Some(q) = eval(&text[i..uend], ctx)
            {
                out.push_str(&fmt_px(q.v.px));
                i = uend;
                continue;
            }
            out.push_str(&text[i..uend.max(j)]);
            i = uend.max(j);
            continue;
        }
        let ch = text[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn matching_paren(b: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (k, &c) in b.iter().enumerate().skip(open) {
        match c {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> LengthCtx {
        LengthCtx { font_size: 20.0, root_font_size: 16.0, vw: 1000.0, vh: 500.0 }
    }

    #[test]
    fn calc_mixes_units() {
        assert_eq!(eval_dim("calc(10px + 2em)", ctx()), Some(Dim { px: 50.0, pct: 0.0 }));
        assert_eq!(eval_dim("calc(100% - 4px)", ctx()), Some(Dim { px: -4.0, pct: 100.0 }));
        assert_eq!(eval_dim("calc(540px * 0.12)", ctx()), Some(Dim { px: 64.8, pct: 0.0 }));
        assert_eq!(eval_dim("calc(10vh * 2)", ctx()), Some(Dim { px: 100.0, pct: 0.0 }));
        assert_eq!(eval_dim("clamp(10px, 5vw, 30px)", ctx()), Some(Dim { px: 30.0, pct: 0.0 }));
        assert_eq!(eval_dim("2", ctx()), None);
    }

    #[test]
    fn lengths() {
        assert_eq!(parse_length("auto", ctx()), Some(Length::Auto));
        assert_eq!(parse_length("50%", ctx()), Some(Length::Percent(50.0)));
        assert_eq!(parse_length("1.5em", ctx()), Some(Length::Px(30.0)));
        assert_eq!(parse_length("-6%", ctx()), Some(Length::Percent(-6.0)));
    }

    #[test]
    fn normalizes_text_values() {
        assert_eq!(normalize_lengths("-50% 1.1em", ctx()), "-50% 22px");
        assert_eq!(normalize_lengths("calc(1000px * 0.14) calc(500px * 0.12)", ctx()), "140px 60px");
        assert_eq!(normalize_lengths("blur(6px) url(\"a1em.svg\")", ctx()), "blur(6px) url(\"a1em.svg\")");
        assert_eq!(normalize_lengths("scale(1.25)", ctx()), "scale(1.25)");
    }

    #[test]
    fn colours() {
        assert_eq!(parse_color("#102030", Rgba::BLACK), Some(Rgba::new(16, 32, 48, 255)));
        assert_eq!(parse_color("rgba(255, 122, 77, 0.5)", Rgba::BLACK).map(|c| c.r), Some(255));
        assert_eq!(parse_color("currentColor", Rgba::new(1, 2, 3, 255)), Some(Rgba::new(1, 2, 3, 255)));
        assert_eq!(parse_color("transparent", Rgba::BLACK), Some(Rgba::TRANSPARENT));
    }
}
