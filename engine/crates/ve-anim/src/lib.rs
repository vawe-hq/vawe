//! Web Animations and CSS @keyframes timing model. The timeline is a pure function of the seek time:
//! `seek(ms)` then `sample()` always give the same values, whatever was sought before.

mod easing;

pub use easing::Easing;

use std::collections::HashMap;
use ve_dom::NodeId;
use ve_style::{Length, Property, Rgba, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnimationId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillMode {
    None,
    Forwards,
    Backwards,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub delay_ms: f64,
    pub duration_ms: f64,
    pub end_delay_ms: f64,
    pub iterations: f64,
    pub direction: Direction,
    pub fill: FillMode,
    pub easing: Easing,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            delay_ms: 0.0,
            duration_ms: 0.0,
            end_delay_ms: 0.0,
            iterations: 1.0,
            direction: Direction::Normal,
            fill: FillMode::None,
            easing: Easing::Linear,
        }
    }
}

impl Timing {
    /// Eased progress in `0..=1` (overshoot allowed) of the current iteration at animation-local time `local_ms`
    /// (time since the animation started, before the delay). `None` when the animation has no effect then.
    pub fn progress_at(&self, local_ms: f64) -> Option<f64> {
        let active = local_ms - self.delay_ms;
        let active_duration = self.duration_ms * self.iterations;
        let before = active < 0.0;
        let after = active >= active_duration;
        if before && !matches!(self.fill, FillMode::Backwards | FillMode::Both) {
            return None;
        }
        if after && !matches!(self.fill, FillMode::Forwards | FillMode::Both) {
            return None;
        }
        let active = active.clamp(0.0, active_duration);
        if self.duration_ms <= 0.0 {
            return Some(self.easing.apply(if before { 0.0 } else { 1.0 }));
        }
        let mut iteration = (active / self.duration_ms).floor();
        let mut within = active / self.duration_ms - iteration;
        if after && within == 0.0 && active_duration > 0.0 {
            iteration -= 1.0;
            within = 1.0;
        }
        let reversed = match self.direction {
            Direction::Normal => false,
            Direction::Reverse => true,
            Direction::Alternate => iteration % 2.0 == 1.0,
            Direction::AlternateReverse => iteration % 2.0 == 0.0,
        };
        let p = if reversed { 1.0 - within } else { within };
        Some(self.easing.apply(p))
    }
}

#[derive(Clone, Debug)]
pub struct Keyframe {
    pub offset: f64,
    pub easing: Option<Easing>,
    pub values: Vec<(Property, Value)>,
}

#[derive(Clone, Debug)]
pub enum AnimationSource {
    Waapi,
    CssKeyframes { name: String },
}

#[derive(Clone, Debug)]
pub struct Animation {
    pub target: NodeId,
    pub source: AnimationSource,
    pub keyframes: Vec<Keyframe>,
    pub timing: Timing,
    /// Film time at which the animation started (ms).
    pub start_ms: f64,
}

/// One sampled property value for a node at the current seek time.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedValue {
    pub node: NodeId,
    pub property: Property,
    pub value: Value,
}

#[derive(Clone, Debug, Default)]
pub struct AnimationTimeline {
    animations: Vec<Animation>,
    css_keyframes: HashMap<String, Vec<Keyframe>>,
    now_ms: f64,
}

impl AnimationTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seek(&mut self, ms: f64) {
        self.now_ms = ms;
    }

    pub fn current_time(&self) -> f64 {
        self.now_ms
    }

    /// Adds an animation that starts at the current time (what `el.animate()` does).
    pub fn add(&mut self, mut animation: Animation) -> AnimationId {
        animation.start_ms = self.now_ms;
        self.animations.push(animation);
        AnimationId((self.animations.len() - 1) as u32)
    }

    pub fn register_css_keyframes(&mut self, name: &str, frames: Vec<Keyframe>) {
        self.css_keyframes.insert(name.to_string(), frames);
    }

    pub fn start_css_animation(&mut self, target: NodeId, name: &str, timing: Timing) -> Option<AnimationId> {
        let keyframes = self.css_keyframes.get(name)?.clone();
        let source = AnimationSource::CssKeyframes { name: name.to_string() };
        Some(self.add(Animation { target, source, keyframes, timing, start_ms: 0.0 }))
    }

    /// `element.getAnimations()`.
    pub fn animations_of(&self, node: NodeId) -> Vec<AnimationId> {
        (0..self.animations.len() as u32).map(AnimationId).filter(|id| self.animations[id.0 as usize].target == node).collect()
    }

    pub fn get(&self, id: AnimationId) -> Option<&Animation> {
        self.animations.get(id.0 as usize)
    }

    /// Values of every animated property at the current time; a later animation overrides an earlier one.
    pub fn sample(&self) -> Vec<AnimatedValue> {
        let mut out: Vec<AnimatedValue> = Vec::new();
        for a in &self.animations {
            let Some(p) = a.timing.progress_at(self.now_ms - a.start_ms) else { continue };
            for (property, value) in sample_keyframes(&a.keyframes, p) {
                match out.iter_mut().find(|v| v.node == a.target && v.property == property) {
                    Some(slot) => slot.value = value,
                    None => out.push(AnimatedValue { node: a.target, property, value }),
                }
            }
        }
        out
    }
}

