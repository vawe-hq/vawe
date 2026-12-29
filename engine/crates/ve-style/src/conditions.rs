//! Whether an `@media` or `@supports` block applies to a film page. `None`: the engine cannot tell.

use lightningcss::media_query::{
    MediaCondition, MediaFeature, MediaFeatureComparison as Cmp, MediaFeatureId as Id, MediaFeatureName, MediaFeatureValue as Value, MediaList, MediaQuery,
    MediaType, Operator, Qualifier, QueryFeature,
};
use lightningcss::properties::{Property, PropertyId};
use lightningcss::rules::supports::SupportsCondition;
use lightningcss::values::length::{Length, LengthValue};
use lightningcss::vendor_prefix::VendorPrefix;

use crate::selector::SelectorList;
use crate::sheet::parse_opts;
use crate::typed::StyleEngine;

/// The initial font size, which `em` and `rem` take in a media query.
const INITIAL_FONT_SIZE: f32 = 16.0;

fn all(parts: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let mut known = Some(true);
    for p in parts {
        match p {
            Some(false) => return Some(false),
            None => known = None,
            Some(true) => {}
        }
    }
    known
}

fn any(parts: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    all(parts.map(|p| p.map(|b| !b))).map(|b| !b)
}

pub(crate) fn media(list: &MediaList, viewport: (f32, f32)) -> Option<bool> {
    if list.media_queries.is_empty() {
        return Some(true);
    }
    any(list.media_queries.iter().map(|q| media_query(q, viewport)))
}

fn media_query(q: &MediaQuery, viewport: (f32, f32)) -> Option<bool> {
    let screen = Some(matches!(q.media_type, MediaType::All | MediaType::Screen));
    let holds = all([screen, q.condition.as_ref().map_or(Some(true), |c| media_condition(c, viewport))].into_iter());
    if q.qualifier == Some(Qualifier::Not) { holds.map(|b| !b) } else { holds }
}

fn media_condition(c: &MediaCondition, viewport: (f32, f32)) -> Option<bool> {
    match c {
        MediaCondition::Feature(f) => media_feature(f, viewport),
        MediaCondition::Not(c) => media_condition(c, viewport).map(|b| !b),
        MediaCondition::Operation { operator: Operator::And, conditions } => all(conditions.iter().map(|c| media_condition(c, viewport))),
        MediaCondition::Operation { operator: Operator::Or, conditions } => any(conditions.iter().map(|c| media_condition(c, viewport))),
        MediaCondition::Unknown(_) => None,
    }
}

fn media_feature(f: &MediaFeature, viewport: (f32, f32)) -> Option<bool> {
    let standard = |name: &MediaFeatureName<Id>| match name {
        MediaFeatureName::Standard(id) => Some(*id),
        _ => None,
    };
    match f {
        QueryFeature::Plain { name, value: Value::Ident(word) } => Some(keyword(&standard(name)?, viewport)? == word.0.as_ref()),
        QueryFeature::Plain { name, value } => compare(size(&standard(name)?, viewport)?, &Cmp::Equal, number(value)?),
        QueryFeature::Boolean { name } => {
            let id = standard(name)?;
            size(&id, viewport).map(|n| n != 0.0).or_else(|| keyword(&id, viewport).map(|word| !matches!(word, "none" | "no-preference")))
        }
        QueryFeature::Range { name, operator, value } => compare(size(&standard(name)?, viewport)?, operator, number(value)?),
        QueryFeature::Interval { name, start, start_operator, end, end_operator } => {
            let n = size(&standard(name)?, viewport)?;
            all([compare(number(start)?, start_operator, n), compare(n, end_operator, number(end)?)].into_iter())
        }
    }
}

fn compare(a: f32, op: &Cmp, b: f32) -> Option<bool> {
    Some(match op {
        Cmp::Equal => (a - b).abs() < 1e-4,
        Cmp::GreaterThan => a > b,
        Cmp::GreaterThanEqual => a >= b,
        Cmp::LessThan => a < b,
        Cmp::LessThanEqual => a <= b,
    })
}

fn size(id: &Id, (width, height): (f32, f32)) -> Option<f32> {
    match id {
        Id::Width => Some(width),
        Id::Height => Some(height),
        Id::AspectRatio => Some(width / height),
        _ => None,
    }
}

/// The answers of the Chrome that draws a film. `prefers-color-scheme` has none: it follows the setting of the computer.
fn keyword(id: &Id, (width, height): (f32, f32)) -> Option<&'static str> {
    match id {
        Id::Orientation => Some(if height >= width { "portrait" } else { "landscape" }),
        Id::PrefersReducedMotion | Id::PrefersReducedTransparency | Id::PrefersContrast => Some("no-preference"),
        Id::Hover | Id::AnyHover => Some("hover"),
        Id::Pointer | Id::AnyPointer => Some("fine"),
        Id::ForcedColors => Some("none"),
        Id::Scripting => Some("enabled"),
        Id::Update => Some("fast"),
        _ => None,
    }
}

