//! Stylesheet text to rules: lightningcss parses the sheet, each declaration becomes name and value text.

use lightningcss::properties::Property as LProp;
use lightningcss::rules::CssRule;
use lightningcss::rules::keyframes::{KeyframeSelector, KeyframesName, KeyframesRule as CssKeyframes};
use lightningcss::rules::style::StyleRule;
use lightningcss::stylesheet::{ParserOptions, PrinterOptions, StyleSheet};
use lightningcss::traits::ToCss;

use crate::registered::RegisteredProperty;
use crate::selector::SelectorList;
use crate::text::{RawDecl, parse_declarations, split_top, split_ws};

pub(crate) fn parse_opts<'i>() -> ParserOptions<'i> {
    ParserOptions { error_recovery: true, ..Default::default() }
}

pub(crate) fn printer() -> PrinterOptions<'static> {
    PrinterOptions::default()
}

pub(crate) fn prop_name(p: &LProp) -> String {
    match p {
        LProp::Custom(c) => c.name.as_ref().to_string(),
        _ => p.property_id().name().to_string(),
    }
}

pub(crate) fn decl_of(p: &LProp, important: bool) -> Option<RawDecl> {
    let value = p.value_to_css_string(printer()).ok()?;
    Some(RawDecl { name: prop_name(p), value: value.trim().to_string(), important })
}