fn sample_keyframes(frames: &[Keyframe], p: f64) -> Vec<(Property, Value)> {
    let mut props: Vec<Property> = Vec::new();
    for f in frames {
        for (prop, _) in &f.values {
            if !props.contains(prop) {
                props.push(*prop);
            }
        }
    }
    let mut out = Vec::new();
    for prop in props {
        let with: Vec<(&Keyframe, &Value)> = frames.iter().filter_map(|f| f.values.iter().find(|(q, _)| *q == prop).map(|(_, v)| (f, v))).collect();
        let Some(&(first, first_v)) = with.first() else { continue };
        let &(last, last_v) = with.last().unwrap();
        let value = if p <= first.offset {
            first_v.clone()
        } else if p >= last.offset {
            last_v.clone()
        } else {
            let i = with.windows(2).position(|w| p >= w[0].0.offset && p <= w[1].0.offset).unwrap_or(0);
            let (a, av) = with[i];
            let (b, bv) = with[i + 1];
            let span = (b.offset - a.offset).max(f64::EPSILON);
            let local = a.easing.map_or((p - a.offset) / span, |e| e.apply((p - a.offset) / span));
            interpolate(av, bv, local)
        };
        out.push((prop, value));
    }
    out
}

pub fn interpolate(a: &Value, b: &Value, t: f64) -> Value {
    let lerp = |x: f32, y: f32| x + (y - x) * t as f32;
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => Value::Number(lerp(*x, *y)),
        (Value::Length(Length::Px(x)), Value::Length(Length::Px(y))) => Value::Length(Length::Px(lerp(*x, *y))),
        (Value::Length(Length::Percent(x)), Value::Length(Length::Percent(y))) => Value::Length(Length::Percent(lerp(*x, *y))),
        (Value::Color(x), Value::Color(y)) => {
            let ch = |p: u8, q: u8| lerp(p as f32, q as f32).round().clamp(0.0, 255.0) as u8;
            Value::Color(Rgba::new(ch(x.r, y.r), ch(x.g, y.g), ch(x.b, y.b), ch(x.a, y.a)))
        }
        _ => {
            if t < 0.5 {
                a.clone()
            } else {
                b.clone()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fade() -> Animation {
        Animation {
            target: NodeId(1),
            source: AnimationSource::Waapi,
            keyframes: vec![
                Keyframe { offset: 0.0, easing: None, values: vec![(Property::Opacity, Value::Number(0.0))] },
                Keyframe { offset: 1.0, easing: None, values: vec![(Property::Opacity, Value::Number(1.0))] },
            ],
            timing: Timing { duration_ms: 1000.0, fill: FillMode::Both, ..Timing::default() },
            start_ms: 0.0,
        }
    }

    #[test]
    fn seek_is_pure() {
        let mut tl = AnimationTimeline::new();
        tl.add(fade());
        tl.seek(500.0);
        let a = tl.sample();
        tl.seek(900.0);
        tl.seek(500.0);
        assert_eq!(a, tl.sample());
        assert_eq!(a[0].value, Value::Number(0.5));
    }

    #[test]
    fn fill_holds_end() {
        let mut tl = AnimationTimeline::new();
        tl.add(fade());
        tl.seek(5000.0);
        assert_eq!(tl.sample()[0].value, Value::Number(1.0));
    }
}
