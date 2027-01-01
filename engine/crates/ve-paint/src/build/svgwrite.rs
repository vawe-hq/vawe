//! An svg element as markup: its own attributes, then what CSS computed for it, and the `<defs>` it names.

use super::svgmask;
use crate::convert::{self, record};
use std::collections::{HashMap, HashSet};
use ve_dom::{Document, NodeId, NodeKind};
use ve_layout::Rect;
use ve_style::typed::{self, ComputedStyle, Paint, PaintOrder, StyleMap, Visibility, css};
use ve_style::{parse_declarations, substitute_vars};

pub(super) fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
}

/// The computed value of a `fill` or `stroke` as an svg attribute.
pub(super) fn paint_attr(s: &ComputedStyle, p: &Paint) -> String {
    match p {
        Paint::None => "none".into(),
        Paint::Color(c) => {
            let c = s.resolve_color(*c);
            if c.a == 255 { format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b) } else { format!("rgba({},{},{},{})", c.r, c.g, c.b, c.a as f32 / 255.0) }
        }
        Paint::Url(u) => format!("url({u})"),
    }
}

/// What an svg picture is written from.
#[derive(Clone, Copy)]
pub(crate) struct SvgSource<'a> {
    pub doc: &'a Document,
    pub styles: &'a StyleMap,
    pub text: &'a SvgTexts,
    /// Every shape drawn plainly and named by `shape_id`, so that a reader finds the box of one that paints nothing.
    pub boxes_only: bool,
}

/// What `boxes_only` gives every element: usvg leaves out a shape with no paint.
const DRAWN: [(&str, Option<&str>); 7] = [
    ("fill", Some("#000")),
    ("stroke", Some("#000")),
    ("visibility", Some("visible")),
    ("opacity", None),
    ("filter", None),
    ("mask", None),
    ("clip-path", None),
];

/// The name of an element in a `boxes_only` picture: its own id where `url(#id)` finds it, else one made from the node.
pub(crate) fn shape_id(doc: &Document, node: NodeId) -> String {
    let own = doc.get_attribute(node, "id").filter(|id| !id.is_empty() && doc.get_element_by_id(id) == Some(node));
    own.map_or_else(|| format!("vawe-shape-{}", node.0), str::to_string)
}

/// The inline svg `node` at `rect` with every shape in it named, for reading their boxes.
pub(crate) fn boxes_markup(src: &SvgSource, node: NodeId, rect: Rect) -> String {
    let mut out = String::new();
    write_svg_open(src, node, rect, &mut out);
    out.push_str(&defs_for(src, node, rect));
    for c in src.doc.children(node) {
        write_svg(src, *c, false, rect, &[], &mut out);
    }
    out.push_str("</svg>");
    out
}

/// The opening tag of the root `<svg>`, sized to `rect`, with computed paint values.
pub(super) fn write_svg_open(src: &SvgSource, node: NodeId, rect: Rect, out: &mut String) {
    if let NodeKind::Element(el) = &src.doc.node(node).kind {
        write_open(src, node, el, true, rect, &[], out);
        out.push('>');
    }
}