/// A style rule: one selector list and its declarations in source order.
#[derive(Clone, Debug)]
pub struct Rule {
    /// The originating elements when `pseudo` is set.
    pub selectors: SelectorList,
    pub pseudo: Option<PseudoElement>,
    pub decls: Vec<RawDecl>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PseudoElement {
    Before,
    After,
    /// One that no box is made for, by its name without colons.
    Undrawn(String),
}

/// A selector without its pseudo-element: `div > ::before` is `before` of `div > *`.
fn split_pseudo(selector: &str) -> (String, Option<PseudoElement>) {
    let lower = selector.to_ascii_lowercase();
    let cut = lower
        .find("::")
        .or_else(|| [":before", ":after", ":first-line", ":first-letter"].iter().find_map(|s| lower.ends_with(s).then(|| lower.len() - s.len())));
    let Some(at) = cut else { return (selector.to_string(), None) };
    let pseudo = match lower[at..].trim_start_matches(':') {
        "before" => PseudoElement::Before,
        "after" => PseudoElement::After,
        other => PseudoElement::Undrawn(other.to_string()),
    };
    let mut base = selector[..at].to_string();
    if base.is_empty() || base.ends_with([' ', '>', '+', '~']) {
        base.push('*');
    }
    (base, Some(pseudo))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontSource {
    pub url: String,
    pub format: Option<String>,
}

/// One `@font-face` rule.
#[derive(Clone, Debug, PartialEq)]
pub struct FontFaceRule {
    pub family: String,
    pub sources: Vec<FontSource>,
    pub weight_min: u16,
    pub weight_max: u16,
    pub italic: bool,
    /// The `font-stretch` range in percent; `None` for `auto`.
    pub stretch: Option<(f32, f32)>,
}

/// The declarations of one `@keyframes` block at one offset (0 to 1).
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeBlock {
    pub offset: f32,
    pub decls: Vec<RawDecl>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyframesRule {
    pub name: String,
    pub frames: Vec<KeyframeBlock>,
}

#[derive(Clone, Debug, Default)]
pub struct ParsedSheet {
    pub warnings: Vec<String>,
    pub rules: Vec<Rule>,
    pub font_faces: Vec<FontFaceRule>,
    pub keyframes: Vec<KeyframesRule>,
    pub registered: Vec<RegisteredProperty>,
}

fn media_applies(query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    q.is_empty() || q == "all" || q == "screen"
}

fn collect(css: &str, rules: &[CssRule], out: &mut ParsedSheet) {
    for rule in rules {
        match rule {
            CssRule::Style(s) => push_style(css, s, out),
            CssRule::Media(m) => {
                if media_applies(&m.query.to_css_string(printer()).unwrap_or_default()) {
                    collect(css, &m.rules.0, out);
                }
            }
            CssRule::Supports(m) => collect(css, &m.rules.0, out),
            CssRule::LayerBlock(m) => collect(css, &m.rules.0, out),
            CssRule::Keyframes(k) => out.keyframes.push(keyframes_of(k)),
            CssRule::Property(p) => out.registered.extend(RegisteredProperty::from_rule(p)),
            CssRule::FontFace(_) => {
                if let Ok(text) = rule.to_css_string(printer())
                    && let Some(face) = parse_font_face(&text)
                {
                    out.font_faces.push(face);
                }
            }
            _ => {}
        }
    }
}

fn keyframes_of(k: &CssKeyframes<'_>) -> KeyframesRule {
    let name = match &k.name {
        KeyframesName::Ident(i) => i.0.as_ref().to_string(),
        KeyframesName::Custom(s) => s.as_ref().to_string(),
    };
    let mut frames = Vec::new();
    for kf in &k.keyframes {
        let mut decls: Vec<RawDecl> = kf.declarations.declarations.iter().filter_map(|p| decl_of(p, false)).collect();
        decls.extend(kf.declarations.important_declarations.iter().filter_map(|p| decl_of(p, true)));
        for sel in &kf.selectors {
            let offset = match sel {
                KeyframeSelector::From => 0.0,
                KeyframeSelector::To => 1.0,
                KeyframeSelector::Percentage(p) => p.0,
                KeyframeSelector::TimelineRangePercentage(_) => continue,
            };
            frames.push(KeyframeBlock { offset, decls: decls.clone() });
        }
    }
    KeyframesRule { name, frames }
}

fn push_style(css: &str, s: &StyleRule, out: &mut ParsedSheet) {
    let Ok(text) = s.selectors.to_css_string(printer()) else { return };
    let decls = style_decls(css, s);
    if decls.is_empty() {
        return;
    }
    let mut groups: Vec<(Option<PseudoElement>, Vec<String>)> = Vec::new();
    for part in split_top(&text, ',') {
        let (base, pseudo) = split_pseudo(part.trim());
        match groups.iter_mut().find(|(p, _)| *p == pseudo) {
            Some((_, bases)) => bases.push(base),
            None => groups.push((pseudo, vec![base])),
        }
    }
    for (pseudo, bases) in groups {
        if let Ok(selectors) = SelectorList::parse(&bases.join(", ")) {
            out.rules.push(Rule { selectors, pseudo, decls: decls.clone() });
        }
    }
}

/// The declarations of a style rule. A custom property keeps the text the author wrote, which a script can read: lightningcss prints `#ffffff` as `#fff`.
fn style_decls(css: &str, s: &StyleRule) -> Vec<RawDecl> {
    let is_custom = |d: &RawDecl| d.name.starts_with("--");
    let mut decls = decls_of(&s.declarations);
    if !decls.iter().any(is_custom) {
        return decls;
    }
    let Some(block) = block_text(css, s.loc.line, s.loc.column) else { return decls };
    let mut written: Vec<RawDecl> = parse_declarations(&block).into_iter().filter(is_custom).collect();
    written.sort_by_key(|d| d.important);
    let printed: Vec<&mut RawDecl> = decls.iter_mut().filter(|d| is_custom(d)).collect();
    if printed.len() == written.len() && printed.iter().zip(&written).all(|(p, w)| p.name == w.name && p.important == w.important) {
        printed.into_iter().zip(written).for_each(|(p, w)| p.value = w.value);
    }
    decls
}

/// The text between the braces of the rule that starts at `line` (from 0) and `column` (from 1, in UTF-16 units), without comments. `None` for a block with braces inside.
fn block_text(css: &str, line: u32, column: u32) -> Option<String> {
    let rule: usize = css.split_inclusive('\n').take(line as usize).map(str::len).sum();
    let mut units = 0;
    let start = css[rule..]
        .char_indices()
        .find(|(_, c)| {
            let here = units + 1 >= column as usize;
            units += c.len_utf16();
            here
        })?
        .0;
    let mut chars = css[rule + start..].chars().peekable();
    let mut quote = None;
    let mut inside = false;
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if quote.is_none() && c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            let mut last = ' ';
            for n in chars.by_ref() {
                if last == '*' && n == '/' {
                    break;
                }
                last = n;
            }
            continue;
        }
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '{') if inside => return None,
            (None, '{') => {
                inside = true;
                continue;
            }
            (None, '}') => return Some(out),
            _ => {}
        }
        if inside {
            out.push(c);
        }
        if c == '\\'
            && let Some(n) = chars.next()
            && inside
        {
            out.push(n);
        }
    }
    None
}

