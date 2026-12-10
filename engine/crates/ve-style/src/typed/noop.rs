//! Properties the engine does not draw. A value equal to the property's initial value changes nothing, so it passes; every other
//! value is `Unsupported`. The comparison is on the typed lightningcss value.
#![deny(clippy::wildcard_enum_match_arm)]

use lightningcss::properties::Property as P;
use lightningcss::properties::list::ListStyleType;
use lightningcss::properties::masking::MaskType;
use lightningcss::properties::transform::TransformBox;
use lightningcss::values::image::Image;
use lightningcss::values::shape::FillRule;

type Res<T> = Result<T, String>;

fn only(name: &str, ok: bool, what: &str) -> Res<()> {
    if ok { Ok(()) } else { Err(format!("{name} {what} is not supported")) }
}

/// `None`: `p` is not one of the properties of this module.
#[allow(clippy::wildcard_enum_match_arm, reason = "the match is over lightningcss's property enum; the fallback arm says the property is not in this table")]
pub(crate) fn check(p: &P<'static>) -> Option<Res<()>> {
    Some(match p {
        P::MaskType(v) => only("mask-type", *v == MaskType::Luminance, "other than luminance"),
        P::TransformBox(v) => only("transform-box", *v == TransformBox::ViewBox, "other than view-box"),
        P::ListStyleType(v) => only("list-style-type", matches!(v, ListStyleType::None), "with a marker (the engine draws none)"),
        P::ListStyleImage(v) => only("list-style-image", matches!(v, Image::None), "other than none"),
        P::ListStylePosition(_) => Ok(()),
        P::FillRule(v) => only("fill-rule", *v == FillRule::Nonzero, "other than nonzero"),
        P::FillOpacity(v) => only("fill-opacity", v.0 == 1.0, "other than 1"),
        P::StrokeOpacity(v) => only("stroke-opacity", v.0 == 1.0, "other than 1"),
        P::StrokeMiterlimit(v) => only("stroke-miterlimit", *v == 4.0, "other than 4"),
        _ => return None,
    })
}

/// Every property name `check` or `extra` accepts at its initial value: `inherit`, `initial` and `unset` of these change nothing.
pub(crate) const NAMES: &[&str] = &[
    "mask-type",
    "transform-box", "list-style-type", "list-style-image", "list-style-position", "fill-rule", "fill-opacity", "stroke-opacity",
    "stroke-miterlimit", "font-optical-sizing", "font-feature-settings", "text-underline-position",
];

/// `font-optical-sizing`, `font-feature-settings` and `text-underline-position`: lightningcss has no type for them. Only the initial keyword passes.
pub(crate) fn untyped(name: &str, value: &str) -> Res<()> {
    let initial = if name == "font-feature-settings" { "normal" } else { "auto" };
    only(name, value == initial, &format!("other than {initial}"))
}
