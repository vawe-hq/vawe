//! Animated custom properties. A registered one (`@property`) blends by its syntax; any other flips halfway.

use crate::color::lerp_color;
use crate::easing::Easing;
use crate::effect::{Spot, spot, substitute_vars};
use crate::length::{lerp, lerp_len, lerp_lp};
use lightningcss::values::angle::Angle;
use lightningcss::values::percentage::Percentage;
use lightningcss::values::time::Time;
use std::sync::Arc;
use ve_style::registered::{ParsedComponent as C, RegisteredProperty, component_text};

#[derive(Clone, Debug)]
pub(crate) struct CustomTrack {
    pub(crate) name: String,
    pub(crate) frames: Vec<(f64, String, Easing)>,
}

/// What a track reads from the page: the values are those without animations.
pub(crate) struct CustomPage<'a> {
    pub(crate) value: &'a dyn Fn(&str) -> Option<String>,
    pub(crate) registered: Option<Arc<RegisteredProperty>>,
}

impl CustomTrack {
    /// `None`: the property has no value now, or one that cannot be drawn, which is recorded.
    pub(crate) fn sample(&self, progress: f64, default_easing: &Easing, page: &CustomPage) -> Option<String> {
        let mut points: Vec<(f64, Option<String>, &Easing)> = Vec::with_capacity(self.frames.len() + 2);
        if self.frames.first()?.0 > 0.0 {
            points.push((0.0, (page.value)(&self.name), default_easing));
        }
        for (offset, text, easing) in &self.frames {
            points.push((*offset, Some(substitute_vars(text, page.value)), easing));
        }
        if self.frames.last()?.0 < 1.0 {
            points.push((1.0, (page.value)(&self.name), default_easing));
        }
        match spot(&points, progress) {
            Spot::At(i) => self.computed(points[i].1.as_deref()?, page),
            Spot::Between(i, j, t) => self.between(points[i].1.as_deref(), points[j].1.as_deref(), t, page),
        }
    }

    fn computed(&self, text: &str, page: &CustomPage) -> Option<String> {
        match &page.registered {
            Some(r) => self.parsed(r, text).and_then(|v| component_text(&v)),
            None => Some(text.to_string()),
        }
    }

    fn parsed(&self, r: &RegisteredProperty, text: &str) -> Option<C<'static>> {
        let value = r.parse(text);
        if value.is_none() {
            ve_dom::diag::unsupported(&self.name, text, "the keyframe value does not match the syntax of the @property rule");
        }
        value
    }

    fn between(&self, a: Option<&str>, b: Option<&str>, t: f64, page: &CustomPage) -> Option<String> {
        if let (Some(r), Some(a), Some(b)) = (&page.registered, a, b) {
            let (from, to) = (self.parsed(r, a)?, self.parsed(r, b)?);
            if matches!(from, C::TransformFunction(_) | C::TransformList(_) | C::Resolution(_)) {
                ve_dom::diag::unsupported(&self.name, a, "a custom property of this syntax cannot be animated yet");
            }
            if let Some(v) = blend(&from, &to, t) {
                return component_text(&v);
            }
            if interpolable(&from, &to) {
                ve_dom::diag::unsupported(&self.name, &format!("{a} to {b}"), "these two values cannot be blended yet");
            }
        }
        self.computed(if t < 0.5 { a? } else { b? }, page)
    }
}

/// Values that Chrome blends; any other pair flips halfway.
fn interpolable(a: &C, b: &C) -> bool {
    match (a, b) {
        (C::Repeated { components: a, .. }, C::Repeated { components: b, .. }) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| interpolable(a, b)),
        (C::Length(_), C::Length(_)) | (C::LengthPercentage(_), C::LengthPercentage(_)) | (C::Color(_), C::Color(_)) => true,
        _ => false,
    }
}

fn blend(a: &C<'static>, b: &C<'static>, t: f64) -> Option<C<'static>> {
    Some(match (a, b) {
        (C::Number(a), C::Number(b)) => C::Number(lerp(*a, *b, t)),
        (C::Integer(a), C::Integer(b)) => C::Integer((f64::from(*a) + (f64::from(*b) - f64::from(*a)) * t + 0.5).floor() as i32),
        (C::Percentage(a), C::Percentage(b)) => C::Percentage(Percentage(lerp(a.0, b.0, t))),
        (C::Length(a), C::Length(b)) => C::Length(lerp_len(a, b, t)?),
        (C::LengthPercentage(a), C::LengthPercentage(b)) => C::LengthPercentage(lerp_lp(a, b, t)?),
        (C::Angle(a), C::Angle(b)) => C::Angle(Angle::Deg(lerp(a.to_degrees(), b.to_degrees(), t))),
        (C::Time(a), C::Time(b)) => C::Time(Time::Milliseconds(lerp(a.to_ms(), b.to_ms(), t))),
        (C::Color(a), C::Color(b)) => C::Color(lerp_color(a, b, t, &|| None)?),
        (C::Repeated { components: a, multiplier }, C::Repeated { components: b, multiplier: other }) if a.len() == b.len() && multiplier == other => {
            C::Repeated { components: a.iter().zip(b).map(|(a, b)| blend(a, b, t)).collect::<Option<_>>()?, multiplier: multiplier.clone() }
        }
        _ => return None,
    })
}
