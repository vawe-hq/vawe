//! Lengths blend symbolically: a mix of units stays a `calc()` of those units and the cascade resolves it, as it resolves
//! the keyframe values themselves.

use lightningcss::values::calc::{Calc, MathFunction};
use lightningcss::values::length::{Length, LengthPercentage, LengthValue};
use lightningcss::values::percentage::{DimensionPercentage, Percentage};

pub(crate) fn lerp(a: f32, b: f32, t: f64) -> f32 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * t) as f32
}

#[derive(Clone)]
enum Term {
    Dim(LengthValue),
    Pct(f32),
}

type Terms = Vec<Term>;

fn scaled(v: &LengthValue, k: f32) -> LengthValue {
    v.clone() * k
}

fn push(out: &mut Terms, term: Term) {
    match term {
        Term::Pct(p) => match out.iter_mut().find_map(|t| if let Term::Pct(q) = t { Some(q) } else { None }) {
            Some(q) => *q += p,
            None => out.push(Term::Pct(p)),
        },
        Term::Dim(d) => {
            let (dv, unit) = d.to_unit_value();
            let same = out.iter_mut().find_map(|t| match t {
                Term::Dim(e) if e.to_unit_value().1 == unit => Some(e),
                Term::Dim(_) | Term::Pct(_) => None,
            });
            match same {
                Some(e) => {
                    let ev = e.to_unit_value().0;
                    let sum = ev + dv;
                    *e = if ev != 0.0 {
                        scaled(e, sum / ev)
                    } else if dv != 0.0 {
                        scaled(&d, sum / dv)
                    } else {
                        e.clone()
                    };
                }
                None => out.push(Term::Dim(d)),
            }
        }
    }
}

trait Linear: Sized {
    fn terms(&self, k: f32, out: &mut Terms) -> bool;
    fn from_terms(terms: Terms) -> Self;
}

fn calc_terms<V: Linear>(c: &Calc<V>, k: f32, out: &mut Terms) -> bool {
    match c {
        Calc::Value(v) => v.terms(k, out),
        Calc::Sum(a, b) => calc_terms(a, k, out) && calc_terms(b, k, out),
        Calc::Product(m, v) => calc_terms(v, k * m, out),
        Calc::Function(f) => match &**f {
            MathFunction::Calc(inner) => calc_terms(inner, k, out),
            _ => false,
        },
        Calc::Number(_) => false,
    }
}

fn is_zero(t: &Term) -> bool {
    match t {
        Term::Pct(p) => *p == 0.0,
        Term::Dim(d) => d.to_unit_value().0 == 0.0,
    }
}

/// `calc()` sums print percentages first, as the cascade reads them.
fn ordered(mut terms: Terms) -> Terms {
    if terms.iter().any(|t| !is_zero(t)) {
        terms.retain(|t| !is_zero(t));
    }
    terms.sort_by_key(|t| match t {
        Term::Pct(_) => 0,
        Term::Dim(_) => 1,
    });
    terms
}

fn sum_of<V>(mut terms: Terms, leaf: impl Fn(Term) -> V) -> Calc<V> {
    let first = terms.remove(0);
    let mut acc = Calc::Value(Box::new(leaf(first)));
    for t in terms {
        acc = Calc::Sum(Box::new(acc), Box::new(Calc::Value(Box::new(leaf(t)))));
    }
    Calc::Function(Box::new(MathFunction::Calc(acc)))
}

impl Linear for LengthPercentage {
    fn terms(&self, k: f32, out: &mut Terms) -> bool {
        match self {
            DimensionPercentage::Dimension(d) => push(out, Term::Dim(scaled(d, k))),
            DimensionPercentage::Percentage(p) => push(out, Term::Pct(p.0 * k)),
            DimensionPercentage::Calc(c) => return calc_terms(c, k, out),
        }
        true
    }

    fn from_terms(terms: Terms) -> Self {
        let leaf = |t: Term| match t {
            Term::Dim(d) => DimensionPercentage::Dimension(d),
            Term::Pct(p) => DimensionPercentage::Percentage(Percentage(p)),
        };
        let mut terms = ordered(terms);
        if terms.len() == 1 {
            return leaf(terms.remove(0));
        }
        DimensionPercentage::Calc(Box::new(sum_of(terms, leaf)))
    }
}

impl Linear for Length {
    fn terms(&self, k: f32, out: &mut Terms) -> bool {
        match self {
            Length::Value(d) => push(out, Term::Dim(scaled(d, k))),
            Length::Calc(c) => return calc_terms(c, k, out),
        }
        true
    }

    fn from_terms(terms: Terms) -> Self {
        let mut terms = ordered(terms);
        let leaf = |t: Term| match t {
            Term::Dim(d) => Length::Value(d),
            Term::Pct(_) => Length::Value(LengthValue::Px(0.0)),
        };
        if terms.len() == 1 {
            return leaf(terms.remove(0));
        }
        Length::Calc(Box::new(sum_of(terms, leaf)))
    }
}

fn blend<L: Linear>(a: &L, b: &L, t: f64) -> Option<L> {
    let mut out = Terms::new();
    if !a.terms((1.0 - t) as f32, &mut out) || !b.terms(t as f32, &mut out) {
        return None;
    }
    Some(L::from_terms(out))
}

pub(crate) fn lerp_lp(a: &LengthPercentage, b: &LengthPercentage, t: f64) -> Option<LengthPercentage> {
    blend(a, b, t)
}

pub(crate) fn lerp_len(a: &Length, b: &Length, t: f64) -> Option<Length> {
    blend(a, b, t)
}

pub(crate) fn zero_lp() -> LengthPercentage {
    DimensionPercentage::Dimension(LengthValue::Px(0.0))
}

pub(crate) fn zero_len() -> Length {
    Length::Value(LengthValue::Px(0.0))
}

/// Pixels of a length that needs no font or viewport, for the matrix path of transforms.
pub(crate) fn px_of(l: &LengthPercentage) -> Option<f32> {
    match l {
        DimensionPercentage::Dimension(d) => d.to_px(),
        DimensionPercentage::Percentage(_) | DimensionPercentage::Calc(_) => None,
    }
}
