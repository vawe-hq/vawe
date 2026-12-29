//! The boxes a script reads, in the space of the viewport: through the transform of the box and of every ancestor.

use ve_dom::{Document, NodeId};
use ve_layout::{BoxId, BoxKind, LayoutTree, Rect};
use ve_style::typed::{LengthPercentage, Origin, Overflow, Position, StyleMap, TransformOp, origin_text, transform_text};

use crate::ImageCache;
use crate::build::{SvgSource, boxes_markup, load_svg_fonts, plane, shape_id};
use crate::convert::functions_matrix;
use crate::transform3d::Mat4;

pub type Quad = [(f64, f64); 4];

fn corners(x: f32, y: f32, w: f32, h: f32) -> Quad {
    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|(x, y)| (x as f64, y as f64))
}

/// The corners of `r`, a rect in the plane of box `id`, in order around it.
fn quad(layout: &LayoutTree, styles: &StyleMap, id: BoxId, r: Rect) -> Quad {
    through_ancestors(layout, styles, id, corners(r.x, r.y, r.w, r.h))
}

fn through_ancestors(layout: &LayoutTree, styles: &StyleMap, id: BoxId, corners: Quad) -> Quad {
    up_to(layout, styles, id, None, corners)
}

/// `corners` in the plane of box `id`, through its transform and those of its ancestors below `end`.
fn up_to(layout: &LayoutTree, styles: &StyleMap, id: BoxId, end: Option<BoxId>, mut corners: Quad) -> Quad {
    let mut cur = Some(id);
    while let Some(id) = cur.filter(|id| Some(*id) != end) {
        let b = layout.get(id);
        if let Some(s) = (b.kind != BoxKind::Text).then(|| styles.get(b.node)).flatten() {
            let m = plane(layout, styles, id, s);
            if m != Mat4::IDENTITY {
                corners = corners.map(|(x, y)| {
                    let [px, py, _] = m.project(x, y);
                    (px, py)
                });
            }
        }
        cur = b.parent;
    }
    corners
}

/// The upright rect around a quad.
pub fn bounds(corners: Quad) -> Rect {
    let (xs, ys) = (corners.map(|c| c.0), corners.map(|c| c.1));
    let (x0, y0) = (xs.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::INFINITY, f64::min));
    let (x1, y1) = (xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    Rect { x: x0 as f32, y: y0 as f32, w: (x1 - x0) as f32, h: (y1 - y0) as f32 }
}

/// The four corners of the border box, in order around it.
pub fn client_quad(layout: &LayoutTree, styles: &StyleMap, node: NodeId) -> Option<Quad> {
    let id = layout.box_of(node)?;
    Some(quad(layout, styles, id, layout.get(id).rect))
}

/// `scrollWidth` and `scrollHeight` before rounding: the padding box of `node`, grown right and down to what overflows it.
pub fn scroll_size(layout: &LayoutTree, styles: &StyleMap, node: NodeId) -> Option<(f32, f32)> {
    let id = layout.box_of(node)?;
    let b = layout.get(id);
    let (left, top) = (b.rect.x + b.border.left, b.rect.y + b.border.top);
    let mut size = (b.rect.w - b.border.left - b.border.right, b.rect.h - b.border.top - b.border.bottom);
    let holds_absolute = styles.get(node).is_some_and(|s| s.position() != Position::Static);
    let mut open: Vec<(BoxId, bool)> = b.children.iter().map(|c| (*c, holds_absolute)).collect();
    while let Some((child, held)) = open.pop() {
        let c = layout.get(child);
        let style = (c.kind != BoxKind::Text).then(|| styles.get(c.node)).flatten();
        let position = style.map_or(Position::Static, |s| s.position());
        if position == Position::Fixed || (position == Position::Absolute && !held) {
            continue;
        }
        let reach = bounds(up_to(layout, styles, child, Some(id), corners(c.rect.x, c.rect.y, c.rect.w, c.rect.h)));
        size = (size.0.max(reach.x + reach.w - left), size.1.max(reach.y + reach.h - top));
        if style.is_none_or(|s| s.overflow_x() == Overflow::Visible && s.overflow_y() == Overflow::Visible) {
            open.extend(c.children.iter().map(|c| (*c, held || position != Position::Static)));
        }
    }
    Some(size)
}

