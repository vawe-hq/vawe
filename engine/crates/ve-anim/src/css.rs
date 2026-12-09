//! CSS side of animations: `@keyframes` bodies, the `animation` shorthand and `animation-*` longhands.

use lightningcss::stylesheet::PrinterOptions;
use lightningcss::traits::ToCss;
use ve_style::typed::{AnimationDirection, AnimationFillMode, AnimationPlayState, ComputedStyle};

use crate::easing::Easing;
#[cfg(test)]
use crate::effect::KeyframeInput;
use crate::timing::{Direction, FillMode, Timing};

/// Splits on `sep` outside parentheses; runs of whitespace count once when `sep` is a space.
pub(crate) fn split_top(text: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in text.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            c if depth == 0 && (c == sep || (sep == ' ' && c.is_whitespace())) => {
                if sep != ' ' || !cur.is_empty() {
                    out.push(cur.trim().to_string());
                }
                cur.clear();
            }
            c => cur.push(c),
        }
    }
    if sep != ' ' || !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Splits a declaration block (`a: b; c: d !important`) into `(name, value, important)`.
#[cfg(test)]
pub(crate) fn parse_declarations(text: &str) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut cur = String::new();
    let mut parts = Vec::new();
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => {
                quote = None;
                cur.push(c);
            }
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                cur.push(c);
            }
            (None, '(') => {
                depth += 1;
                cur.push(c);
            }
            (None, ')') => {
                depth -= 1;
                cur.push(c);
            }
            (None, ';') if depth == 0 => parts.push(std::mem::take(&mut cur)),
            (None, c) => cur.push(c),
        }
    }
    parts.push(cur);
    for p in parts {
        let Some((name, value)) = p.split_once(':') else { continue };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let mut value = value.trim().to_string();
        let mut important = false;
        let lower = value.to_ascii_lowercase();
        if let Some(pos) = lower.rfind("!important")
            && lower[pos + 10..].trim().is_empty() {
                value = value[..pos].trim().to_string();
                important = true;
            }
        let name = if name.starts_with("--") { name.to_string() } else { name.to_ascii_lowercase() };
        out.push((name, value, important));
    }
    out
}

/// Parses the body of one `@keyframes` rule (the text between its outer braces).
#[cfg(test)]
pub(crate) fn parse_keyframes_body(body: &str) -> Vec<KeyframeInput> {
    let mut out: Vec<KeyframeInput> = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find('{') {
        let selector = rest[..open].trim();
        let Some(close) = rest[open..].find('}') else { break };
        let decls = &rest[open + 1..open + close];
        rest = &rest[open + close + 1..];
        let mut input = KeyframeInput::default();
        for (name, value, _) in parse_declarations(decls) {
            match name.as_str() {
                "animation-timing-function" => input.easing = Some(value),
                "animation-composition" => input.composite = Some(value),
                _ => input.props.push((name, value)),
            }
        }
        for sel in selector.split(',') {
            let sel = sel.trim().to_ascii_lowercase();
            let offset = match sel.as_str() {
                "from" => 0.0,
                "to" => 1.0,
                s => match s.strip_suffix('%').and_then(|n| n.trim().parse::<f64>().ok()) {
                    Some(p) if (0.0..=100.0).contains(&p) => p / 100.0,
                    _ => continue,
                },
            };
            out.push(KeyframeInput { offset: Some(offset), ..input.clone() });
        }
    }
    out.sort_by(|a, b| a.offset.partial_cmp(&b.offset).unwrap());
    out
}

