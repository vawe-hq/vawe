//! An svg `<mask>` element as the content of a mask group: for an html box that names it in `mask-image`, and for a direct child
//! of an inline svg that names it in its `mask` attribute. usvg resolves the mask region and type in the element's user space;
//! the mask's children are drawn as an svg picture, through a luminance filter unless the mask works on alpha.

use super::{Builder, upright, write_svg};
use crate::convert::record;
use crate::transform3d::Homography;
use crate::{Affine, Clip, CornerRadii, DisplayItem, Filter, LayerParams, Projection, Rect, svgfilter};
use std::collections::HashSet;
use ve_dom::{Document, NodeId};
use ve_layout::BoxId;
use ve_style::typed::{MaskMode, Paint, StyleMap};

/// The mask of one element as usvg reads it.
pub(super) struct Resolved {
    /// The mask region in the element's user space.
    region: usvg::NonZeroRect,
    luminance: bool,
    /// The element's object bounding box in its user space, for `maskContentUnits="objectBoundingBox"`.
    bbox: Option<usvg::NonZeroRect>,
    /// The element's user space to the svg's pixels.
    to_svg: [f64; 6],
    pub opacity: f32,
}

fn find_masked(g: &usvg::Group) -> Option<&usvg::Group> {
    if g.mask().is_some() {
        return Some(g);
    }
    g.children().iter().find_map(|n| match n {
        usvg::Node::Group(inner) => find_masked(inner),
        _ => None,
    })
}

/// What usvg makes of the first masked element of `markup`.
pub(super) fn resolve(markup: &str) -> Result<Resolved, String> {
    let tree = usvg::Tree::from_str(markup, &usvg::Options::default()).map_err(|e| format!("the mask markup does not parse: {e}"))?;
    let g = find_masked(tree.root()).ok_or("the mask reference names no <mask> element with content")?;
    let m = g.mask().ok_or("no mask")?;
    if m.mask().is_some() {
        return Err("a <mask> with a mask of its own is not supported".into());
    }
    let t = g.abs_transform();
    Ok(Resolved {
        region: m.rect(),
        luminance: m.kind() == usvg::MaskType::Luminance,
        bbox: g.bounding_box().to_non_zero_rect(),
        to_svg: [t.sx as f64, t.ky as f64, t.kx as f64, t.sy as f64, t.tx as f64, t.ty as f64],
        opacity: g.opacity().get(),
    })
}

/// The id a `url(#id)` names.
pub(super) fn url_id(value: &str) -> Option<&str> {
    value.trim().strip_prefix("url(")?.strip_suffix(')')?.trim().trim_matches(['"', '\'']).strip_prefix('#')
}

/// `<filter>` markup whose one primitive chain turns a picture into its luminance times its alpha, in sRGB as a mask is, over
/// `area` in page pixels.
fn luminance_filter(area: Rect) -> Result<svgfilter::SvgFilter, String> {
    let markup = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='1' height='1'><filter id='l' filterUnits='userSpaceOnUse' x='{}' y='{}' width='{}' height='{}' color-interpolation-filters='sRGB'><feColorMatrix type='matrix' values='0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0.2126 0.7152 0.0722 0 0'/><feComposite in2='SourceAlpha' operator='arithmetic' k1='1'/></filter><rect width='1' height='1' filter='url(#l)'/></svg>",
        area.x, area.y, area.w.max(1.0), area.h.max(1.0)
    );
    svgfilter::resolve(&markup, (0.0, 0.0)).map(|(f, _)| f)
}