pub(super) fn write_open(src: &SvgSource, node: NodeId, el: &ve_dom::Element, root: bool, rect: Rect, skip: &[&str], out: &mut String) {
    let SvgSource { doc, styles, text, .. } = *src;
    let overrides: Vec<(&str, Option<String>)> = styles.get(node).map_or_else(Vec::new, |s| {
        let [dasharray, dashoffset] = crate::dash::attrs(doc, node, s);
        let mut list = vec![
            ("fill", Some(paint_attr(s, s.fill()))),
            ("stroke", Some(paint_attr(s, s.stroke()))),
            ("stroke-width", Some(s.stroke_width().to_string())),
            ("fill-opacity", Some(s.fill_opacity().to_string())),
            ("fill-rule", Some(s.fill_rule().as_css().to_string())),
            ("stroke-opacity", Some(s.stroke_opacity().to_string())),
            ("stroke-miterlimit", Some(s.stroke_miterlimit().to_string())),
            ("paint-order", (s.paint_order() == PaintOrder::Stroke).then(|| "stroke".to_string())),
            ("stroke-linecap", Some(s.stroke_linecap().as_css().to_string())),
            ("stroke-linejoin", Some(s.stroke_linejoin().as_css().to_string())),
            (dasharray.0, Some(dasharray.1)),
            (dashoffset.0, Some(dashoffset.1)),
        ];
        if el.tag == "stop" {
            list.push(("stop-color", Some(paint_attr(s, &Paint::Color(s.stop_color())))));
            list.push(("stop-opacity", Some(s.stop_opacity().to_string())));
        }
        if !root {
            list.push(("visibility", Some(if s.visibility() == Visibility::Visible { "visible" } else { "hidden" }.into())));
        }
        list.extend(box_attrs(doc, node, s, root, rect));
        if matches!(el.tag.as_str(), "text" | "tspan" | "textPath" | "a") {
            list.extend(text_attrs(doc, node, s, text.get(&node)));
        }
        if src.boxes_only {
            list.retain(|(name, _)| !DRAWN.iter().any(|(drawn, _)| drawn == name));
            list.extend(DRAWN.map(|(name, value)| (name, value.map(str::to_string))));
            list.push(("id", Some(shape_id(doc, node))));
        }
        list
    });
    out.push('<');
    out.push_str(&el.tag);
    if root {
        out.push_str(" xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
        out.push_str(&format!(" width=\"{}\" height=\"{}\"", rect.w, rect.h));
    }
    for a in &el.attrs {
        let lname = a.name.to_ascii_lowercase();
        if root && matches!(lname.as_str(), "width" | "height" | "xmlns") {
            continue;
        }
        if skip.contains(&lname.as_str()) {
            continue;
        }
        if lname == "style" {
            let left = leftover_style(&a.value, styles.get(node), |p| skip.contains(&p) || overrides.iter().any(|(n, _)| *n == p));
            if !left.is_empty() {
                out.push_str(" style=\"");
                escape(&left, out);
                out.push('"');
            }
            continue;
        }
        if overrides.iter().any(|(n, _)| *n == lname) {
            continue;
        }
        out.push(' ');
        out.push_str(&a.name);
        out.push_str("=\"");
        escape(&a.value, out);
        out.push('"');
    }
    for (n, v) in &overrides {
        let Some(v) = v.as_ref().filter(|_| !skip.contains(n)) else { continue };
        out.push_str(&format!(" {n}=\""));
        escape(v, out);
        out.push('"');
    }
}

/// The inline declarations that no written attribute stands for, with `var()` resolved. In svg a `style` declaration beats the attribute.
pub(super) fn leftover_style(style: &str, computed: Option<&ComputedStyle>, written: impl Fn(&str) -> bool) -> String {
    let vars = computed.map_or_else(Default::default, ComputedStyle::custom_map);
    parse_declarations(style)
        .into_iter()
        .filter(|d| !d.name.starts_with("--") && !written(&d.name))
        .filter_map(|d| Some(format!("{}:{}", d.name, substitute_vars(&d.value, &vars)?)))
        .collect::<Vec<_>>()
        .join(";")
}

pub(crate) type SvgTexts = HashMap<NodeId, ve_layout::SvgText>;

/// The computed text properties of an svg element as the attributes usvg reads. The font is named by its file.
pub(super) fn text_attrs(doc: &Document, node: NodeId, s: &ComputedStyle, text: Option<&ve_layout::SvgText>) -> Vec<(&'static str, Option<String>)> {
    let own = doc.children(node).iter().any(|&c| matches!(&doc.node(c).kind, NodeKind::Text(t) if !t.trim().is_empty()));
    if own && text.is_none_or(|t| t.fonts.is_empty() || t.synthetic) {
        record("font-family", &s.font_family().join(", "), "svg text with no font of its own for this family, weight and style is not supported");
    }
    if s.text_transform() != Default::default() {
        record("text-transform", s.text_transform().as_css(), "text-transform on svg text is not supported");
    }
    let decoration = s.computed_text("text-decoration-line").filter(|d| d != "none");
    vec![
        ("font-family", text.map(|t| t.fonts.iter().map(|f| ve_image::svg_font_name(f.blob_id, f.index)).collect::<Vec<_>>().join(", "))),
        ("font-size", Some(s.font_size().to_string())),
        ("font-weight", None),
        ("font-style", None),
        ("font-stretch", None),
        ("font", None),
        ("font-variation-settings", text.map(|t| t.variations.clone())),
        ("letter-spacing", Some(s.letter_spacing().to_string())),
        ("word-spacing", Some(s.word_spacing().to_string())),
        ("text-anchor", Some(s.text_anchor().as_css().to_string())),
        ("dominant-baseline", Some(s.dominant_baseline().as_css().to_string())),
        ("text-decoration", decoration),
    ]
}

/// The computed values of the svg presentation attributes that are also box properties, as the attributes usvg reads; `None`
/// leaves the attribute out. The outer `<svg>` draws its opacity, filter, mask and a css clip shape as a box, and keeps its
/// own `transform` attribute.
pub(super) fn box_attrs(doc: &Document, node: NodeId, s: &ComputedStyle, root: bool, rect: Rect) -> Vec<(&'static str, Option<String>)> {
    let clip = match s.clip_path() {
        Some(typed::ClipPath::Css(css::ClipPath::Url(u))) => Some(format!("url({})", u.url)),
        Some(c) if !root => {
            record("clip-path", &convert::clip_text(c), "a css clip-path shape on an svg element is not supported");
            None
        }
        _ => None,
    };
    let mask = match s.mask_image().as_slice() {
        [css::Image::Url(u)] if !root => Some(format!("url({})", u.url)),
        _ => None,
    };
    let mut list = vec![("clip-path", clip), ("mask", mask)];
    if root {
        list.extend([("opacity", None), ("filter", None)]);
        return list;
    }
    list.push(("opacity", (s.opacity() < 1.0).then(|| s.opacity().clamp(0.0, 1.0).to_string())));
    let filter = match s.filter().as_slice() {
        [] => None,
        [typed::FilterOp::Url(id)] => Some(format!("url(#{id})")),
        _ => {
            record("filter", "", "a css filter function on an svg element is not supported");
            None
        }
    };
    list.push(("filter", filter));
    let moved = s.translate().is_some() || s.rotate().is_some() || s.scale().is_some();
    let attribute = doc.get_attribute(node, "transform").and_then(typed::svg_transform);
    let from_attribute = !moved
        && attribute.is_some_and(|m| matches!(s.transform().as_slice(), [typed::TransformOp::Matrix { a, b, c, d, e, f }] if [*a, *b, *c, *d, *e, *f] == m));
    if from_attribute {
        return list;
    }
    let transform = if moved || !s.transform().is_empty() {
        match convert::matrix(s, rect).flatten().as_affine() {
            Some([a, b, c, d, e, f]) => Some(format!("matrix({a} {b} {c} {d} {e} {f})")),
            None => {
                ve_dom::diag::unsupported("transform", "3d", "projective 3D transform on an inline SVG child is not supported");
                None
            }
        }
    } else {
        None
    };
    list.push(("transform", transform));
    list
}

/// Serialises an `<svg>` subtree. Computed fill, stroke and stroke-* values replace the presentation attributes. `skip` names
/// attributes and style properties to leave out of `node` itself (not of its children).
pub(super) fn write_svg(src: &SvgSource, node: NodeId, root: bool, rect: Rect, skip: &[&str], out: &mut String) {
    let SvgSource { doc, styles, .. } = *src;
    match &doc.node(node).kind {
        NodeKind::Text(t) => escape(t, out),
        NodeKind::Element(el) => {
            if !root && styles.get(node).is_some_and(|s| s.display() == typed::Display::None) {
                return;
            }
            write_open(src, node, el, root, rect, skip, out);
            out.push('>');
            for c in doc.children(node) {
                write_svg(src, *c, false, rect, &[], out);
            }
            out.push_str("</");
            out.push_str(&el.tag);
            out.push('>');
        }
        _ => {}
    }
}

/// The ids an element names with `url(#id)` or `href="#id"`, in its attributes or its computed style.
pub(super) fn named_ids(doc: &Document, styles: &StyleMap, node: NodeId) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    if let Some(el) = doc.element(node) {
        for a in &el.attrs {
            if (a.name == "href" || a.name == "xlink:href") && a.value.starts_with('#') {
                ids.push(a.value[1..].to_string());
            }
            let mut rest = a.value.as_str();
            while let Some(at) = rest.find("url(") {
                rest = &rest[at..];
                let end = rest.find(')').map_or(rest.len(), |e| e + 1);
                ids.extend(svgmask::url_id(&rest[..end]).map(str::to_string));
                rest = &rest[end..];
            }
        }
    }
    if let Some(s) = styles.get(node) {
        for p in [s.fill(), s.stroke()] {
            if let Paint::Url(u) = p {
                ids.extend(u.strip_prefix('#').map(str::to_string));
            }
        }
        for f in s.filter() {
            if let typed::FilterOp::Url(id) = f {
                ids.push(id.clone());
            }
        }
        for i in s.mask_image() {
            if let css::Image::Url(u) = i {
                ids.extend(u.url.strip_prefix('#').map(str::to_string));
            }
        }
        if let Some(typed::ClipPath::Css(css::ClipPath::Url(u))) = s.clip_path() {
            ids.extend(u.url.strip_prefix('#').map(str::to_string));
        }
    }
    ids
}