/// The animation list of a computed style: entry `i` takes the `i`-th value of every `animation-*` list, each list cycling.
pub fn specs_from_style(style: &ComputedStyle) -> Vec<CssAnimationSpec> {
    fn at<T: Copy>(list: &[T], i: usize, default: T) -> T {
        if list.is_empty() { default } else { list[i % list.len()] }
    }
    let mut out = Vec::new();
    for (i, name) in style.animation_name().iter().enumerate() {
        let easing_fn = &style.animation_timing_function()[i % style.animation_timing_function().len().max(1)];
        let easing_text = match easing_fn.to_css_string(PrinterOptions::default()) {
            Ok(text) => text,
            Err(e) => {
                ve_dom::diag::unsupported("animation-timing-function", "", &e.to_string());
                continue;
            }
        };
        let Some(easing) = Easing::parse(&easing_text) else {
            ve_dom::diag::unsupported("animation-timing-function", &easing_text, "not a known easing");
            continue;
        };
        let direction = match at(style.animation_direction(), i, AnimationDirection::Normal) {
            AnimationDirection::Normal => Direction::Normal,
            AnimationDirection::Reverse => Direction::Reverse,
            AnimationDirection::Alternate => Direction::Alternate,
            AnimationDirection::AlternateReverse => Direction::AlternateReverse,
        };
        let fill = match at(style.animation_fill_mode(), i, AnimationFillMode::None) {
            AnimationFillMode::None => FillMode::None,
            AnimationFillMode::Forwards => FillMode::Forwards,
            AnimationFillMode::Backwards => FillMode::Backwards,
            AnimationFillMode::Both => FillMode::Both,
        };
        let paused = match at(style.animation_play_state(), i, AnimationPlayState::Running) {
            AnimationPlayState::Running => false,
            AnimationPlayState::Paused => true,
        };
        out.push(CssAnimationSpec {
            name: name.clone(),
            timing: Timing {
                delay_ms: f64::from(at(style.animation_delay(), i, 0.0)),
                duration_ms: f64::from(at(style.animation_duration(), i, 0.0).max(0.0)),
                duration_auto: false,
                iterations: f64::from(at(style.animation_iteration_count(), i, 1.0)),
                direction,
                fill,
                easing: Easing::Linear,
                ..Timing::default()
            },
            easing,
            paused,
        });
    }
    out
}

/// One entry of the `animation-*` property lists.
#[derive(Clone, Debug, PartialEq)]
pub struct CssAnimationSpec {
    pub name: String,
    pub timing: Timing,
    /// The animation-timing-function: it applies between each pair of keyframes.
    pub easing: Easing,
    pub paused: bool,
}

#[cfg(test)]
fn parse_time_ms(tok: &str) -> Option<f64> {
    let t = tok.trim().to_ascii_lowercase();
    if let Some(n) = t.strip_suffix("ms") {
        return n.parse().ok();
    }
    t.strip_suffix('s')?.parse::<f64>().ok().map(|s| s * 1000.0)
}

#[cfg(test)]
/// `infinite` or a finite non-negative number; Rust's `f64` parser would also take `nan`, `inf` and `infinity`, which CSS reads as names.
fn is_iteration_count(low: &str) -> bool {
    low == "infinite" || (low.starts_with(|c: char| c.is_ascii_digit() || c == '.' || c == '+') && low.parse::<f64>().is_ok_and(|n| n.is_finite() && n >= 0.0))
}

#[cfg(test)]
fn time_value(property: &str, raw: &str) -> Option<f64> {
    let ms = parse_time_ms(raw);
    if ms.is_none() {
        ve_dom::diag::unsupported(property, raw, "not a time such as 1s or 250ms");
    }
    ms
}

#[cfg(test)]
const LONGHANDS: [&str; 8] = [
    "animation-name",
    "animation-duration",
    "animation-timing-function",
    "animation-delay",
    "animation-iteration-count",
    "animation-direction",
    "animation-fill-mode",
    "animation-play-state",
];

