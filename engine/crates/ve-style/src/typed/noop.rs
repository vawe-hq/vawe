//! Properties the engine does not draw. A value equal to the property's initial value changes nothing, so it passes; every other
//! value is `Unsupported`. The comparison is on the typed lightningcss value.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::HashMap;
use std::sync::LazyLock;

use lightningcss::properties::Property as P;
use lightningcss::properties::list::ListStyleType;
use lightningcss::properties::masking::MaskType;
use lightningcss::properties::transform::TransformBox;
use lightningcss::values::image::Image;

use super::registry::{INERT, Longhand};

type Res<T> = Result<T, String>;

/// Per property, its computed text undeclared and the values that leave it so. engine/scripts/css-values.mjs writes it from Chrome's answers.
const INITIAL: &str = include_str!("initial.tsv");

/// Not in the registry, but the undeclared value still does something: it resets a drawn longhand, it beats an svg attribute
/// of the same name, or Chrome's own stylesheet sets another one.
const NOT_IDLE: &[&str] = &["font-variant", "grid", "grid-template", "cx", "cy", "r", "rx", "ry", "x", "y", "d", "border-spacing", "border-collapse", "appearance", "-webkit-appearance", "line-clamp", "-webkit-line-clamp"];

/// Whether `name` is, or sets, a longhand the engine holds.
fn drawn(name: &str) -> bool {
    super::cascade::wide_longhands(name).iter().any(|l| Longhand::from_name(l).is_some())
}

static IDLE: LazyLock<HashMap<&str, Vec<&str>>> = LazyLock::new(|| {
    INITIAL
        .lines()
        .filter_map(|line| {
            let mut words = line.split('\t');
            let name = words.next()?;
            words.next()?;
            (!NOT_IDLE.contains(&name) && !drawn(name)).then(|| (name, words.collect()))
        })
        .collect()
});

static UNDECLARED: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| INITIAL.lines().filter_map(|line| line.split_once('\t')).map(|(name, rest)| (name, rest.split('\t').next().unwrap_or_default())).collect());

/// The computed text of an undrawn property, which can only hold what it holds undeclared, with `currentcolor` for the text color.
pub(crate) fn undeclared(name: &str) -> Option<&'static str> {
    if drawn(name) || INERT.contains(&name) { None } else { UNDECLARED.get(name).copied() }
}

/// Whether the engine does not draw `name` and `value` leaves it as it is undeclared.
pub(crate) fn changes_nothing(name: &str, value: &str) -> bool {
    IDLE.get(name).is_some_and(|values| {
        let value = value.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase();
        values.contains(&value.as_str())
    })
}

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
        _ => return None,
    })
}

/// Every property name `check` or `extra` accepts at its initial value: `inherit`, `initial` and `unset` of these change nothing.
pub(crate) const NAMES: &[&str] = &[
    "mask-type",
    "transform-box", "list-style-type", "list-style-image", "list-style-position", "font-optical-sizing", "text-underline-position",
];

/// `font-optical-sizing` and `text-underline-position`: lightningcss has no type for them. Only `auto` passes.
pub(crate) fn untyped(name: &str, value: &str) -> Res<()> {
    only(name, value == "auto", "other than auto")
}
