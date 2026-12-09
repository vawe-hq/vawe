use std::collections::BTreeMap;
use std::path::Path;

use lightningcss::declaration::DeclarationBlock;
use lightningcss::properties::Property as LProp;
use lightningcss::rules::CssRule;
use lightningcss::rules::style::StyleRule;
use lightningcss::stylesheet::{ParserOptions, PrinterOptions, StyleSheet};
use lightningcss::traits::{Parse, ToCss};
use lightningcss::values::color::CssColor;
use ve_dom::{Document, NodeId};

use crate::property::{PropertyClass, classify_property};
use crate::{Property, Rgba, StyleMap, Value};

/// The css text of a page, in document order: `<style>` blocks and linked stylesheets that exist on disk.
#[derive(Clone, Debug, Default)]
pub struct StyleSources {
    pub sheets: Vec<String>,
}

pub fn collect_style_sources(doc: &Document, base_dir: &Path) -> StyleSources {
    let mut sheets = Vec::new();
    for n in doc.descendants(doc.root()) {
        match doc.tag(n) {
            Some("style") => sheets.push(doc.text_content(n)),
            Some("link") if doc.get_attribute(n, "rel") == Some("stylesheet") => {
                let Some(href) = doc.get_attribute(n, "href") else { continue };
                if href.contains("://") {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(base_dir.join(href.split(['?', '#']).next().unwrap_or(href))) {
                    sheets.push(text);
                }
            }
            _ => {}
        }
    }
    StyleSources { sheets }
}

fn parse_opts<'i>() -> ParserOptions<'i> {
    ParserOptions { error_recovery: true, ..Default::default() }
}

fn printer() -> PrinterOptions<'static> {
    PrinterOptions::default()
}

fn prop_name(p: &LProp) -> String {
    match p {
        LProp::Custom(c) => c.name.as_ref().to_string(),
        _ => p.property_id().name().to_string(),
    }
}