/// Expands `animation: ...` into longhand declarations (each value a comma list, one entry per animation).
#[cfg(test)]
pub(crate) fn expand_animation_shorthand(value: &str) -> Vec<(String, String)> {
    let mut lists: [Vec<String>; 8] = Default::default();
    let defaults = ["none", "0s", "ease", "0s", "1", "normal", "none", "running"];
    for part in split_top(value, ',') {
        let mut slot: [Option<String>; 8] = Default::default();
        let mut times = 0;
        for tok in split_top(&part, ' ') {
            let low = tok.to_ascii_lowercase();
            if parse_time_ms(&low).is_some() {
                let idx = if times == 0 { 1 } else { 3 };
                slot[idx] = Some(tok.clone());
                times += 1;
            } else if Easing::parse(&low).is_some() {
                slot[2] = Some(tok.clone());
            } else if matches!(low.as_str(), "normal" | "reverse" | "alternate" | "alternate-reverse") {
                slot[5] = Some(tok.clone());
            } else if matches!(low.as_str(), "forwards" | "backwards" | "both") {
                slot[6] = Some(tok.clone());
            } else if matches!(low.as_str(), "running" | "paused") {
                slot[7] = Some(tok.clone());
            } else if is_iteration_count(&low) {
                slot[4] = Some(tok.clone());
            } else if slot[0].is_none() {
                slot[0] = Some(tok.clone());
            }
        }
        for i in 0..8 {
            lists[i].push(slot[i].take().unwrap_or_else(|| defaults[i].to_string()));
        }
    }
    LONGHANDS.iter().zip(lists).map(|(n, l)| (n.to_string(), l.join(", "))).collect()
}

#[cfg(test)]
fn cycle<'a>(list: &'a [String], i: usize, default: &'a str) -> &'a str {
    if list.is_empty() { default } else { &list[i % list.len()] }
}

/// Builds the animation list from longhand values (`None` for a property the element does not set). An entry with a value
/// that does not parse is recorded as unsupported and left out.
#[cfg(test)]
pub(crate) fn specs_from_longhands(get: &dyn Fn(&str) -> Option<String>) -> Vec<CssAnimationSpec> {
    let list = |name: &str| -> Vec<String> { get(name).map_or_else(Vec::new, |v| split_top(&v, ',')) };
    let names = list("animation-name");
    let (durations, easings, delays, counts, directions, fills, states) = (
        list("animation-duration"),
        list("animation-timing-function"),
        list("animation-delay"),
        list("animation-iteration-count"),
        list("animation-direction"),
        list("animation-fill-mode"),
        list("animation-play-state"),
    );
    let mut out = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let name = name.trim();
        if name.is_empty() || name.eq_ignore_ascii_case("none") {
            continue;
        }
        if let Some(spec) = spec_at(name, i, [&durations, &easings, &delays, &counts, &directions, &fills, &states]) {
            out.push(spec);
        }
    }
    out
}

