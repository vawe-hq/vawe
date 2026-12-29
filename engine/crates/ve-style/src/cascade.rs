use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use ve_dom::{Document, NodeId};

use crate::registered::RegisteredProperty;
use crate::sheet::Rule;
use crate::text::RawDecl;

/// The css text of a page, in document order: `<style>` blocks and linked stylesheets that exist on disk.
#[derive(Clone, Debug, Default)]
pub struct StyleSources {
    pub sheets: Vec<String>,
}

pub fn collect_style_sources(doc: &Document, base_dir: &Path) -> StyleSources {
    collect_style_sources_in(doc, doc.root(), base_dir)
}

/// What `collect_style_sources` would read, without reading a file: a new value means the sheets changed.
pub fn sheet_signature(doc: &Document) -> Vec<String> {
    doc.descendants(doc.root())
        .into_iter()
        .filter_map(|n| match doc.tag(n) {
            Some("style") => Some(doc.sheet_text(n)),
            Some("link") if doc.get_attribute(n, "rel") == Some("stylesheet") => doc.get_attribute(n, "href").map(|h| format!("\0{h}")),
            _ => None,
        })
        .collect()
}

/// The sheets of the document whose document node is `document` (the main one or an iframe's).
pub fn collect_style_sources_in(doc: &Document, document: NodeId, base_dir: &Path) -> StyleSources {
    let mut sheets = Vec::new();
    for n in doc.descendants(document) {
        match doc.tag(n) {
            Some("style") => sheets.push(doc.sheet_text(n)),
            Some("link") if doc.get_attribute(n, "rel") == Some("stylesheet") => {
                let Some(href) = doc.get_attribute(n, "href") else { continue };
                if ve_dom::contain::is_remote(href) {
                    continue;
                }
                if let Ok(text) =
                    ve_dom::contain::resolve_page_file(base_dir, base_dir, href).map_err(|_| ()).and_then(|p| std::fs::read_to_string(p).map_err(|_| ()))
                {
                    sheets.push(crate::rebase::rebase_urls(&text, href));
                }
            }
            _ => {}
        }
    }
    StyleSources { sheets }
}

pub(crate) const UA_CSS: &str = "
html, body, div, section, article, aside, header, footer, nav, main, p, h1, h2, h3, h4, h5, h6, ul, ol, menu, dir, dl, dt, dd,
pre, blockquote, figure, figcaption, form, fieldset, hr, address, details, summary, table { display: block }
head, script, style, meta, link, title, template, noscript, base, area, datalist, audio, source, track { display: none }
[hidden] { display: none }
button, input, select, textarea { display: inline-block }
body { margin: 8px }
p, ul, ol, menu, dir, dl, blockquote, figure, pre { margin-top: 1em; margin-bottom: 1em }
blockquote, figure { margin-left: 40px; margin-right: 40px }
ul, ol, menu, dir { padding-left: 40px }
li { display: list-item }
ul, menu, dir { list-style-type: disc }
ol { list-style-type: decimal }
:is(dir, dl, menu, ol, ul) :is(dir, dl, menu, ol, ul) { margin-top: 0; margin-bottom: 0 }
:is(dir, menu, ol, ul) :is(dir, menu, ul) { list-style-type: circle }
:is(dir, menu, ol, ul) :is(dir, menu, ol, ul) :is(dir, menu, ul) { list-style-type: square }
h1 { font-size: 2em; margin-top: .67em; margin-bottom: .67em; font-weight: bold }
h2 { font-size: 1.5em; margin-top: .83em; margin-bottom: .83em; font-weight: bold }
h3 { font-size: 1.17em; margin-top: 1em; margin-bottom: 1em; font-weight: bold }
h4 { margin-top: 1.33em; margin-bottom: 1.33em; font-weight: bold }
h5 { font-size: .83em; margin-top: 1.67em; margin-bottom: 1.67em; font-weight: bold }
h6 { font-size: .67em; margin-top: 2.33em; margin-bottom: 2.33em; font-weight: bold }
b, strong { font-weight: bolder }
th { font-weight: bold }
i, em, cite, var, dfn, address { font-style: italic }
q::before { content: open-quote }
q::after { content: close-quote }
pre, code, kbd, samp, tt { font-family: monospace }
pre { white-space: pre }
small { font-size: smaller }
iframe { border: 2px inset }
";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    UserAgent,
    Author,
}

#[derive(Clone)]
pub(crate) struct RankedRule {
    pub(crate) origin: Origin,
    /// Its place in the layer order: a normal declaration of a higher one wins, an important one of a lower one.
    pub(crate) layer: u32,
    pub(crate) rule: Rule,
}