/// Every element outside `root` that `root`'s subtree names with `url(#id)` or `href="#id"`, and what those name in turn.
fn referenced(doc: &Document, styles: &StyleMap, root: NodeId) -> Vec<NodeId> {
    let inside: HashSet<NodeId> = doc.descendants(root).into_iter().collect();
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut todo = vec![root];
    while let Some(n) = todo.pop() {
        for d in doc.descendants(n) {
            let mut ids: Vec<String> = Vec::new();
            if let Some(el) = doc.element(d) {
                for a in &el.attrs {
                    if (a.name == "href" || a.name == "xlink:href") && a.value.starts_with('#') {
                        ids.push(a.value[1..].to_string());
                    }
                    let mut rest = a.value.as_str();
                    while let Some(at) = rest.find("url(") {
                        rest = &rest[at..];
                        let end = rest.find(')').map_or(rest.len(), |e| e + 1);
                        ids.extend(url_id(&rest[..end]).map(str::to_string));
                        rest = &rest[end..];
                    }
                }
            }
            if let Some(s) = styles.get(d) {
                for p in [s.fill(), s.stroke()] {
                    if let Paint::Url(u) = p {
                        ids.extend(u.strip_prefix('#').map(str::to_string));
                    }
                }
            }
            for id in ids {
                if let Some(t) = doc.get_element_by_id(&id)
                    && !inside.contains(&t)
                    && seen.insert(t)
                {
                    out.push(t);
                    todo.push(t);
                }
            }
        }
    }
    out
}

