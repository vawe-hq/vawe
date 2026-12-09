//! Web Animations and CSS @keyframes timing model. The timeline is a pure function of the seek time:
//! `seek(ms)` then `sample()` always give the same values, whatever was sought before.
//!
//! Values are typed here (`AnimValue`) and keyed by CSS property name, so the crate does not depend on the
//! style crate: the caller feeds `var()` values and underlying values through `SampleContext` and gets
//! `AnimatedValue`s whose `value.css()` the style system can parse back.

mod animation;
pub mod css;
mod easing;
mod effect;
mod timing;
pub mod value;

#[cfg(test)]
mod wpt;

pub use animation::{AnimatedValue, Animation, AnimationId, AnimationSource, AnimationTimeline, PlayState};
pub use css::{CssAnimationSpec, expand_animation_shorthand, parse_declarations, parse_keyframes_body, specs_from_longhands};
pub use easing::{Easing, Jump};
pub use effect::{Effect, Keyframe, KeyframeInput, NoContext, SampleContext, normalize_keyframes, substitute_vars};
pub use timing::{ComputedTiming, Direction, FillMode, Phase, Timing};
pub use value::{AnimValue, Calc, Color, camel_to_kebab, fmt_num, interpolate, parse_value};