pub(crate) struct Candidate<'a> {
    /// Origin and importance, layer, specificity, rule, declaration.
    pub(crate) key: (u8, u32, u32, u32, u32),
    pub(crate) decl: &'a RawDecl,
}

pub(crate) fn rank(origin: Origin, important: bool) -> u8 {
    match (origin, important) {
        (Origin::UserAgent, false) => 1,
        (Origin::Author, false) => 2,
        (Origin::Author, true) => 3,
        (Origin::UserAgent, true) => 4,
    }
}

/// `animated`: the values an animation gives this element's custom properties now.
pub(crate) fn resolve_custom(
    parent: Option<&Arc<BTreeMap<String, String>>>,
    cands: &[Candidate],
    registered: &BTreeMap<String, Arc<RegisteredProperty>>,
    animated: &[(String, String)],
) -> Arc<BTreeMap<String, String>> {
    let own: Vec<&RawDecl> = cands.iter().map(|c| c.decl).filter(|d| d.name.starts_with("--")).collect();
    if own.is_empty() && registered.is_empty() && animated.is_empty() {
        return parent.cloned().unwrap_or_default();
    }
    let mut merged: BTreeMap<String, String> = parent.map(|p| (**p).clone()).unwrap_or_default();
    for r in registered.values().filter(|r| !r.inherits) {
        merged.remove(&r.name);
    }
    let mut names: Vec<String> = Vec::new();
    let mut important: Vec<&str> = Vec::new();
    for d in own {
        let value = d.value.trim();
        let kept = match value.to_ascii_lowercase().as_str() {
            "initial" => None,
            "unset" if registered.get(&d.name).is_some_and(|r| !r.inherits) => None,
            "inherit" | "unset" => parent.and_then(|p| p.get(&d.name)).cloned(),
            _ => Some(value.to_string()),
        };
        match kept {
            Some(v) => merged.insert(d.name.clone(), v),
            None => merged.remove(&d.name),
        };
        if !names.contains(&d.name) {
            names.push(d.name.clone());
        }
        if d.important {
            important.push(&d.name);
        }
    }
    for (name, value) in animated.iter().filter(|(n, _)| !important.contains(&n.as_str())) {
        merged.insert(name.clone(), value.clone());
    }
    fill_initial(&mut merged, registered);
    for _ in 0..4 {
        for n in &names {
            let Some(text) = merged.get(n).cloned() else { continue };
            if text.contains("var(")
                && let Some(r) = substitute_vars(&text, &merged)
            {
                merged.insert(n.clone(), r);
            }
        }
    }
    for n in &names {
        if merged.get(n).is_some_and(|v| v.contains("var(")) {
            merged.remove(n);
        }
    }
    for r in names.iter().filter_map(|n| registered.get(n)) {
        let Some(text) = merged.get(&r.name) else { continue };
        let value = r.computed(text).or_else(|| parent.filter(|_| r.inherits)?.get(&r.name).cloned());
        match value {
            Some(v) => merged.insert(r.name.clone(), v),
            None => merged.remove(&r.name),
        };
    }
    fill_initial(&mut merged, registered);
    Arc::new(merged)
}

fn fill_initial(values: &mut BTreeMap<String, String>, registered: &BTreeMap<String, Arc<RegisteredProperty>>) {
    for r in registered.values() {
        if let Some(initial) = &r.initial {
            values.entry(r.name.clone()).or_insert_with(|| initial.clone());
        }
    }
}

/// Replaces each `var(--x, fallback)`. `None`: a name has no value and no fallback, so the declaration is invalid.
pub fn substitute_vars(text: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    let mut s = text.to_string();
    let mut guard = 0;
    while let Some(start) = find_var(&s) {
        guard += 1;
        if guard > 64 {
            return None;
        }
        let bytes = s.as_bytes();
        let mut depth = 0;
        let mut end = None;
        for (i, &b) in bytes.iter().enumerate().skip(start + 3) {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end?;
        let inner = &s[start + 4..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        let value = match vars.get(name) {
            Some(v) => v.clone(),
            None => fallback?.to_string(),
        };
        if value.contains("var(") && guard > 32 {
            return None;
        }
        s.replace_range(start..=end, &value);
    }
    Some(s)
}

fn find_var(s: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(p) = s[from..].find("var(") {
        let at = from + p;
        let before = s[..at].chars().next_back();
        if !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Some(at);
        }
        from = at + 4;
    }
    None
}
