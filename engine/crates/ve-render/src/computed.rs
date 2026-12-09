//! `getComputedStyle` values as Chrome serialises them: lengths in px, colours as `rgb()` or `rgba()`, longhands of `gap`, and the `font` shorthand.

use std::collections::BTreeMap;

fn trim_number(v: f32) -> String {
    let text = format!("{:.4}", v);
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn px(v: f32) -> String {
    format!("{}px", trim_number(v))
}

fn length(token: &str, font_px: f32) -> String {
    let number = |suffix: &str| token.strip_suffix(suffix).and_then(|n| n.parse::<f32>().ok());
    if let Some(v) = number("rem") {
        return px(v * 16.0);
    }
    if let Some(v) = number("em") {
        return px(v * font_px);
    }
    if let Some(v) = number("px") {
        return px(v);
    }
    token.to_string()
}

fn color(text: &str) -> Option<String> {
    let inner = text.strip_prefix("rgba(")?.strip_suffix(')')?;
    let parts: Vec<f32> = inner.split(',').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    let [r, g, b, a] = parts[..] else { return None };
    Some(if a >= 1.0 { format!("rgb({r}, {g}, {b})") } else { format!("rgba({r}, {g}, {b}, {})", trim_number(a)) })
}

fn value(v: &str, font_px: f32) -> String {
    if let Some(c) = color(v) {
        return c;
    }
    if v.contains(['(', ',']) {
        return v.to_string();
    }
    v.split_whitespace().map(|t| length(t, font_px)).collect::<Vec<_>>().join(" ")
}

pub fn chrome_style(map: &mut BTreeMap<String, String>, font_px: f32) {
    for (_, v) in map.iter_mut().filter(|(name, _)| !name.starts_with("--")) {
        *v = value(v, font_px);
    }
    if let Some(gap) = map.get("gap").cloned() {
        let mut parts = gap.split_whitespace();
        let (row, column) = (parts.next().unwrap_or("normal"), parts.next());
        map.entry("row-gap".into()).or_insert_with(|| row.to_string());
        map.entry("column-gap".into()).or_insert_with(|| column.unwrap_or(row).to_string());
    }
    if !map.contains_key("font") {
        let weight = map.get("font-weight").map_or("400", String::as_str);
        let style = map.get("font-style").filter(|s| s.as_str() != "normal");
        let family = map.get("font-family").map_or("sans-serif", String::as_str);
        let font = [style.map(String::as_str), Some(weight), Some(&px(font_px)), Some(family)].into_iter().flatten().collect::<Vec<_>>().join(" ");
        map.insert("font".into(), font);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pairs: &[(&str, &str)], font_px: f32) -> BTreeMap<String, String> {
        let mut map: BTreeMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        chrome_style(&mut map, font_px);
        map
    }

    #[test]
    fn em_and_rem_lengths_become_px() {
        let m = run(&[("letter-spacing", "-0.02em"), ("margin", "1em 2rem"), ("width", "50%")], 50.0);
        assert_eq!(m["letter-spacing"], "-1px");
        assert_eq!(m["margin"], "50px 32px");
        assert_eq!(m["width"], "50%");
    }

    #[test]
    fn colours_use_the_chrome_spelling() {
        let m = run(&[("--beat-2", "1.5em"), ("color", "rgba(12,26,20,1)"), ("background-color", "rgba(70,160,112,0.3)")], 16.0);
        assert_eq!(m["color"], "rgb(12, 26, 20)");
        assert_eq!(m["--beat-2"], "1.5em");
        assert_eq!(m["background-color"], "rgba(70, 160, 112, 0.3)");
    }

    #[test]
    fn gap_gives_both_longhands() {
        let m = run(&[("gap", "0.5em")], 20.0);
        assert_eq!((m["row-gap"].as_str(), m["column-gap"].as_str()), ("10px", "10px"));
        let m = run(&[("gap", "4px 8px")], 20.0);
        assert_eq!((m["row-gap"].as_str(), m["column-gap"].as_str()), ("4px", "8px"));
    }

    #[test]
    fn font_shorthand_reads_as_a_canvas_font() {
        let m = run(&[("font-weight", "800"), ("font-size", "32.4px"), ("font-style", "italic"), ("font-family", "\"Hanken Grotesk\", sans-serif")], 32.4);
        assert_eq!(m["font"], "italic 800 32.4px \"Hanken Grotesk\", sans-serif");
    }
}