fn number(v: &Value) -> Option<f32> {
    match v {
        Value::Length(Length::Value(LengthValue::Em(n) | LengthValue::Rem(n))) => Some(n * INITIAL_FONT_SIZE),
        Value::Length(l) => l.to_px(),
        Value::Ratio(r) => Some(r.0 / r.1),
        Value::Number(n) => Some(*n),
        Value::Integer(n) => Some(*n as f32),
        _ => None,
    }
}

pub(crate) fn supports(c: &SupportsCondition) -> Option<bool> {
    match c {
        SupportsCondition::Not(c) => supports(c).map(|b| !b),
        SupportsCondition::And(parts) => all(parts.iter().map(supports)),
        SupportsCondition::Or(parts) => any(parts.iter().map(supports)),
        SupportsCondition::Declaration { property_id, value } => declaration(property_id, value),
        SupportsCondition::Selector(text) => SelectorList::parse(text).is_ok().then_some(true),
        SupportsCondition::Unknown(_) => None,
    }
}

/// A declaration that the engine draws is supported. One it cannot draw is `None` when Chrome may know it.
fn declaration(id: &PropertyId, value: &str) -> Option<bool> {
    let name = id.name();
    if name.starts_with("--") {
        return Some(true);
    }
    let other_browser = VendorPrefix::Moz | VendorPrefix::Ms | VendorPrefix::O;
    if id.prefix().intersects(other_browser) || ["-moz-", "-ms-", "-o-"].iter().any(|p| name.starts_with(p)) {
        return Some(false);
    }
    if StyleEngine::default().draws(name, value) {
        return Some(true);
    }
    let known = !matches!(id, PropertyId::Custom(_));
    let valid = matches!(Property::parse_string(id.clone(), value, parse_opts()), Ok(p) if !matches!(p, Property::Unparsed(_) | Property::Custom(_)));
    (known && !valid).then_some(false)
}

#[cfg(test)]
mod tests {
    use lightningcss::rules::CssRule;
    use lightningcss::stylesheet::StyleSheet;

    use super::*;

    const WIDE: (f32, f32) = (1920.0, 1080.0);
    const TALL: (f32, f32) = (1080.0, 1920.0);

    fn at_media(query: &str, viewport: (f32, f32)) -> Option<bool> {
        let css = format!("@media {query} {{ a {{ color: red }} }}");
        match &StyleSheet::parse(&css, parse_opts()).unwrap().rules.0[0] {
            CssRule::Media(m) => media(&m.query, viewport),
            other => panic!("{other:?}"),
        }
    }

    fn at_supports(condition: &str) -> Option<bool> {
        let css = format!("@supports {condition} {{ a {{ color: red }} }}");
        match &StyleSheet::parse(&css, parse_opts()).unwrap().rules.0[0] {
            CssRule::Supports(s) => supports(&s.condition),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn media_queries_read_the_page_size() {
        for (query, wide, tall) in [
            ("screen", true, true),
            ("print", false, false),
            ("not print", true, true),
            ("(min-width: 1080px)", true, true),
            ("(min-width: 1081px)", true, false),
            ("(max-width: 1080px)", false, true),
            ("(width: 1920px)", true, false),
            ("(400px < width <= 1080px)", false, true),
            ("(min-width: 100em)", true, false),
            ("(orientation: portrait)", false, true),
            ("(aspect-ratio: 16/9)", true, false),
            ("(max-aspect-ratio: 1/1)", false, true),
            ("print, (orientation: landscape)", true, false),
            ("screen and (min-width: 100px) and (max-height: 1100px)", true, false),
            ("(prefers-reduced-motion: reduce)", false, false),
            ("(prefers-reduced-motion)", false, false),
            ("(prefers-reduced-motion: no-preference)", true, true),
            ("(hover: hover) and (pointer: fine)", true, true),
        ] {
            assert_eq!((at_media(query, WIDE), at_media(query, TALL)), (Some(wide), Some(tall)), "{query}");
        }
    }

    #[test]
    fn a_query_the_engine_cannot_answer_is_unknown_unless_another_part_decides_it() {
        assert_eq!(at_media("(min-resolution: 2dppx)", WIDE), None);
        assert_eq!(at_media("(prefers-color-scheme: dark)", WIDE), None);
        assert_eq!(at_media("print and (min-resolution: 2dppx)", WIDE), Some(false));
        assert_eq!(at_media("screen, (min-resolution: 2dppx)", WIDE), Some(true));
    }

    #[test]
    fn supports_answers_for_what_the_engine_draws() {
        for (condition, want) in [
            ("(display: grid)", Some(true)),
            ("(display: nonsense)", Some(false)),
            ("not (display: nonsense)", Some(true)),
            ("(display: grid) and (color: nonsense)", Some(false)),
            ("(--a: b)", Some(true)),
            ("(-moz-appearance: none)", Some(false)),
            ("selector(a:hover)", Some(true)),
            ("(brand-new-property: 1)", None),
        ] {
            assert_eq!(at_supports(condition), want, "{condition}");
        }
    }
}
