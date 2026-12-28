//! Properties that are other names of the longhands in the registry. The logical ones stand for one physical side each: the
//! engine draws only horizontal left-to-right text.

use super::cascade::is_css_wide;
use super::convert::top_level_words;
use super::types::{TextWrapMode, WhiteSpaceCollapse};

/// The longhands or shorthands `name` stands for, and how they share its value.
enum Names {
    /// Each takes the whole value.
    Same(Vec<String>),
    /// The first takes the first word, the second takes the second word or the first again.
    Pair([String; 2]),
}

fn names(name: &str) -> Option<Names> {
    let one = |n: &str| Some(Names::Same(vec![n.to_string()]));
    match name {
        "inline-size" => return one("width"),
        "block-size" => return one("height"),
        "min-inline-size" => return one("min-width"),
        "min-block-size" => return one("min-height"),
        "max-inline-size" => return one("max-width"),
        "max-block-size" => return one("max-height"),
        "overflow-inline" => return one("overflow-x"),
        "overflow-block" => return one("overflow-y"),
        "border-start-start-radius" => return one("border-top-left-radius"),
        "border-start-end-radius" => return one("border-top-right-radius"),
        "border-end-start-radius" => return one("border-bottom-left-radius"),
        "border-end-end-radius" => return one("border-bottom-right-radius"),
        "word-wrap" => return one("overflow-wrap"),
        _ => {}
    }
    let prefix = ["margin", "padding", "inset", "border"].into_iter().find(|p| name.strip_prefix(p).is_some_and(|rest| rest.starts_with('-')))?;
    let rest = &name[prefix.len() + 1..];
    let (sides, rest) = if let Some(rest) = rest.strip_prefix("inline") { (["left", "right"], rest) } else { (["top", "bottom"], rest.strip_prefix("block")?) };
    let (ends, part) = if let Some(part) = rest.strip_prefix("-start") {
        (&sides[..1], part)
    } else if let Some(part) = rest.strip_prefix("-end") {
        (&sides[1..], part)
    } else {
        (&sides[..], rest)
    };
    let known = part.is_empty() || (prefix == "border" && matches!(part, "-width" | "-style" | "-color"));
    let full = |side: &&str| if prefix == "inset" { side.to_string() } else { format!("{prefix}-{side}{part}") };
    match ends {
        _ if !known => None,
        [a, b] if prefix != "border" || !part.is_empty() => Some(Names::Pair([full(a), full(b)])),
        _ => Some(Names::Same(ends.iter().map(full).collect())),
    }
}

/// The names behind `name`, for reading a computed value back.
pub(crate) fn longhands(name: &str) -> Option<Vec<String>> {
    names(name).map(|n| match n {
        Names::Same(list) => list,
        Names::Pair(pair) => pair.to_vec(),
    })
}

/// `white-space` as `white-space-collapse` and `text-wrap-mode`.
fn white_space(value: &str) -> Option<[String; 2]> {
    let known = match value {
        "normal" => ["collapse", "wrap"],
        "pre" => ["preserve", "nowrap"],
        "pre-wrap" => ["preserve", "wrap"],
        "pre-line" => ["preserve-breaks", "wrap"],
        _ => {
            let words = top_level_words(value);
            let mode = words.iter().find(|w| matches!(**w, "wrap" | "nowrap"));
            let collapse = words.iter().find(|w| !matches!(**w, "wrap" | "nowrap"));
            if words.is_empty() || words.len() != mode.iter().count() + collapse.iter().count() {
                return None;
            }
            [collapse.copied().unwrap_or("collapse"), mode.copied().unwrap_or("wrap")]
        }
    };
    Some(known.map(str::to_string))
}

/// The `white-space` value that sets both.
pub(crate) fn white_space_text(collapse: WhiteSpaceCollapse, mode: TextWrapMode) -> String {
    match (collapse, mode) {
        (WhiteSpaceCollapse::Collapse, TextWrapMode::Wrap) => "normal".into(),
        (WhiteSpaceCollapse::Collapse, TextWrapMode::NoWrap) => "nowrap".into(),
        (WhiteSpaceCollapse::Preserve, TextWrapMode::NoWrap) => "pre".into(),
        (WhiteSpaceCollapse::Preserve, TextWrapMode::Wrap) => "pre-wrap".into(),
        (WhiteSpaceCollapse::PreserveBreaks, TextWrapMode::Wrap) => "pre-line".into(),
        (collapse, TextWrapMode::Wrap) => collapse.as_css().into(),
        (collapse, TextWrapMode::NoWrap) => format!("{} nowrap", collapse.as_css()),
    }
}

/// `text-wrap` as `text-wrap-mode` and `text-wrap-style`.
fn text_wrap(value: &str) -> Option<[String; 2]> {
    let words = top_level_words(value);
    let mode = words.iter().find(|w| matches!(**w, "wrap" | "nowrap"));
    let style = words.iter().find(|w| !matches!(**w, "wrap" | "nowrap"));
    (!words.is_empty() && words.len() == mode.iter().count() + style.iter().count())
        .then(|| [mode.copied().unwrap_or("wrap"), style.copied().unwrap_or("auto")].map(str::to_string))
}

/// The declarations `name: value` stands for. `None`: `name` is not another name of anything.
pub fn unalias(name: &str, value: &str) -> Option<Result<Vec<(String, String)>, String>> {
    type Split = fn(&str) -> Option<[String; 2]>;
    let split: Option<([&str; 2], Split)> = match name {
        "white-space" => Some((["white-space-collapse", "text-wrap-mode"], white_space)),
        "text-wrap" => Some((["text-wrap-mode", "text-wrap-style"], text_wrap)),
        _ => None,
    };
    if let Some((names, split)) = split {
        let value = value.trim().to_ascii_lowercase();
        let values = if is_css_wide(&value) { Some([value.clone(), value.clone()]) } else { split(&value) };
        return Some(values.map(|v| names.iter().map(|n| n.to_string()).zip(v).collect()).ok_or_else(|| format!("{name} `{value}` is not supported")));
    }
    Some(match names(name)? {
        Names::Same(list) => Ok(list.into_iter().map(|n| (n, value.to_string())).collect()),
        Names::Pair([a, b]) => match top_level_words(value)[..] {
            [v] => Ok(vec![(a, v.to_string()), (b, v.to_string())]),
            [v, w] => Ok(vec![(a, v.to_string()), (b, w.to_string())]),
            _ => Err(format!("{name} takes one or two values")),
        },
    })
}