/// The last inline svg a script read a shape of, parsed, with the markup it came from.
#[derive(Default)]
pub struct SvgShapes(Option<(String, usvg::Tree)>);

impl SvgShapes {
    /// The corners of the fill box of `node`, an element inside an inline `<svg>`; `None` for one that has no shape.
    pub fn client_quad(&mut self, layout: &LayoutTree, styles: &StyleMap, doc: &Document, files: &ImageCache, node: NodeId) -> Option<Quad> {
        let svg = std::iter::successors(doc.parent(node), |n| doc.parent(*n)).find(|n| layout.box_of(*n).is_some())?;
        let id = layout.box_of(svg)?;
        let b = layout.get(id);
        if b.kind != BoxKind::Svg {
            return None;
        }
        let markup = boxes_markup(&SvgSource { doc, styles, text: &layout.svg_text, boxes_only: true }, svg, b.rect);
        if self.0.as_ref().is_none_or(|(seen, _)| *seen != markup) {
            load_svg_fonts(layout, files);
            let tree = usvg::Tree::from_str(&markup, &files.svg_options()).ok()?;
            self.0 = Some((markup, tree));
        }
        let shape = self.0.as_ref()?.1.node_by_id(&shape_id(doc, node))?;
        let (own, m) = (shape.bounding_box(), shape.abs_transform());
        let to_page = |(x, y): (f64, f64)| {
            let at = |a: f32, b: f32, c: f32, edge: f32| f64::from(a) * x + f64::from(b) * y + f64::from(c) + f64::from(edge);
            (at(m.sx, m.kx, m.tx, b.rect.x), at(m.ky, m.sy, m.ty, b.rect.y))
        };
        Some(through_ancestors(layout, styles, id, corners(own.x(), own.y(), own.width(), own.height()).map(to_page)))
    }
}

/// The `getComputedStyle` text of a property that needs the box: `transform` as one matrix, an origin in pixels. `None` for any other.
pub fn resolved_text(layout: &LayoutTree, styles: &StyleMap, node: NodeId, name: &str) -> Option<String> {
    let rect = layout.get(layout.box_of(node)?).rect;
    let style = styles.get(node)?;
    let pixels = |o: Origin| origin_text(Origin { x: LengthPercentage::px(o.x.resolve(rect.w)), y: LengthPercentage::px(o.y.resolve(rect.h)), z: o.z });
    match name {
        "transform" if style.transform().is_empty() => None,
        "transform" => Some(transform_text(&[one_function(&functions_matrix(style.transform(), rect))])),
        "transform-origin" => Some(pixels(style.transform_origin())),
        "perspective-origin" => Some(pixels(style.perspective_origin())),
        _ => None,
    }
}

fn one_function(m: &Mat4) -> TransformOp {
    let v = m.0.map(|v| v as f32);
    let flat = [v[2], v[3], v[6], v[7], v[8], v[9], v[11], v[14]].iter().all(|c| *c == 0.0) && v[10] == 1.0 && v[15] == 1.0;
    if flat { TransformOp::Matrix { a: v[0], b: v[1], c: v[4], d: v[5], e: v[12], f: v[13] } } else { TransformOp::Matrix3d(v) }
}

/// The box on each line of the UTF-16 units `part` of text node `node`, whose text is `source`.
pub fn client_text_rects(layout: &LayoutTree, styles: &StyleMap, node: NodeId, source: &str, part: (usize, usize)) -> Vec<Rect> {
    let Some(id) = layout.box_of(node) else { return Vec::new() };
    let rects = layout.get(id).text.iter().flat_map(|t| t.part_rects(source, part.0, part.1));
    rects.map(|r| bounds(quad(layout, styles, id, r))).collect()
}
