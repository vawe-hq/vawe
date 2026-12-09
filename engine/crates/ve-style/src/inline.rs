//! `element.style` hooks: read and write the `style` attribute as declarations, so ve-js can set `el.style.x = v`
//! and then call `StyleEngine::resolve_subtree`.

use ve_dom::{Document, NodeId};

use crate::text::{RawDecl, parse_declarations, serialize_declarations};

fn read(doc: &Document, node: NodeId) -> Vec<RawDecl> {
    doc.get_attribute(node, "style").map(parse_declarations).unwrap_or_default()
}

fn write(doc: &mut Document, node: NodeId, decls: &[RawDecl]) {
    if decls.is_empty() {
        doc.remove_attribute(node, "style");
    } else {
        doc.set_attribute(node, "style", &serialize_declarations(decls));
    }
}

fn key(name: &str) -> String {
    if name.starts_with("--") { name.to_string() } else { name.to_ascii_lowercase() }
}

/// `style.setProperty(name, value)`. An empty value removes the property. Camel-case names (`letterSpacing`) are accepted.
pub fn set_property(doc: &mut Document, node: NodeId, name: &str, value: &str) {
    let name = css_name(name);
    let mut decls = read(doc, node);
    decls.retain(|d| d.name != name);
    let value = value.trim();
    if !value.is_empty() {
        let (value, important) = match value.strip_suffix("!important") {
            Some(v) => (v.trim(), true),
            None => (value, false),
        };
        decls.push(RawDecl { name, value: value.to_string(), important });
    }
    write(doc, node, &decls);
}

/// `style.removeProperty(name)`: returns the old value.
pub fn remove_property(doc: &mut Document, node: NodeId, name: &str) -> String {
    let name = css_name(name);
    let mut decls = read(doc, node);
    let old = decls.iter().find(|d| d.name == name).map(|d| d.value.clone()).unwrap_or_default();
    decls.retain(|d| d.name != name);
    write(doc, node, &decls);
    old
}

/// `style.getPropertyValue(name)` (the inline value only, as set).
pub fn get_property(doc: &Document, node: NodeId, name: &str) -> String {
    let name = css_name(name);
    read(doc, node).into_iter().rev().find(|d| d.name == name).map(|d| d.value).unwrap_or_default()
}

/// `style.getPropertyPriority(name)`: whether the inline value is `!important`.
pub fn get_priority(doc: &Document, node: NodeId, name: &str) -> bool {
    let name = css_name(name);
    read(doc, node).into_iter().rev().find(|d| d.name == name).is_some_and(|d| d.important)
}

/// The property names declared inline, in order.
pub fn property_names(doc: &Document, node: NodeId) -> Vec<String> {
    read(doc, node).into_iter().map(|d| d.name).collect()
}

/// `style.cssText = text`.
pub fn set_css_text(doc: &mut Document, node: NodeId, text: &str) {
    let decls = parse_declarations(text);
    write(doc, node, &decls);
}

/// `style.cssText`.
pub fn css_text(doc: &Document, node: NodeId) -> String {
    serialize_declarations(&read(doc, node))
}

/// `letterSpacing` to `letter-spacing`; `cssFloat` is not a property here.
pub fn css_name(name: &str) -> String {
    if name.starts_with("--") || name.contains('-') {
        return key(name);
    }
    let mut out = String::with_capacity(name.len() + 4);
    for ch in name.chars() {
        if ch.is_ascii_uppercase() {
            out.push('-');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_remove_round_trip() {
        let mut doc = Document::parse("<body><div id=a style='color: red'>");
        let a = doc.get_element_by_id("a").unwrap();
        let v = doc.version();
        set_property(&mut doc, a, "letterSpacing", "0.1em");
        set_property(&mut doc, a, "--vh", "1080px");
        assert!(doc.version() > v);
        assert_eq!(get_property(&doc, a, "letter-spacing"), "0.1em");
        assert_eq!(get_property(&doc, a, "--vh"), "1080px");
        assert_eq!(remove_property(&mut doc, a, "color"), "red");
        set_property(&mut doc, a, "--vh", "");
        set_property(&mut doc, a, "letter-spacing", "");
        assert_eq!(doc.get_attribute(a, "style"), None);
    }
}
