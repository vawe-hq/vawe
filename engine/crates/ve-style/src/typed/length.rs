//! lightningcss lengths to `LengthPercentage`: the single place units and `calc()` are resolved.

use lightningcss::values::calc::{Calc, MathFunction};
use lightningcss::values::length::{Length, LengthPercentage as CssLp, LengthValue};
use lightningcss::values::percentage::DimensionPercentage;

use super::types::LengthPercentage;
use crate::LengthCtx;

type Res<T> = Result<T, String>;

fn unit_px(v: &LengthValue, c: LengthCtx) -> Res<f32> {
    let (n, unit) = v.to_unit_value();
    let px = match unit {
        "px" => n,
        "em" => n * c.font_size,
        "rem" => n * c.root_font_size,
        "ch" => n * c.font.ch,
        "ex" => n * c.font.ex,
        "cap" => n * c.font.cap,
        "vw" | "svw" | "lvw" | "dvw" => n * c.vw / 100.0,
        "vh" | "svh" | "lvh" | "dvh" => n * c.vh / 100.0,
        "vmin" => n * c.vw.min(c.vh) / 100.0,
        "vmax" => n * c.vw.max(c.vh) / 100.0,
        "pt" => n * 4.0 / 3.0,
        "pc" => n * 16.0,
        "in" => n * 96.0,
        "cm" => n * 96.0 / 2.54,
        "mm" => n * 96.0 / 25.4,
        "q" => n * 96.0 / 101.6,
        other => return Err(format!("length unit {other} is not supported")),
    };
    Ok(px)
}

fn calc<V>(c: &Calc<V>, leaf: &dyn Fn(&V) -> Res<LengthPercentage>) -> Res<LengthPercentage> {
    match c {
        Calc::Value(v) => leaf(v),
        Calc::Number(_) => Err("a bare number inside a length calc() is not supported".into()),
        Calc::Sum(a, b) => Ok(calc(a, leaf)?.add(calc(b, leaf)?, 1.0)),
        Calc::Product(k, v) => Ok(calc(v, leaf)?.scale(*k)),
        Calc::Function(f) => math(f, leaf),
    }
}

fn px_only(lp: LengthPercentage) -> Res<f32> {
    if lp.is_px_only() { Ok(lp.px) } else { Err("min(), max() and clamp() with a percentage are not supported".into()) }
}

fn math<V>(f: &MathFunction<V>, leaf: &dyn Fn(&V) -> Res<LengthPercentage>) -> Res<LengthPercentage> {
    let fold = |items: &[Calc<V>], pick: fn(f32, f32) -> f32| -> Res<LengthPercentage> {
        let mut acc: Option<f32> = None;
        for c in items {
            let v = px_only(calc(c, leaf)?)?;
            acc = Some(acc.map_or(v, |a| pick(a, v)));
        }
        acc.map(LengthPercentage::px).ok_or_else(|| "min() or max() without arguments".to_string())
    };
    match f {
        MathFunction::Calc(c) => calc(c, leaf),
        MathFunction::Min(items) => fold(items, f32::min),
        MathFunction::Max(items) => fold(items, f32::max),
        MathFunction::Clamp(lo, mid, hi) => {
            let (lo, mid, hi) = (px_only(calc(lo, leaf)?)?, px_only(calc(mid, leaf)?)?, px_only(calc(hi, leaf)?)?);
            Ok(LengthPercentage::px(mid.max(lo).min(hi)))
        }
        MathFunction::Round(..) => Err("round() is not supported".into()),
        MathFunction::Rem(..) => Err("rem() is not supported".into()),
        MathFunction::Mod(..) => Err("mod() is not supported".into()),
        MathFunction::Abs(..) => Err("abs() is not supported".into()),
        MathFunction::Sign(..) => Err("sign() is not supported".into()),
        MathFunction::Hypot(..) => Err("hypot() is not supported".into()),
    }
}

/// A `<length-percentage>` (a `calc()` keeps its px and percent parts).
pub fn resolve_lp(v: &CssLp, c: LengthCtx) -> Res<LengthPercentage> {
    match v {
        DimensionPercentage::Dimension(d) => Ok(LengthPercentage::px(unit_px(d, c)?)),
        DimensionPercentage::Percentage(p) => Ok(LengthPercentage::percent(p.0 * 100.0)),
        DimensionPercentage::Calc(k) => calc(k, &|inner: &CssLp| resolve_lp(inner, c)),
    }
}

/// A `<length>` with no percentage allowed.
pub fn resolve_length(v: &Length, c: LengthCtx) -> Res<f32> {
    let lp = match v {
        Length::Value(d) => LengthPercentage::px(unit_px(d, c)?),
        Length::Calc(k) => calc(k, &|inner: &Length| resolve_length(inner, c).map(LengthPercentage::px))?,
    };
    if lp.is_px_only() { Ok(lp.px) } else { Err("a percentage is not allowed here".into()) }
}
