//! The typed style contract: lightningcss parses every declaration into a typed longhand, the cascade applies them onto a
//! `ComputedStyle` whose fields are typed, and a declaration that does not map is recorded as `Unsupported`.
//! See `crates/ve-style/API.md`.

mod alias;
mod cascade;
mod convert;
mod hints;
mod length;
mod noop;
mod registry;
mod serialize;
mod types;
mod unsupported;

pub use alias::unalias;
pub use cascade::{Animated, Measure, StyleEngine, StyleMap, parse_declaration, wide_longhands};
pub use convert::{font_stretch_percent, font_variations, polygon_points, resolve_css_color, resolve_position};
pub use hints::svg_transform;
pub use length::{resolve_length, resolve_lp};
pub use registry::{ComputedStyle, Consumer, INERT, Longhand};
pub use serialize::{origin_text, rgba_text, transform_text};
pub use types::*;
pub use unsupported::Unsupported;

/// lightningcss types that appear in the API (structured values that stay in lightningcss form).
pub mod css {
    pub use lightningcss::properties::Property;
    pub use lightningcss::properties::masking::ClipPath;
    pub use lightningcss::values::easing::EasingFunction;
    pub use lightningcss::values::image::Image;
}

#[cfg(test)]
mod tests;