pub fn parse_sheet(css: &str) -> ParsedSheet {
    let mut out = ParsedSheet::default();
    match StyleSheet::parse(css, parse_opts()) {
        Ok(sheet) => {
            collect(css, &sheet.rules.0, &mut out);
            if let Err(e) = StyleSheet::parse(css, ParserOptions { error_recovery: false, ..Default::default() }) {
                out.warnings.push(e.to_string());
            }
        }
        Err(e) => out.warnings.push(e.to_string()),
    }
    out
}

/// One rule as the CSSOM shows it: `kind` is the `CSSRule.type` number (0 for a rule the engine does not model).
#[derive(Clone, Debug, PartialEq)]
pub struct CssomRule {
    pub kind: u16,
    pub css_text: String,
    /// The selector of a style rule, the query of a media rule, the condition of a supports rule, the name of a keyframes rule.
    pub prelude: String,
    pub decls: Vec<RawDecl>,
    pub rules: Vec<CssomRule>,
}

fn decls_of(block: &lightningcss::declaration::DeclarationBlock<'_>) -> Vec<RawDecl> {
    let mut decls: Vec<RawDecl> = block.declarations.iter().filter_map(|p| decl_of(p, false)).collect();
    decls.extend(block.important_declarations.iter().filter_map(|p| decl_of(p, true)));
    decls
}

fn cssom_of(css: &str, rules: &[CssRule]) -> Vec<CssomRule> {
    rules
        .iter()
        .map(|rule| {
            let css_text = rule.to_css_string(printer()).unwrap_or_default();
            let body = || css_text.find('{').and_then(|a| css_text.rfind('}').map(|b| parse_declarations(&css_text[a + 1..b]))).unwrap_or_default();
            let (kind, prelude, decls, rules) = match rule {
                CssRule::Style(s) => (1, s.selectors.to_css_string(printer()).unwrap_or_default(), style_decls(css, s), vec![]),
                CssRule::Media(m) => (4, m.query.to_css_string(printer()).unwrap_or_default(), vec![], cssom_of(css, &m.rules.0)),
                CssRule::FontFace(_) => (5, String::new(), body(), vec![]),
                CssRule::Keyframes(k) => {
                    let frames = k
                        .keyframes
                        .iter()
                        .map(|f| {
                            let key = f.selectors.iter().filter_map(|s| s.to_css_string(printer()).ok()).collect::<Vec<_>>().join(", ");
                            let decls = decls_of(&f.declarations);
                            let text = decls.iter().map(|d| format!("{}: {};", d.name, d.value)).collect::<Vec<_>>().join(" ");
                            CssomRule { kind: 8, css_text: format!("{key} {{ {text} }}"), prelude: key, decls, rules: vec![] }
                        })
                        .collect();
                    (7, keyframes_of(k).name, vec![], frames)
                }
                CssRule::Supports(s) => (12, s.condition.to_css_string(printer()).unwrap_or_default(), vec![], cssom_of(css, &s.rules.0)),
                _ => (0, String::new(), vec![], vec![]),
            };
            CssomRule { kind, css_text, prelude, decls, rules }
        })
        .collect()
}

/// The top-level rules of a sheet for `document.styleSheets`.
pub fn cssom_rules(css: &str) -> Vec<CssomRule> {
    StyleSheet::parse(css, parse_opts()).map(|s| cssom_of(css, &s.rules.0)).unwrap_or_default()
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    if s.len() >= 2 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) { &s[1..s.len() - 1] } else { s }
}

fn parse_font_face(text: &str) -> Option<FontFaceRule> {
    let body = &text[text.find('{')? + 1..text.rfind('}')?];
    let mut face = FontFaceRule { family: String::new(), sources: vec![], weight_min: 400, weight_max: 400, italic: false, stretch: None };
    for d in parse_declarations(body) {
        match d.name.as_str() {
            "font-family" => face.family = unquote(&d.value).to_string(),
            "src" => {
                for entry in split_top(&d.value, ',') {
                    let mut url = None;
                    let mut format = None;
                    for part in split_ws(entry) {
                        let lower = part.to_ascii_lowercase();
                        if lower.starts_with("url(") && part.ends_with(')') {
                            url = Some(unquote(&part[4..part.len() - 1]).to_string());
                        } else if lower.starts_with("format(") && part.ends_with(')') {
                            format = Some(unquote(&part[7..part.len() - 1]).to_ascii_lowercase());
                        }
                    }
                    if let Some(url) = url {
                        face.sources.push(FontSource { url, format });
                    }
                }
            }
            "font-weight" => {
                let nums: Vec<u16> = split_ws(&d.value).iter().filter_map(|t| weight_word(t)).collect();
                if let Some(&lo) = nums.first() {
                    face.weight_min = lo;
                    face.weight_max = nums.get(1).copied().unwrap_or(lo).max(lo);
                }
            }
            "font-stretch" => {
                let widths: Vec<f32> = split_ws(&d.value).iter().filter_map(|t| stretch_word(t)).collect();
                if let Some(&lo) = widths.first() {
                    face.stretch = Some((lo, widths.get(1).copied().unwrap_or(lo).max(lo)));
                }
            }
            "font-style" => face.italic = d.value.starts_with("italic") || d.value.starts_with("oblique"),
            _ => {}
        }
    }
    (!face.family.is_empty() && !face.sources.is_empty()).then_some(face)
}

