//! List markers: what a list item's marker says, its number and the geometry of Blink's symbol markers.

use ve_dom::{Document, NodeId};
use ve_style::typed::{self as css, ComputedStyle, ListStyleType, StyleMap};

use crate::{Rect, SymbolShape};

pub(crate) enum Marker {
    Symbol(SymbolShape),
    Text(String),
}

/// The marker of `node`; `None` when it is not a list item or its `list-style-type` is `none`.
pub(crate) fn marker(doc: &Document, styles: &StyleMap, node: NodeId) -> Option<Marker> {
    let cs = styles.get(node).filter(|s| s.display() == css::Display::ListItem)?;
    let number = |write: fn(i32) -> String| Marker::Text(write(ordinal(doc, styles, node)) + ". ");
    Some(match cs.list_style_type() {
        ListStyleType::None => return None,
        ListStyleType::Disc => Marker::Symbol(SymbolShape::Disc),
        ListStyleType::Circle => Marker::Symbol(SymbolShape::Circle),
        ListStyleType::Square => Marker::Symbol(SymbolShape::Square),
        ListStyleType::Decimal => number(|n| n.to_string()),
        ListStyleType::DecimalLeadingZero => number(leading_zero),
        ListStyleType::LowerAlpha | ListStyleType::LowerLatin => number(alpha),
        ListStyleType::UpperAlpha | ListStyleType::UpperLatin => number(|n| alpha(n).to_ascii_uppercase()),
        ListStyleType::LowerRoman => number(|n| roman(n).unwrap_or_else(|| n.to_string())),
        ListStyleType::UpperRoman => number(|n| roman(n).map_or_else(|| n.to_string(), |r| r.to_ascii_uppercase())),
        ListStyleType::Text(text) => Marker::Text(text.clone()),
    })
}

fn leading_zero(n: i32) -> String {
    match n {
        0..=9 => format!("0{n}"),
        -9..=-1 => format!("-0{}", -n),
        _ => n.to_string(),
    }
}

/// `a` to `z`, then `aa`; decimal below 1, as CSS Counter Styles' fallback.
fn alpha(n: i32) -> String {
    if n < 1 {
        return n.to_string();
    }
    let mut letters = Vec::new();
    let mut rest = n;
    while rest > 0 {
        rest -= 1;
        letters.push(b'a' + (rest % 26) as u8);
        rest /= 26;
    }
    letters.iter().rev().map(|&b| char::from(b)).collect()
}

fn roman(n: i32) -> Option<String> {
    const DIGITS: [(i32, &str); 13] =
        [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    if !(1..=3999).contains(&n) {
        return None;
    }
    let mut out = String::new();
    let mut rest = n;
    for (value, digit) in DIGITS {
        while rest >= value {
            out.push_str(digit);
            rest -= value;
        }
    }
    Some(out)
}

fn is_list(doc: &Document, node: NodeId) -> bool {
    matches!(doc.tag(node), Some("ol" | "ul" | "menu"))
}

/// The number of list item `item`, counted through its nearest `ol`, `ul` or `menu`, else its parent.
fn ordinal(doc: &Document, styles: &StyleMap, item: NodeId) -> i32 {
    let ancestors = std::iter::successors(doc.parent(item), |&p| doc.parent(p));
    let Some(list) = ancestors.clone().find(|&a| is_list(doc, a)).or_else(|| doc.parent(item)) else { return 1 };
    let mut items = Vec::new();
    collect_items(doc, styles, list, &mut items);
    let ordered = doc.tag(list) == Some("ol");
    let reversed = ordered && doc.get_attribute(list, "reversed").is_some();
    let start = doc.get_attribute(list, "start").filter(|_| ordered).and_then(html_integer);
    let step = if reversed { -1 } else { 1 };
    let mut number = start.unwrap_or(if reversed { items.len() as i32 } else { 1 });
    for n in items {
        if doc.tag(n) == Some("li") {
            number = doc.get_attribute(n, "value").and_then(html_integer).unwrap_or(number);
        }
        if n == item {
            break;
        }
        number = number.saturating_add(step);
    }
    number
}

/// The list items that count in the list `node` belongs to, in document order.
fn collect_items(doc: &Document, styles: &StyleMap, node: NodeId, out: &mut Vec<NodeId>) {
    for child in doc.flat_children(node) {
        let Some(display) = styles.get(child).filter(|_| doc.element(child).is_some()).map(ComputedStyle::display) else { continue };
        if display == css::Display::None {
            continue;
        }
        if display == css::Display::ListItem {
            out.push(child);
        }
        if !is_list(doc, child) {
            collect_items(doc, styles, child, out);
        }
    }
}

/// HTML's rules for parsing integers: leading space, a sign, digits, anything after.
fn html_integer(text: &str) -> Option<i32> {
    let text = text.trim_start();
    let sign = usize::from(text.starts_with(['-', '+']));
    let digits = text[sign..].bytes().take_while(u8::is_ascii_digit).count();
    text[..sign + digits].parse().ok()
}

// Blink's `ListMarker`, all in whole pixels of the rounded font ascent.

/// `WidthOfSymbol`.
pub(crate) fn symbol_width(ascent: f32) -> f32 {
    (((ascent as i32) * 2 / 3 + 1) / 2 + 2) as f32
}

/// `RelativeSymbolMarkerRect` of a marker box that starts at `x` on the line with `baseline`.
pub(crate) fn symbol_rect(ascent: f32, x: f32, baseline: f32) -> Rect {
    let a = ascent as i32;
    let side = ((a * 2 / 3 + 1) / 2) as f32;
    Rect { x: x + 1.0, y: baseline - ascent + (3 * (a - a * 2 / 3) / 2) as f32, w: side, h: side }
}

/// Where an outside symbol's marker box starts, left of the list item (`InlineMarginsForOutside`).
pub(crate) fn outside_symbol_x(ascent: f32, item_left: f32) -> f32 {
    item_left - ((ascent as i32) * 2 / 3) as f32 - 8.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_texts_follow_css_counter_styles() {
        assert_eq!([alpha(1), alpha(26), alpha(27), alpha(0)], ["a", "z", "aa", "0"]);
        assert_eq!([roman(4), roman(1999), roman(0), roman(4000)], [Some("iv".into()), Some("mcmxcix".into()), None, None]);
        assert_eq!([leading_zero(7), leading_zero(-7), leading_zero(12)], ["07", "-07", "12"]);
    }

    #[test]
    fn html_integer_stops_at_the_first_non_digit() {
        assert_eq!([html_integer(" -3px"), html_integer("+4"), html_integer("x")], [Some(-3), Some(4), None]);
    }
}