/// Every element outside `root` that `root`'s subtree names, and what those name in turn, in document order.
pub(super) fn referenced(doc: &Document, styles: &StyleMap, root: NodeId) -> Vec<NodeId> {
    let inside: HashSet<&str> = doc.descendants(root).into_iter().filter_map(|n| doc.get_attribute(n, "id")).collect();
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    let mut todo = vec![root];
    while let Some(n) = todo.pop() {
        for d in doc.descendants(n) {
            for id in named_ids(doc, styles, d) {
                if inside.contains(id.as_str()) || !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(t) = doc.get_element_by_id(&id) {
                    out.push(t);
                    todo.push(t);
                }
            }
        }
    }
    out.sort();
    let all = out.clone();
    out.retain(|t| !has_ancestor_in(doc, &all, *t));
    out
}

pub(super) fn has_ancestor_in(doc: &Document, list: &[NodeId], node: NodeId) -> bool {
    let mut cur = doc.parent(node);
    while let Some(p) = cur {
        if list.contains(&p) {
            return true;
        }
        cur = doc.parent(p);
    }
    false
}

/// The `<defs>` an svg picture of `node`'s subtree needs: every element it names that lies outside it. Empty when it names none.
pub(super) fn defs_for(src: &SvgSource, node: NodeId, rect: Rect) -> String {
    let refs = referenced(src.doc, src.styles, node);
    if refs.is_empty() {
        return String::new();
    }
    let mut out = String::from("<defs>");
    for r in refs {
        write_svg(src, r, false, rect, &[], &mut out);
    }
    out.push_str("</defs>");
    out
}