fn stretch_word(t: &str) -> Option<f32> {
    use lightningcss::traits::Parse;
    lightningcss::properties::font::FontStretch::parse_string(t).ok().map(|v| crate::typed::font_stretch_percent(&v))
}

pub(crate) fn weight_word(t: &str) -> Option<u16> {
    match t.to_ascii_lowercase().as_str() {
        "normal" => Some(400),
        "bold" => Some(700),
        n => n.parse::<f32>().ok().map(|w| w.round().clamp(1.0, 1000.0) as u16),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_and_font_face() {
        let s = parse_sheet(
            "@font-face { font-family: \"Hanken Grotesk\"; src: url(\"assets/H.woff2\") format(\"woff2\"); font-weight: 100 900; }
             .a, .b { color: red; width: calc(var(--vh) * 0.5) !important }
             @media (min-width: 100px) { .c { color: blue } }",
        );
        assert_eq!(s.rules.len(), 1);
        assert!(s.rules[0].decls.iter().any(|d| d.name == "width" && d.important && d.value.contains("var(--vh)")));
        assert_eq!(s.font_faces.len(), 1);
        let f = &s.font_faces[0];
        assert_eq!((f.family.as_str(), f.weight_min, f.weight_max), ("Hanken Grotesk", 100, 900));
        assert_eq!(f.sources[0].url, "assets/H.woff2");
        assert_eq!(f.stretch, None);
    }

    #[test]
    fn cssom_rules_keep_the_sheet_structure() {
        let r = cssom_rules(
            "@font-face { font-family: \"A B\"; src: url(a.woff2) format(\"woff2\"); font-weight: 100 900 }
             .a > b, i { color: red !important } @media (min-width: 100px) { .c { color: blue } } @keyframes k { from { opacity: 0 } }",
        );
        assert_eq!(r.iter().map(|x| x.kind).collect::<Vec<_>>(), [5, 1, 4, 7]);
        let face = |n: &str| r[0].decls.iter().find(|d| d.name == n).map(|d| d.value.clone());
        assert_eq!(face("font-weight").as_deref(), Some("100 900"));
        assert!(face("src").unwrap().contains("a.woff2"));
        assert_eq!((r[1].prelude.as_str(), r[1].decls[0].important), (".a > b, i", true));
        assert_eq!((r[2].prelude.as_str(), r[2].rules[0].prelude.as_str()), ("(width >= 100px)", ".c"), "lightningcss prints the range form");
        assert_eq!((r[3].prelude.as_str(), r[3].rules[0].kind, r[3].rules[0].prelude.as_str()), ("k", 8, "from"));
    }

    #[test]
    fn a_pseudo_element_is_split_from_its_selector() {
        let s = parse_sheet("a, b::before, c > :after, ::-webkit-scrollbar { color: red }");
        let got: Vec<_> = s.rules.iter().map(|r| (r.selectors.text.as_str(), r.pseudo.clone())).collect();
        assert_eq!(
            got,
            [
                ("a", None),
                ("b", Some(PseudoElement::Before)),
                ("c > *", Some(PseudoElement::After)),
                ("*", Some(PseudoElement::Undrawn("-webkit-scrollbar".into())))
            ]
        );
    }

    #[test]
    fn font_face_stretch_descriptor() {
        let stretch = |v: &str| parse_sheet(&format!("@font-face {{ font-family: A; src: url(a.woff2); font-stretch: {v} }}")).font_faces[0].stretch;
        assert_eq!(stretch("auto"), None);
        assert_eq!(stretch("75% 125%"), Some((75.0, 125.0)));
        assert_eq!(stretch("condensed"), Some((75.0, 75.0)));
        assert_eq!(stretch("semi-condensed expanded"), Some((87.5, 125.0)));
    }
}
