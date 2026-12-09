//! Web Animations and CSS @keyframes timing model. The timeline is a pure function of the seek time:
//! `seek(ms)` then `sample()` always give the same values, whatever was sought before.
//!
//! Keyframe values are parsed once by lightningcss into typed properties and blend by their type (`value.rs`). A sample is
//! an `AnimatedValue` that holds the typed property for the style system to apply; `value.css()` prints it for script reads.
//! The caller feeds `var()` values and underlying values through `SampleContext`.

mod animation;
mod color;
pub mod css;
mod easing;
mod effect;
mod length;
mod shape;
mod timing;
mod transform;
pub mod value;

#[cfg(test)]
mod wpt;

pub use animation::{AnimatedValue, Animation, AnimationId, AnimationSource, AnimationTimeline, PlayState};
pub use css::{CssAnimationSpec, expand_animation_shorthand, parse_declarations, parse_keyframes_body, specs_from_longhands};
pub use easing::{Easing, Jump};
pub use effect::{Effect, Keyframe, KeyframeInput, NoContext, SampleContext, normalize_keyframes, substitute_vars};
pub use timing::{ComputedTiming, Direction, FillMode, Phase, Timing};
pub use value::{AnimValue, CurrentColor, camel_to_kebab, interpolate};
