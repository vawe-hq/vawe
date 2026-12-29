//! What HTML and SVG attributes say about the style: they enter the cascade below every author rule.

use ve_dom::{Document, NodeId};

use crate::text::RawDecl;

/// The svg presentation attributes that are drawn from a computed style. The others reach the svg parser as they are written.
const PRESENTATION: [&str; 32] = [
    "clip-path",
    "color",
    "display",
    "dominant-baseline",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "font-family",
    "font-size",
    "font-stretch",
    "font-style",
    "font-variation-settings",
    "font-weight",
    "letter-spacing",
    "mask",
    "opacity",
    "paint-order",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "visibility",
    "word-spacing",
];

/// The presentation attributes of an svg element: below every author rule, so a
/// specified `none` turns them off. The `transform` attribute has svg syntax and its own origin, so it enters as the matrix
/// usvg reads; the outer `<svg>` keeps its attribute for its own picture.
pub(super) fn svg_hints(doc: &Document, node: NodeId) -> Vec<RawDecl> {
    let Some(el) = doc.element(node).filter(|e| e.namespace == ve_dom::Namespace::Svg) else { return Vec::new() };
    let outer = el.tag == "svg" && doc.parent(node).and_then(|p| doc.element(p)).is_none_or(|p| p.namespace != ve_dom::Namespace::Svg);
    let value = |name: &str, v: &str| match name {
        // A length in an attribute may leave out `px`.
        "font-size" | "letter-spacing" | "word-spacing" if v.parse::<f32>().is_ok() => format!("{v}px"),
        _ => v.to_string(),
    };
    let mut out: Vec<RawDecl> = PRESENTATION
        .iter()
        .filter_map(|n| doc.get_attribute(node, n).map(|v| RawDecl { name: (*n).to_string(), value: value(n, v.trim()), important: false }))
        .collect();
    if !outer && let Some(m) = doc.get_attribute(node, "transform").and_then(svg_transform) {
        let [a, b, c, d, e, f] = m;
        out.push(RawDecl { name: "transform".into(), value: format!("matrix({a}, {b}, {c}, {d}, {e}, {f})"), important: false });
    }
    out
}

/// The matrix of an svg `transform` attribute, as `[a, b, c, d, e, f]`.
pub fn svg_transform(value: &str) -> Option<[f32; 6]> {
    let t: svgtypes::Transform = value.parse().ok()?;
    Some([t.a, t.b, t.c, t.d, t.e, t.f].map(|v| v as f32))
}

/// The `width` and `height` attributes of an image, video, canvas or svg, as the presentational hints they are: below every author rule.
pub(super) fn size_hints(doc: &Document, node: NodeId) -> Vec<RawDecl> {
    if !matches!(doc.tag(node), Some("img" | "video" | "canvas" | "svg")) {
        return Vec::new();
    }
    ["width", "height"]
        .iter()
        .filter_map(|n| {
            let v = doc.get_attribute(node, n)?.trim();
            let value = if v.ends_with('%') { v.to_string() } else { format!("{}px", v.trim_end_matches("px")) };
            v.trim_end_matches(['%', 'p', 'x']).parse::<f32>().ok().map(|_| RawDecl { name: (*n).to_string(), value, important: false })
        })
        .collect()
}

pub(super) fn direction_hint(doc: &Document, node: NodeId) -> Option<RawDecl> {
    let dir = doc.get_attribute(node, "dir")?;
    let value = ["rtl", "ltr"].into_iter().find(|v| dir.trim().eq_ignore_ascii_case(v))?;
    Some(RawDecl { name: "direction".into(), value: value.into(), important: false })
}

pub(super) fn list_hints(doc: &Document, node: NodeId) -> Option<RawDecl> {
    let tag = doc.tag(node).filter(|t| matches!(*t, "ol" | "ul" | "li"))?;
    let kind = doc.get_attribute(node, "type")?;
    let value = match kind {
        "1" if tag != "ul" => "decimal",
        "a" if tag != "ul" => "lower-alpha",
        "A" if tag != "ul" => "upper-alpha",
        "i" if tag != "ul" => "lower-roman",
        "I" if tag != "ul" => "upper-roman",
        k if tag != "ol" => ["disc", "circle", "square", "none"].into_iter().find(|v| k.eq_ignore_ascii_case(v))?,
        _ => return None,
    };
    Some(RawDecl { name: "list-style-type".into(), value: value.into(), important: false })
}