#[cfg(test)]
fn spec_at(name: &str, i: usize, lists: [&Vec<String>; 7]) -> Option<CssAnimationSpec> {
    let [durations, easings, delays, counts, directions, fills, states] = lists;
    let duration = time_value("animation-duration", cycle(durations, i, "0s").trim()).map(|d| d.max(0.0));
    let delay = time_value("animation-delay", cycle(delays, i, "0s").trim());
    let count_text = cycle(counts, i, "1").trim().to_ascii_lowercase();
    let count = if count_text == "infinite" {
        Some(f64::INFINITY)
    } else if is_iteration_count(&count_text) {
        count_text.parse::<f64>().ok()
    } else {
        ve_dom::diag::unsupported("animation-iteration-count", &count_text, "not infinite or a non-negative number");
        None
    };
    let direction_text = cycle(directions, i, "normal").trim().to_ascii_lowercase();
    let direction = Direction::parse(&direction_text);
    if direction.is_none() {
        ve_dom::diag::unsupported("animation-direction", &direction_text, "not normal, reverse, alternate or alternate-reverse");
    }
    let fill_text = cycle(fills, i, "none").trim().to_ascii_lowercase();
    let fill = FillMode::parse(&fill_text);
    if fill.is_none() {
        ve_dom::diag::unsupported("animation-fill-mode", &fill_text, "not none, forwards, backwards or both");
    }
    let easing_text = cycle(easings, i, "ease").trim();
    let easing = Easing::parse(easing_text);
    if easing.is_none() {
        ve_dom::diag::unsupported("animation-timing-function", easing_text, "not a known easing");
    }
    let state_text = cycle(states, i, "running").trim().to_ascii_lowercase();
    let paused = match state_text.as_str() {
        "running" => Some(false),
        "paused" => Some(true),
        _ => {
            ve_dom::diag::unsupported("animation-play-state", &state_text, "not running or paused");
            None
        }
    };
    Some(CssAnimationSpec {
        name: name.to_string(),
        timing: Timing { delay_ms: delay?, duration_ms: duration?, duration_auto: false, iterations: count?, direction: direction?, fill: fill?, easing: Easing::Linear, ..Timing::default() },
        easing: easing?,
        paused: paused?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_keep_functions_and_important() {
        let d = parse_declarations("color: red; background: url(data:image/png;base64,AAA) !important; --x:  calc(1px + 2px) ;;");
        assert_eq!(d.len(), 3);
        assert_eq!(d[0], ("color".into(), "red".into(), false));
        assert_eq!(d[1].1, "url(data:image/png;base64,AAA)");
        assert!(d[1].2);
        assert_eq!(d[2].0, "--x");
    }

    #[test]
    fn keyframes_body_with_percent_lists() {
        let k = parse_keyframes_body("from { opacity: 0 } 50%, 60% { opacity: .5; animation-timing-function: ease-in } to { opacity: 1 }");
        let o: Vec<f64> = k.iter().map(|k| k.offset.unwrap()).collect();
        assert_eq!(o, vec![0.0, 0.5, 0.6, 1.0]);
        assert_eq!(k[1].easing.as_deref(), Some("ease-in"));
        assert_eq!(k[2].props, vec![("opacity".to_string(), ".5".to_string())]);
    }

    #[test]
    fn shorthand_expands_to_longhands() {
        let l = expand_animation_shorthand("in 0.8s cubic-bezier(0.2, 0, 0, 1) 100ms 2 alternate both, other 1s infinite");
        let get = |n: &str| l.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone());
        assert_eq!(get("animation-name").unwrap(), "in, other");
        assert_eq!(get("animation-duration").unwrap(), "0.8s, 1s");
        assert_eq!(get("animation-delay").unwrap(), "100ms, 0s");
        assert_eq!(get("animation-timing-function").unwrap(), "cubic-bezier(0.2, 0, 0, 1), ease");
        let specs = specs_from_longhands(&|n| get(n));
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].timing.duration_ms, 800.0);
        assert_eq!(specs[0].timing.delay_ms, 100.0);
        assert_eq!(specs[0].timing.iterations, 2.0);
        assert_eq!(specs[0].timing.fill, FillMode::Both);
        assert_eq!(specs[1].timing.iterations, f64::INFINITY);
        assert_eq!(specs[1].timing.fill, FillMode::None);
    }

    #[test]
    fn animation_name_none_is_skipped() {
        let specs = specs_from_longhands(&|n| (n == "animation-name").then(|| "none".to_string()));
        assert!(specs.is_empty());
    }

    #[test]
    fn nan_and_inf_are_names_not_iteration_counts() {
        for word in ["nan", "inf", "infinity", "-1"] {
            let l = expand_animation_shorthand(&format!("{word} 1s"));
            let get = |n: &str| l.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone()).unwrap();
            if word == "-1" {
                assert_eq!(get("animation-iteration-count"), "1", "{word}");
            } else {
                assert_eq!(get("animation-name"), word);
                assert_eq!(get("animation-iteration-count"), "1");
            }
        }
        let l = expand_animation_shorthand("a 1s infinite");
        assert_eq!(l.iter().find(|(k, _)| k == "animation-iteration-count").unwrap().1, "infinite");
    }

    #[test]
    fn unparseable_longhands_are_recorded_with_their_value() {
        let _ = ve_dom::diag::take_problems();
        let get = |n: &str| match n {
            "animation-name" => Some("x".to_string()),
            "animation-duration" => Some("calc(1s)".to_string()),
            "animation-iteration-count" => Some("nan".to_string()),
            "animation-direction" => Some("sideways".to_string()),
            "animation-fill-mode" => Some("always".to_string()),
            "animation-timing-function" => Some("wiggle".to_string()),
            _ => None,
        };
        let specs = specs_from_longhands(&get);
        assert!(specs.is_empty());
        let problems = ve_dom::diag::take_problems().join("\n");
        for want in ["calc(1s)", "nan", "sideways", "always", "wiggle"] {
            assert!(problems.contains(want), "{want} missing in {problems}");
        }
    }
}