impl Builder<'_> {
    /// The `<defs>` an svg picture of `node`'s subtree needs: every element it names that lies outside it.
    fn defs_for(&self, doc: &Document, node: NodeId, rect: Rect) -> String {
        let mut out = String::from("<defs>");
        for r in referenced(doc, self.styles, node) {
            write_svg(doc, self.styles, r, false, rect, &[], &mut out);
        }
        out.push_str("</defs>");
        out
    }

    /// The items that draw `mask` into a mask group, as an svg picture at `at` in page pixels. `luminance` overrides the mask's
    /// own type; the luminance filter runs in the plane of `owner`.
    #[allow(clippy::too_many_arguments)]
    fn mask_items(&self, doc: &Document, owner: BoxId, mask: NodeId, r: &Resolved, luminance: Option<bool>, at: Rect, view_box: Option<Rect>, layout_rect: Rect) -> Vec<DisplayItem> {
        let node = self.layout.get(owner).node;
        if doc.descendants(mask).into_iter().skip(1).any(|d| ["mask", "filter"].iter().any(|a| doc.get_attribute(d, a).is_some_and(|v| v.contains("url(")))) {
            record("mask", "", "a mask or filter on an element inside a <mask> is not supported");
            return vec![];
        }
        let mut content = String::new();
        for c in doc.children(mask) {
            write_svg(doc, self.styles, *c, false, layout_rect, &[], &mut content);
        }
        let content_obb = doc.get_attribute(mask, "maskContentUnits").is_some_and(|u| u.trim() == "objectBoundingBox");
        if content_obb {
            let Some(b) = r.bbox else {
                record("mask", "", "a <mask> with objectBoundingBox content on an element with no size is not supported");
                return vec![];
            };
            content = format!("<g transform=\"matrix({} 0 0 {} {} {})\">{content}</g>", b.width(), b.height(), b.x(), b.y());
        }
        let [a, b, c, d, e, f] = r.to_svg;
        let reg = r.region;
        let view = view_box.map_or_else(String::new, |v| format!(" viewBox=\"{} {} {} {}\"", v.x, v.y, v.w, v.h));
        let markup = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{}\" height=\"{}\"{view}>{}<clipPath id=\"vawe-mask-region\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath><g transform=\"matrix({a} {b} {c} {d} {e} {f})\"><g clip-path=\"url(#vawe-mask-region)\">{content}</g></g></svg>",
            at.w,
            at.h,
            self.defs_for(doc, mask, layout_rect),
            reg.x(),
            reg.y(),
            reg.width(),
            reg.height(),
        );
        let picture = DisplayItem::Svg { node, rect: at, markup: markup.into() };
        let clip = DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: at, radii: CornerRadii::default() }), ..LayerParams::default() });
        if !luminance.unwrap_or(r.luminance) {
            return vec![clip, picture, DisplayItem::PopLayer];
        }
        let filter = match luminance_filter(at) {
            Ok(f) => f,
            Err(reason) => {
                record("mask", "", &reason);
                return vec![];
            }
        };
        let mut items = vec![clip];
        let turned = !upright(&self.screen_of(Some(owner)));
        if turned {
            let identity = Homography::from_affine(Affine::IDENTITY.0);
            items.push(DisplayItem::PushLayer(LayerParams { projection: Some(Projection { matrix: identity.0, bounds: at }), ..LayerParams::default() }));
        }
        items.push(DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Svg(filter)], ..LayerParams::default() }));
        items.push(picture);
        items.push(DisplayItem::PopLayer);
        if turned {
            items.push(DisplayItem::PopLayer);
        }
        items.push(DisplayItem::PopLayer);
        items
    }

    /// The mask group content of `mask-image: url(#id)` on an html box: the mask's user space is the border box, with its
    /// origin at the box's top left corner, as for an svg filter on an html element.
    pub(super) fn html_svg_mask(&self, id: BoxId, mask_id: &str, mode: MaskMode) -> Vec<DisplayItem> {
        let shown = format!("url(#{mask_id})");
        let Some(doc) = self.doc else {
            record("mask-image", &shown, "the page has no document to find the mask in");
            return vec![];
        };
        let Some(mask) = doc.get_element_by_id(mask_id).filter(|n| doc.tag(*n) == Some("mask")) else {
            record("mask-image", &shown, &format!("no <mask id=\"{mask_id}\"> in the page"));
            return vec![];
        };
        let rect = self.rect_of(id);
        let (w, h) = (rect.w.max(1.0), rect.h.max(1.0));
        let mut def = String::new();
        write_svg(doc, self.styles, mask, false, rect, &[], &mut def);
        let probe = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">{}<defs>{def}</defs><rect width=\"{w}\" height=\"{h}\" mask=\"url(#{mask_id})\"/></svg>",
            self.defs_for(doc, mask, rect)
        );
        let r = match resolve(&probe) {
            Ok(r) => r,
            Err(reason) => {
                record("mask-image", &shown, &reason);
                return vec![];
            }
        };
        let reg = r.region;
        let (x0, y0) = (reg.x().min(0.0), reg.y().min(0.0));
        let (x1, y1) = (reg.right().max(w), reg.bottom().max(h));
        let view = Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
        let at = Rect { x: rect.x + view.x, y: rect.y + view.y, w: view.w, h: view.h };
        let luminance = match mode {
            MaskMode::MatchSource => None,
            MaskMode::Luminance => Some(true),
            MaskMode::Alpha => Some(false),
        };
        self.mask_items(doc, id, mask, &r, luminance, at, Some(view), rect)
    }

    /// A direct child of an inline svg masked by its `mask` attribute: `probe` is the svg with the child as it is, `plain` without
    /// its mask and opacity.
    pub(super) fn svg_child_mask(&self, svg: BoxId, rect: Rect, mask_id: &str, probe: &str, plain: String) -> Vec<DisplayItem> {
        let shown = format!("url(#{mask_id})");
        let Some(doc) = self.doc else { return vec![] };
        let Some(mask) = doc.get_element_by_id(mask_id).filter(|n| doc.tag(*n) == Some("mask")) else {
            record("mask", &shown, &format!("no <mask id=\"{mask_id}\"> in the page"));
            return vec![];
        };
        let r = match resolve(probe) {
            Ok(r) => r,
            Err(reason) => {
                record("mask", &shown, &reason);
                return vec![];
            }
        };
        let node = self.layout.get(svg).node;
        let clip = Some(Clip::Rect { rect, radii: CornerRadii::default() });
        let mut items = vec![
            DisplayItem::PushLayer(LayerParams { clip: clip.clone(), ..LayerParams::default() }),
            DisplayItem::PushLayer(LayerParams { opacity: r.opacity, isolate: true, clip: clip.clone(), ..LayerParams::default() }),
            DisplayItem::Svg { node, rect, markup: plain.into() },
            DisplayItem::PushLayer(LayerParams { blend: crate::BlendMode::DestinationIn, isolate: true, clip, ..LayerParams::default() }),
        ];
        items.extend(self.mask_items(doc, svg, mask, &r, None, rect, None, rect));
        items.extend([DisplayItem::PopLayer, DisplayItem::PopLayer, DisplayItem::PopLayer]);
        items
    }
}