fn visit<'i>(rules: &[CssRule<'i>], f: &mut dyn FnMut(Option<&StyleRule<'i>>, &LProp<'i>)) {
    for rule in rules {
        match rule {
            CssRule::Style(s) => {
                for p in s.declarations.declarations.iter().chain(s.declarations.important_declarations.iter()) {
                    f(Some(s), p);
                }
                visit(&s.rules.0, f);
            }
            CssRule::Media(m) => visit(&m.rules.0, f),
            CssRule::Supports(m) => visit(&m.rules.0, f),
            CssRule::LayerBlock(m) => visit(&m.rules.0, f),
            CssRule::Container(m) => visit(&m.rules.0, f),
            CssRule::Keyframes(k) => {
                for kf in &k.keyframes {
                    for p in kf.declarations.declarations.iter().chain(kf.declarations.important_declarations.iter()) {
                        f(None, p);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every property name declared in `css` (any rule, keyframe or at-rule block), lowercase, in first-seen order.
pub fn scan_property_names(css: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(sheet) = StyleSheet::parse(css, parse_opts()) {
        visit(&sheet.rules.0, &mut |_, p| {
            let name = prop_name(p);
            if !out.contains(&name) {
                out.push(name);
            }
        });
    }
    out
}

/// Names declared in a `style="..."` attribute.
pub fn scan_inline_style_names(css: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(block) = DeclarationBlock::parse_string(css, parse_opts()) {
        for p in block.declarations.iter().chain(block.important_declarations.iter()) {
            let name = prop_name(p);
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

fn to_rgba(c: &CssColor) -> Option<Rgba> {
    match c.to_rgb().ok()? {
        CssColor::RGBA(c) => Some(Rgba::new(c.red, c.green, c.blue, c.alpha)),
        _ => None,
    }
}

/// Replaces each `var(--x, fallback)` using `vars`; an unknown name with no fallback is left as is.
fn resolve_vars(text: &str, vars: &BTreeMap<String, String>) -> String {
    let mut s = text.to_string();
    for _ in 0..4 {
        let Some(start) = s.find("var(") else { break };
        let mut depth = 0;
        let mut end = None;
        for (i, ch) in s[start + 3..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(start + 3 + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        let inner = &s[start + 4..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        let value = vars.get(name).map(String::as_str).or(fallback).unwrap_or("").to_string();
        s.replace_range(start..=end, &value);
    }
    s
}

fn color_of(p: &LProp, vars: &BTreeMap<String, String>) -> Option<Rgba> {
    match p {
        LProp::BackgroundColor(c) => to_rgba(c),
        LProp::Background(layers) => layers.last().and_then(|l| to_rgba(&l.color)),
        LProp::Unparsed(u) => {
            let id = u.property_id.name();
            if id != "background" && id != "background-color" {
                return None;
            }
            let text = p.value_to_css_string(printer()).ok()?;
            let resolved = resolve_vars(&text, vars);
            let candidate = resolved.split_whitespace().last().unwrap_or("");
            CssColor::parse_string(&resolved).ok().or_else(|| CssColor::parse_string(candidate).ok()).as_ref().and_then(to_rgba)
        }
        _ => None,
    }
}

fn selector_targets(doc: &Document, selectors: &str) -> Vec<NodeId> {
    let mut out = Vec::new();
    for s in selectors.split(',').map(str::trim) {
        let t = match s {
            "html" | ":root" => doc.document_element(),
            "body" => doc.body(),
            _ => None,
        };
        out.extend(t);
    }
    out
}

/// M0 cascade: it matches only the selectors `html`, `:root` and `body`, plus the `style` attribute, and types only the
/// background colour. Every other declaration is classified, so unsupported names still reach the report.
#[derive(Clone, Debug, Default)]
pub struct StyleEngine {
    sources: StyleSources,
}

impl StyleEngine {
    pub fn new(sources: StyleSources) -> Self {
        StyleEngine { sources }
    }

    pub fn resolve(&self, doc: &Document) -> StyleMap {
        let mut map = StyleMap::with_len(doc.len());
        let root = doc.document_element();
        let mut vars: BTreeMap<String, String> = BTreeMap::new();
        let mut parsed = Vec::new();
        for css in &self.sources.sheets {
            if let Ok(sheet) = StyleSheet::parse(css, parse_opts()) {
                visit(&sheet.rules.0, &mut |rule, p| {
                    if let (Some(rule), LProp::Custom(c)) = (rule, p) {
                        let sel = rule.selectors.to_css_string(printer()).unwrap_or_default();
                        if selector_targets(doc, &sel).contains(&root.unwrap_or(NodeId(0)))
                            && let Ok(v) = p.value_to_css_string(printer())
                        {
                            vars.insert(c.name.as_ref().to_string(), v);
                        }
                    }
                });
                parsed.push(sheet);
            }
        }
        for sheet in &parsed {
            visit(&sheet.rules.0, &mut |rule, p| {
                let targets = match rule {
                    Some(r) => selector_targets(doc, &r.selectors.to_css_string(printer()).unwrap_or_default()),
                    None => vec![],
                };
                let name = prop_name(p);
                match classify_property(&name) {
                    PropertyClass::Supported(prop) => {
                        for &t in &targets {
                            apply(&mut map, t, prop, p, &vars);
                        }
                    }
                    PropertyClass::Custom(_) => {}
                    PropertyClass::Unsupported(n) => {
                        if let Some(r) = root {
                            map.get_mut(r).unwrap().record_unsupported(&n);
                        }
                    }
                }
            });
        }
        for n in doc.descendants(doc.root()) {
            let Some(style_attr) = doc.get_attribute(n, "style") else { continue };
            let Ok(block) = DeclarationBlock::parse_string(style_attr, parse_opts()) else { continue };
            for p in block.declarations.iter().chain(block.important_declarations.iter()) {
                match classify_property(&prop_name(p)) {
                    PropertyClass::Supported(prop) => apply(&mut map, n, prop, p, &vars),
                    PropertyClass::Custom(_) => {}
                    PropertyClass::Unsupported(u) => map.get_mut(n).unwrap().record_unsupported(&u),
                }
            }
        }
        propagate_canvas_background(doc, &mut map);
        map
    }
}

/// The canvas takes the root element's background, or the body's when the root has none.
fn propagate_canvas_background(doc: &Document, map: &mut StyleMap) {
    let (Some(root), Some(body)) = (doc.document_element(), doc.body()) else { return };
    let has = |m: &StyleMap, n| m.get(n).and_then(|s| s.color(Property::BackgroundColor)).is_some();
    if !has(map, root) && has(map, body) {
        let c = map.get(body).and_then(|s| s.color(Property::BackgroundColor)).unwrap();
        map.get_mut(root).unwrap().set(Property::BackgroundColor, Value::Color(c));
    }
}

fn apply(map: &mut StyleMap, node: NodeId, prop: Property, p: &LProp, vars: &BTreeMap<String, String>) {
    let Some(style) = map.get_mut(node) else { return };
    if matches!(prop, Property::Background | Property::BackgroundColor)
        && let Some(c) = color_of(p, vars)
    {
        style.set(Property::BackgroundColor, Value::Color(c));
        return;
    }
    if let Ok(text) = p.value_to_css_string(printer()) {
        style.set(prop, Value::Raw(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bg(html: &str) -> Option<Rgba> {
        let doc = Document::parse(html);
        let sources = collect_style_sources(&doc, Path::new("."));
        let map = StyleEngine::new(sources).resolve(&doc);
        map.get(doc.body()?)?.color(Property::BackgroundColor)
    }

    #[test]
    fn body_background_hex() {
        assert_eq!(bg("<style>body{background:#102030}</style><body>"), Some(Rgba::new(16, 32, 48, 255)));
    }

    #[test]
    fn body_background_var() {
        let html = "<style>:root{--g:#ff0000} body{background:var(--g)}</style><body>";
        assert_eq!(bg(html), Some(Rgba::new(255, 0, 0, 255)));
    }

    #[test]
    fn unsupported_is_recorded() {
        let doc = Document::parse("<style>div{translate:0 4px;color:red}</style><body>");
        let map = StyleEngine::new(collect_style_sources(&doc, Path::new("."))).resolve(&doc);
        assert!(map.unsupported().iter().any(|n| n == "translate"));
    }
}
