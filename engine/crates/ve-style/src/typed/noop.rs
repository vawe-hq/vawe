//! Properties the engine does not draw. A value equal to the property's initial value changes nothing, so it passes; every other
//! value is `Unsupported`. The comparison is on the typed lightningcss value.
#![deny(clippy::wildcard_enum_match_arm)]

use lightningcss::properties::Property as P;
use lightningcss::properties::font::{FontStretch, FontStretchKeyword};
use lightningcss::properties::list::ListStyleType;
use lightningcss::properties::masking::{GeometryBox, MaskClip, MaskComposite, MaskType};
use lightningcss::properties::svg::StrokeDasharray;
use lightningcss::properties::text::Spacing;
use lightningcss::properties::transform::TransformBox;
use lightningcss::traits::Zero;
use lightningcss::values::image::Image;
use lightningcss::values::percentage::Percentage;
use lightningcss::values::shape::FillRule;

type Res<T> = Result<T, String>;

fn origin_zero<S: lightningcss::traits::ToCss>(c: &lightningcss::values::position::PositionComponent<S>) -> bool {
    super::convert::origin_component(c, crate::LengthCtx::default()) == Ok(super::types::LengthPercentage::ZERO)
}

fn initial<T: PartialEq + Default>(name: &str, v: &T) -> Res<()> {
    if *v == T::default() { Ok(()) } else { Err(format!("{name} is not supported (only its initial value)")) }
}

fn all_initial<T: PartialEq + Default>(name: &str, v: &[T]) -> Res<()> {
    v.iter().try_for_each(|i| initial(name, i))
}

fn only(name: &str, ok: bool, what: &str) -> Res<()> {
    if ok { Ok(()) } else { Err(format!("{name} {what} is not supported")) }
}

/// `None`: `p` is not one of the properties of this module.
#[allow(clippy::wildcard_enum_match_arm, reason = "the match is over lightningcss's property enum; the fallback arm says the property is not in this table")]
pub(crate) fn check(p: &P<'static>) -> Option<Res<()>> {
    Some(match p {
        P::MaskImage(v, _) => only("mask-image", v.iter().all(|i| matches!(i, Image::None)), "other than none"),
        P::MaskMode(v) => all_initial("mask-mode", v),
        P::MaskRepeat(v, _) => all_initial("mask-repeat", v),
        P::MaskPosition(v, _) => only("mask-position", v.iter().all(|p| origin_zero(&p.x) && origin_zero(&p.y)), "other than 0% 0%"),
        P::MaskClip(v, _) => only("mask-clip", v.iter().all(|c| *c == MaskClip::GeometryBox(GeometryBox::BorderBox)), "other than border-box"),
        P::MaskOrigin(v, _) => only("mask-origin", v.iter().all(|c| *c == GeometryBox::BorderBox), "other than border-box"),
        P::MaskSize(v, _) => all_initial("mask-size", v),
        P::MaskComposite(v) => only("mask-composite", v.iter().all(|c| *c == MaskComposite::Add), "other than add"),
        P::MaskType(v) => only("mask-type", *v == MaskType::Luminance, "other than luminance"),
        P::TransformBox(v) => only("transform-box", *v == TransformBox::ViewBox, "other than view-box"),
        P::ListStyleType(v) => only("list-style-type", matches!(v, ListStyleType::None), "with a marker (the engine draws none)"),
        P::ListStyleImage(v) => only("list-style-image", matches!(v, Image::None), "other than none"),
        P::ListStylePosition(_) => Ok(()),
        P::FillRule(v) => only("fill-rule", *v == FillRule::Nonzero, "other than nonzero"),
        P::FillOpacity(v) => only("fill-opacity", v.0 == 1.0, "other than 1"),
        P::StrokeOpacity(v) => only("stroke-opacity", v.0 == 1.0, "other than 1"),
        P::StrokeMiterlimit(v) => only("stroke-miterlimit", *v == 4.0, "other than 4"),
        P::FontStretch(v) => only("font-stretch", *v == FontStretch::Keyword(FontStretchKeyword::Normal) || *v == FontStretch::Percentage(Percentage(1.0)), "other than normal"),
        P::WordSpacing(v) => only("word-spacing", *v == Spacing::Normal, "other than normal"),
        P::VerticalAlign(v) => only("vertical-align", *v == lightningcss::properties::font::VerticalAlign::Keyword(lightningcss::properties::font::VerticalAlignKeyword::Baseline), "other than baseline"),
        P::StrokeDasharray(v) => only("stroke-dasharray", *v == StrokeDasharray::None, "other than none"),
        P::StrokeDashoffset(v) => only("stroke-dashoffset", v.is_zero(), "other than 0"),
        P::TextDecorationLine(v, _) => only("text-decoration-line", v.is_empty(), "other than none"),
        P::TextDecorationStyle(..) | P::TextDecorationColor(..) | P::TextDecorationSkipInk(..) | P::TextDecorationThickness(_) => Ok(()),
        _ => return None,
    })
}

/// Every property name `check` or `extra` accepts at its initial value: `inherit`, `initial` and `unset` of these change nothing.
pub(crate) const NAMES: &[&str] = &[
    "mask-image", "mask-mode", "mask-repeat", "mask-position", "mask-clip", "mask-origin", "mask-size", "mask-composite", "mask-type",
    "-webkit-mask-image", "-webkit-mask-repeat", "-webkit-mask-position", "-webkit-mask-clip", "-webkit-mask-origin", "-webkit-mask-size",
    "transform-box", "list-style-type", "list-style-image", "list-style-position", "fill-rule", "fill-opacity", "stroke-opacity",
    "stroke-miterlimit", "font-stretch", "word-spacing", "vertical-align", "stroke-dasharray", "stroke-dashoffset",
    "text-decoration-line", "text-decoration-style", "text-decoration-color", "text-decoration-skip-ink", "text-decoration-thickness",
    "font-optical-sizing", "font-feature-settings",
];

/// `font-optical-sizing` and `font-feature-settings`: lightningcss has no type for them. Only the initial keyword passes.
pub(crate) fn untyped(name: &str, value: &str) -> Res<()> {
    let initial = if name == "font-optical-sizing" { "auto" } else { "normal" };
    only(name, value == initial, &format!("other than {initial}"))
}
