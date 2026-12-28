//! LayoutTree + StyleMap to DisplayList: paint order (stacking contexts, z-index), decorations and effect layers.

mod mask;
mod svgmask;

use crate::border::{self, Edge};
use crate::convert::{self, record};
use crate::decoration::{self, Decoration, Layer};
use crate::image as geo;
use crate::planes::{self, Plane};
use crate::transform3d::{Homography, Mat4};
use crate::{
    Affine, Backdrop, BlendMode, Brush, Clip, Corner, CornerRadii, DisplayItem, DisplayList, Filter, Image, ImageCache, LayerParams, Projection, RasterImage,
    svgfilter,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ve_dom::{Document, NodeId, NodeKind};
use ve_layout::{BoxId, BoxKind, Edges, LayoutTree, Rect, Symbol, SymbolShape};
use ve_style::typed::{
    self, BackfaceVisibility, BackgroundClip, BackgroundRepeat, BackgroundSize, BorderStyle, ColorValue, ComputedStyle, Isolation, LengthPercentage, Offset2,
    Overflow, Paint, PaintOrder, Position, RepeatAxis, StyleMap, TransformStyle, Visibility, css,
};
use ve_style::{Rgba, parse_declarations, substitute_vars};

/// Filter Effects 2: `will-change` of these makes a backdrop root, whatever their value is.
const BACKDROP_ROOTS: &[&str] = &["opacity", "filter", "backdrop-filter", "mask", "mask-image", "clip-path", "mix-blend-mode"];

/// What a box decoration is painted in: a border box, or one line of an inline box that wraps, cut where the lines break
/// (`box-decoration-break: slice`).
struct Frame {
    rect: Rect,
    radii: CornerRadii,
    /// The lines joined end to end, which background images are laid over.
    strip: Rect,
    first: bool,
    last: bool,
}

impl Frame {
    /// The widths this frame has of `edges`: none on a side a line break cuts.
    fn cut(&self, edges: Edges) -> Edges {
        Edges { left: if self.first { edges.left } else { 0.0 }, right: if self.last { edges.right } else { 0.0 }, ..edges }
    }
}

fn wrapped_frames(lines: &[Rect], s: &ComputedStyle) -> Vec<Frame> {
    let total: f32 = lines.iter().map(|l| l.w).sum();
    let mut before = 0.0;
    let frames = lines.iter().enumerate().map(|(n, &rect)| {
        let strip = Rect { x: rect.x - before, w: total, ..rect };
        before += rect.w;
        let (first, last) = (n == 0, n + 1 == lines.len());
        let (r, none) = (convert::radii(s, rect.w, rect.h), CornerRadii::default());
        let (left, right) = (if first { r } else { none }, if last { r } else { none });
        let radii = CornerRadii { top_left: left.top_left, bottom_left: left.bottom_left, top_right: right.top_right, bottom_right: right.bottom_right };
        Frame { rect, radii, strip, first, last }
    });
    frames.filter(|f| f.rect.w > 0.0 && f.rect.h > 0.0).collect()
}

/// Display list without inline svg markup (an `<svg>` box draws nothing).
/// The 3D map of the plane of box `id` (style `s`) to its parent's: the parent's `perspective`, then `transform` about its origin.
fn plane(layout: &LayoutTree, styles: &StyleMap, id: BoxId, s: &ComputedStyle) -> Mat4 {
    if layout.get(id).kind == BoxKind::Inline {
        return Mat4::IDENTITY;
    }
    let rect = layout.get(id).rect;
    let o = s.transform_origin();
    let (px, py, pz) = ((rect.x + o.x.resolve(rect.w)) as f64, (rect.y + o.y.resolve(rect.h)) as f64, o.z as f64);
    let own = Mat4::translate(px, py, pz).mul(&convert::matrix(s, rect)).mul(&Mat4::translate(-px, -py, -pz));
    let Some(parent) = layout.get(id).parent else { return own };
    let parent_style = (layout.get(parent).kind != BoxKind::Text).then(|| styles.get(layout.get(parent).node)).flatten();
    let Some((d, po)) = parent_style.and_then(|ps| ps.perspective().map(|d| (d, ps.perspective_origin()))) else { return own };
    let pr = layout.get(parent).rect;
    let (ox, oy) = ((pr.x + po.x.resolve(pr.w)) as f64, (pr.y + po.y.resolve(pr.h)) as f64);
    Mat4::translate(ox, oy, 0.0).mul(&Mat4::perspective(d as f64)).mul(&Mat4::translate(-ox, -oy, 0.0)).mul(&own)
}

/// `element.getBoundingClientRect()`: the bounds of the border box mapped through its own and every ancestor's transform.
pub fn client_rect(layout: &LayoutTree, styles: &StyleMap, node: NodeId) -> Option<Rect> {
    let first = layout.box_of(node)?;
    let r = layout.get(first).rect;
    let mut corners = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)].map(|(x, y)| (x as f64, y as f64));
    let mut cur = Some(first);
    while let Some(id) = cur {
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
    let (xs, ys) = (corners.map(|c| c.0), corners.map(|c| c.1));
    let (x0, y0) = (xs.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::INFINITY, f64::min));
    let (x1, y1) = (xs.iter().copied().fold(f64::NEG_INFINITY, f64::max), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    Some(Rect { x: x0 as f32, y: y0 as f32, w: (x1 - x0) as f32, h: (y1 - y0) as f32 })
}

pub fn build_display_list(layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32) -> DisplayList {
    Builder::new(None, layout, styles, width, height).run()
}

pub fn build_display_list_with_doc(doc: &Document, layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32) -> DisplayList {
    Builder::new(Some(doc), layout, styles, width, height).run()
}

/// As `build_display_list_with_doc`, with the pixels of the `<canvas>` elements that a script drew on.
pub fn build_display_list_with_images(
    doc: &Document,
    layout: &LayoutTree,
    styles: &StyleMap,
    width: u32,
    height: u32,
    images: &HashMap<NodeId, Arc<RasterImage>>,
) -> DisplayList {
    let mut b = Builder::new(Some(doc), layout, styles, width, height);
    b.images = Some(images);
    b.run()
}

/// As `build_display_list_with_images`, and the files of the page too (`<img>`, `background-image: url()`, svg `<image>`),
/// for an output of `device_scale` device pixels per page pixel.
#[allow(clippy::too_many_arguments)]
pub fn build_display_list_with_files(
    doc: &Document,
    layout: &LayoutTree,
    styles: &StyleMap,
    width: u32,
    height: u32,
    canvases: &HashMap<NodeId, Arc<RasterImage>>,
    files: Arc<ImageCache>,
    device_scale: f32,
) -> DisplayList {
    let mut b = Builder::new(Some(doc), layout, styles, width, height);
    b.images = Some(canvases);
    b.files = files;
    b.device_scale = device_scale;
    b.run()
}

struct Builder<'a> {
    doc: Option<&'a Document>,
    layout: &'a LayoutTree,
    styles: &'a StyleMap,
    width: u32,
    height: u32,
    items: Vec<DisplayItem>,
    canvas_source: Option<BoxId>,
    files: Arc<ImageCache>,
    device_scale: f32,
    layers: RefCell<HashMap<BoxId, Option<LayerParams>>>,
    blends: RefCell<HashMap<BoxId, bool>>,
    images: Option<&'a HashMap<NodeId, Arc<RasterImage>>>,
    /// The accumulated 3D map of each plane of a preserve-3d context, which replaces its own `plane`.
    overrides: RefCell<HashMap<BoxId, Mat4>>,
    /// The planes of every preserve-3d context: they paint only when their context emits them.
    members: HashSet<BoxId>,
    emitting: Option<BoxId>,
}

enum Flow {
    Decor(BoxId),
    Atomic(BoxId),
}

#[derive(Default)]
struct Gathered {
    flow: Vec<Flow>,
    neg: Vec<(i32, BoxId)>,
    pos: Vec<(i32, BoxId)>,
}

/// A list marker's shape on whole pixels, as Blink's `PaintSymbol` draws it: a circle is a 1px line on the ellipse.
fn symbol_item(symbol: Symbol, color: Rgba) -> DisplayItem {
    let r = symbol.rect;
    let (x, y) = (r.x.round(), r.y.round());
    let rect = Rect { x, y, w: (r.x + r.w).round() - x, h: (r.y + r.h).round() - y };
    let brush = Brush::Solid(color);
    match symbol.shape {
        SymbolShape::Disc => DisplayItem::FillRect { rect, radii: CornerRadii::circular(rect.w / 2.0), brush },
        SymbolShape::Square => DisplayItem::FillRect { rect, radii: CornerRadii::default(), brush },
        SymbolShape::Circle => {
            // `StrokeRect` draws inside its rect.
            let outer = Rect { x: rect.x - 0.5, y: rect.y - 0.5, w: rect.w + 1.0, h: rect.h + 1.0 };
            DisplayItem::StrokeRect { rect: outer, radii: CornerRadii::circular(outer.w / 2.0), width: 1.0, brush }
        }
    }
}

impl<'a> Builder<'a> {
    fn new(doc: Option<&'a Document>, layout: &'a LayoutTree, styles: &'a StyleMap, width: u32, height: u32) -> Self {
        Builder {
            doc,
            layout,
            styles,
            width,
            height,
            items: Vec::new(),
            canvas_source: None,
            images: None,
            files: ImageCache::without_files(),
            device_scale: 1.0,
            layers: Default::default(),
            blends: Default::default(),
            overrides: Default::default(),
            members: HashSet::new(),
            emitting: None,
        }
    }

    /// The style of an element box. A text box has none: its element owns the style.
    fn style(&self, id: BoxId) -> Option<&'a ComputedStyle> {
        let b = self.layout.get(id);
        if b.kind == BoxKind::Text { None } else { self.styles.get(b.node) }
    }

    /// The style a text box inherits: that of the nearest element box above it.
    fn owner_style(&self, id: BoxId) -> Option<&'a ComputedStyle> {
        let mut cur = Some(id);
        while let Some(b) = cur {
            if let Some(s) = self.style(b) {
                return Some(s);
            }
            cur = self.layout.get(b).parent;
        }
        None
    }

    /// The decorations that reach a text box: those of every ancestor up to the first box that stops propagation (an atomic
    /// inline or an out-of-flow box takes its own and passes none down), outermost first.
    fn decorations(&self, text: BoxId) -> Vec<Decoration> {
        let mut out = Vec::new();
        // Blink draws no decoration line under an ellipsis, the one text box whose node is an element.
        if self.doc.is_some_and(|d| d.element(self.layout.get(text).node).is_some()) {
            return out;
        }
        let mut cur = self.layout.get(text).parent;
        while let Some(b) = cur {
            if let Some(s) = self.style(b) {
                if !s.text_decoration_line().is_none() {
                    out.push(Decoration {
                        line: s.text_decoration_line(),
                        style: s.text_decoration_style(),
                        color: s.resolve_color(s.text_decoration_color()),
                        thickness: s.text_decoration_thickness(),
                        offset: s.text_underline_offset(),
                        skip_ink: s.text_decoration_skip_ink(),
                    });
                }
                let atomic =
                    matches!(s.display(), typed::Display::InlineBlock | typed::Display::InlineFlex | typed::Display::InlineGrid | typed::Display::InlineTable);
                if atomic || matches!(s.position(), Position::Absolute | Position::Fixed) {
                    break;
                }
            }
            cur = self.layout.get(b).parent;
        }
        out.reverse();
        out
    }

    fn text_color(&self, id: BoxId) -> Rgba {
        self.owner_style(id).map_or(Rgba::BLACK, |s| s.resolve_color(s.text_fill_color()))
    }

    fn background_color(s: &ComputedStyle) -> Rgba {
        s.resolve_color(s.background_color())
    }

    fn run(mut self) -> DisplayList {
        let mut background = Rgba::TRANSPARENT;
        if self.files.reads_files() {
            self.items.push(DisplayItem::Resources(self.files.clone()));
        }
        if let Some(root) = self.layout.root {
            let body = self.layout.get(root).children.iter().copied().find(|c| self.doc.is_some_and(|d| d.tag(self.layout.get(*c).node) == Some("body")));
            let mut source = Some(root);
            let mut bg = self.style(root).map(Self::background_color).filter(|c| c.a > 0);
            if bg.is_none()
                && let Some(b) = body
            {
                bg = self.style(b).map(Self::background_color).filter(|c| c.a > 0);
                source = Some(b);
            }
            if let Some(c) = bg {
                background = c;
                self.canvas_source = source;
            }
            self.paint_tree(root);
        }
        DisplayList { width: self.width, height: self.height, background, items: crate::clips::sink_into_blends(self.items) }
    }

    fn clips_overflow(s: &ComputedStyle) -> bool {
        s.overflow_x() != Overflow::Visible || s.overflow_y() != Overflow::Visible || s.contain().paint
    }

    /// The root's overflow, or the body's when the root's is `visible`, belongs to the viewport and clips nothing.
    fn overflow_goes_to_viewport(&self, id: BoxId) -> bool {
        let b = self.layout.get(id);
        if self.layout.root == Some(id) {
            return true;
        }
        let root_visible = b.parent.is_some_and(|p| self.layout.root == Some(p) && self.style(p).is_none_or(|s| !Self::clips_overflow(s)));
        root_visible && self.doc.is_some_and(|d| d.tag(b.node) == Some("body"))
    }

    fn rect_of(&self, id: BoxId) -> Rect {
        self.layout.get(id).rect
    }

    /// Opacity, transform, filter, blend, clip-path and isolation of one element, if any is set.
    fn layer_params(&self, id: BoxId, s: &ComputedStyle) -> Option<LayerParams> {
        if let Some(hit) = self.layers.borrow().get(&id) {
            return hit.clone();
        }
        let made = self.layer_params_uncached(id, s);
        self.layers.borrow_mut().insert(id, made.clone());
        made
    }

    fn layer_params_uncached(&self, id: BoxId, s: &ComputedStyle) -> Option<LayerParams> {
        let rect = self.rect_of(id);
        let mut l = LayerParams::default();
        let mut any = false;
        if s.opacity() < 1.0 {
            l.opacity = s.opacity();
            any = true;
        }
        l.filters = convert::filters(s, &|id| self.css_svg_filter(id, rect));
        any |= !l.filters.is_empty();
        let plane = self.plane(id, s).flatten();
        let svg_filtered = l.filters.iter().any(|f| matches!(f, Filter::Svg(_)));
        match plane.as_affine() {
            Some(a) if !svg_filtered || upright(&self.screen_of(self.layout.get(id).parent).mul(&plane)) => {
                l.transform = Affine(a);
                any |= !l.transform.is_identity();
            }
            _ => {
                l.projection = Some(Projection { matrix: plane.0, bounds: filter_bounds(&l.filters, self.ink_bounds(id)) });
                any = true;
            }
        }
        l.blend = convert::blend(s.mix_blend_mode());
        any |= l.blend != BlendMode::Normal;
        let own_picture_clips = |c: &css::ClipPath| matches!(c, css::ClipPath::Url(_)) && self.layout.get(id).kind == BoxKind::Svg;
        if let Some(c) = s.clip_path().as_ref().filter(|c| !own_picture_clips(c)) {
            match convert::clip_path(c, rect, s.length_ctx()) {
                Ok(clip) => {
                    l.clip = Some(clip);
                    any = true;
                }
                Err(reason) => record("clip-path", &convert::css_text(c), &reason),
            }
        }
        if s.isolation() == Isolation::Isolate {
            l.isolate = true;
            any = true;
        }
        let will_be_backdrop_root = s.will_change_any(BACKDROP_ROOTS);
        any |= will_be_backdrop_root;
        l.backdrop = self.backdrop(id, s, &l);
        any |= l.backdrop.is_some();
        l.backdrop_root = l.opacity < 1.0
            || will_be_backdrop_root
            || !l.filters.is_empty()
            || s.clip_path().is_some()
            || l.blend != BlendMode::Normal
            || l.backdrop.is_some();
        if any && l.clip.is_none() && l.filters.is_empty() && (l.opacity < 1.0 || l.blend != BlendMode::Normal || l.isolate) && s.box_shadow().is_empty() {
            l.clip = Some(Clip::Rect { rect: self.ink_bounds(id), radii: CornerRadii::default() });
        }
        any.then_some(l)
    }

    fn backdrop(&self, id: BoxId, s: &ComputedStyle, l: &LayerParams) -> Option<Backdrop> {
        let rect = self.rect_of(id);
        if s.backdrop_filter().is_empty() || s.visibility() != Visibility::Visible || rect.w <= 0.0 || rect.h <= 0.0 {
            return None;
        }
        let refusal = if l.blend != BlendMode::Normal {
            Some("on an element with mix-blend-mode")
        } else if l.filters.iter().any(|f| matches!(f, Filter::Svg(_))) {
            Some("on an element with filter: url()")
        } else if s.mask_image().iter().any(|i| !matches!(i, css::Image::None)) {
            Some("on an element with a mask")
        } else if !upright(&self.screen_of(Some(id))) || l.projection.is_some() {
            Some("on a rotated, skewed, mirrored or 3D transformed element")
        } else {
            None
        };
        if let Some(where_) = refusal {
            record("backdrop-filter", "", &format!("backdrop-filter {where_} is not supported"));
            return None;
        }
        let mut filters = convert::filter_list(s, s.backdrop_filter(), &|_| Err("backdrop-filter has no url()".into()));
        filters.extend(l.filters.iter().filter(|f| matches!(f, Filter::Matrix(_))).cloned());
        Some(Backdrop { filters, rect, radii: self.radii(id, s) })
    }

    /// The 3D map of the element's plane to its parent's: the parent's `perspective`, then `transform` about its origin.
    fn plane(&self, id: BoxId, s: &ComputedStyle) -> Mat4 {
        if let Some(m) = self.overrides.borrow().get(&id) {
            return *m;
        }
        plane(self.layout, self.styles, id, s)
    }

    /// `backface-visibility: hidden` on an element whose back faces the viewer: Chrome draws nothing of it.
    fn culled(&self, id: BoxId, s: &ComputedStyle) -> bool {
        s.backface_visibility() == BackfaceVisibility::Hidden && self.plane(id, s).is_back_facing()
    }

    /// The used value of `transform-style`: the grouping properties of CSS Transforms 2 make it flat.
    fn preserves_3d(&self, id: BoxId, s: &ComputedStyle) -> bool {
        s.transform_style() == TransformStyle::Preserve3d
            && s.opacity() >= 1.0
            && s.filter().is_empty()
            && s.backdrop_filter().is_empty()
            && s.mask_image().iter().all(|i| matches!(i, css::Image::None))
            && s.clip_path().is_none()
            && s.mix_blend_mode() == typed::BlendMode::Normal
            && s.isolation() != Isolation::Isolate
            && !(Self::clips_overflow(s) && !self.overflow_goes_to_viewport(id))
    }

    /// The children that are planes of their own in the parent's 3D context: those with a layer or a 3D map, and those that extend
    /// the context with no transform. The rest draw in the parent's plane.
    fn context_children(&self, id: BoxId, out: &mut Vec<BoxId>) {
        for &c in &self.layout.get(id).children {
            match self.style(c) {
                Some(s) if self.layer_params(c, s).is_some() || self.plane(c, s) != Mat4::IDENTITY || self.preserves_3d(c, s) => out.push(c),
                Some(_) => {}
                None => self.context_children(c, out),
            }
        }
    }

    /// Every plane of the context rooted at `id`, with its map to the root's parent.
    fn collect_planes(&self, id: BoxId, m: Mat4, out: &mut Vec<(BoxId, Mat4)>) {
        out.push((id, m));
        if !self.style(id).is_some_and(|s| self.preserves_3d(id, s)) {
            return;
        }
        let mut kids = Vec::new();
        self.context_children(id, &mut kids);
        for c in kids {
            let Some(cs) = self.style(c) else { continue };
            self.collect_planes(c, m.mul(&self.plane(c, cs)), out);
        }
    }

    /// Paints a preserve-3d context: each plane that draws something as its own layer under its accumulated map, back to front.
    fn paint_context(&mut self, root: BoxId, s: &ComputedStyle) {
        let mut planes = Vec::new();
        self.collect_planes(root, self.plane(root, s), &mut planes);
        for (id, m) in &planes[1..] {
            self.overrides.borrow_mut().insert(*id, *m);
            self.layers.borrow_mut().remove(id);
        }
        self.members.extend(planes.iter().map(|(id, _)| *id));
        let saved = (self.emitting, std::mem::take(&mut self.items));
        let (mut shapes, mut drawn) = (Vec::new(), Vec::new());
        for (id, m) in &planes {
            self.emitting = Some(*id);
            self.paint_tree(*id);
            let items = std::mem::take(&mut self.items);
            if items.iter().any(|i| !matches!(i, DisplayItem::PushLayer(_) | DisplayItem::PopLayer)) {
                shapes.push(Plane::new(m, self.rect_of(*id), self.ink_bounds(*id)));
                drawn.push(items);
            }
        }
        (self.emitting, self.items) = saved;
        for piece in planes::back_to_front(shapes) {
            if piece.cut {
                if piece.ink.len() < 3 {
                    continue;
                }
                self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(outline(&piece.ink)), ..LayerParams::default() }));
                self.items.extend_from_slice(&drawn[piece.plane]);
                self.items.push(DisplayItem::PopLayer);
            } else {
                self.items.append(&mut drawn[piece.plane]);
            }
        }
    }

    /// The boxes of the subtree plus room for glyph ink, so a group layer need not span the canvas.
    fn ink_bounds(&self, id: BoxId) -> Rect {
        let mut r = self.rect_of(id);
        let mut stack = self.layout.get(id).children.clone();
        while let Some(c) = stack.pop() {
            let b = self.rect_of(c);
            let (x0, y0) = (r.x.min(b.x), r.y.min(b.y));
            let (x1, y1) = ((r.x + r.w).max(b.x + b.w), (r.y + r.h).max(b.y + b.h));
            r = Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
            stack.extend(self.layout.get(c).children.iter().copied());
        }
        let m = 2.0 * self.style(id).map_or(16.0, ComputedStyle::font_size) + 8.0 + self.shadow_reach(id);
        Rect { x: r.x - m, y: r.y - m, w: r.w + 2.0 * m, h: r.h + 2.0 * m }
    }

    /// How far a shadow or filter in this subtree can draw outside its boxes and glyphs.
    fn shadow_reach(&self, id: BoxId) -> f32 {
        let reach = |dx: f32, dy: f32, blur: f32| dx.abs().max(dy.abs()) + 1.5 * blur;
        let text = self
            .owner_style(id)
            .map_or(0.0, |s| s.text_shadow().iter().fold(0.0f32, |m, sh| m.max(reach(sh.dx, sh.dy, sh.blur))) + 2.0 * s.text_stroke_width());
        let own = self.style(id).map_or(text, |s| {
            let boxed = s.box_shadow().iter().filter(|sh| !sh.inset).fold(text, |m, sh| m.max(reach(sh.dx, sh.dy, sh.blur) + sh.spread));
            let filtered: f32 = s
                .filter()
                .iter()
                .map(|f| match *f {
                    typed::FilterOp::Blur(r) => 3.0 * r,
                    typed::FilterOp::DropShadow { dx, dy, blur, .. } => reach(dx, dy, 2.0 * blur),
                    typed::FilterOp::Color { .. } | typed::FilterOp::Url(_) => 0.0,
                })
                .sum();
            boxed + filtered
        });
        self.layout.get(id).children.iter().fold(own, |m, c| m.max(self.shadow_reach(*c)))
    }

    fn subtree_blends(&self, id: BoxId) -> bool {
        if let Some(hit) = self.blends.borrow().get(&id) {
            return *hit;
        }
        let found = self
            .layout
            .get(id)
            .children
            .iter()
            .any(|c| self.style(*c).is_some_and(|s| s.mix_blend_mode() != typed::BlendMode::Normal) || self.subtree_blends(*c));
        self.blends.borrow_mut().insert(id, found);
        found
    }

    /// Paints one element and everything inside it as a unit.
    fn paint_tree(&mut self, id: BoxId) {
        let own_turn = self.emitting == Some(id);
        if self.members.contains(&id) && !own_turn {
            return;
        }
        let style = self.style(id);
        if let Some(s) = style {
            if !own_turn && self.preserves_3d(id, s) {
                self.paint_context(id, s);
                return;
            }
            if self.culled(id, s) {
                return;
            }
        }
        let mut layer = style.and_then(|s| self.layer_params(id, s));
        if let (Some(s), None) = (style, &layer)
            && s.contexts().stacks
            && self.subtree_blends(id)
        {
            layer = Some(LayerParams { isolate: true, ..LayerParams::default() });
        }
        let mask = style.and_then(|s| self.mask_plan(id, s));
        let mut layers = layer.map_or_else(Vec::new, split_layer);
        let mut inner = None;
        if mask.is_some() {
            for l in &mut layers {
                if !l.filters.is_empty() {
                    inner = Some(LayerParams { filters: std::mem::take(&mut l.filters), ..LayerParams::default() });
                }
            }
        }
        for l in &layers {
            self.items.push(DisplayItem::PushLayer(l.clone()));
        }
        if let Some(m) = &mask {
            self.items.push(DisplayItem::PushLayer(LayerParams {
                isolate: true,
                backdrop_root: true,
                clip: Some(Clip::Rect { rect: m.clip, radii: CornerRadii::default() }),
                ..LayerParams::default()
            }));
        }
        if let Some(l) = &inner {
            self.items.push(DisplayItem::PushLayer(l.clone()));
        }
        self.decor(id);
        self.paint_children(id);
        if inner.is_some() {
            self.items.push(DisplayItem::PopLayer);
        }
        if let Some(m) = mask {
            self.items.extend(m.items);
            self.items.push(DisplayItem::PopLayer);
        }
        for _ in &layers {
            self.items.push(DisplayItem::PopLayer);
        }
    }

    fn paint_children(&mut self, id: BoxId) {
        let b = self.layout.get(id);
        if b.kind == BoxKind::Svg {
            return;
        }
        let style = self.style(id);
        let clip = style.is_some_and(Self::clips_overflow) && !self.overflow_goes_to_viewport(id);
        if clip {
            let (rect, radii) = style.map_or_else(|| (self.rect_of(id), CornerRadii::default()), |s| self.overflow_clip(id, s));
            self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
        }
        let mut g = Gathered::default();
        for c in self.layout.get(id).children.clone() {
            self.gather(c, &mut g);
        }
        g.neg.sort_by_key(|(z, _)| *z);
        g.pos.sort_by_key(|(z, _)| *z);
        let escaping = clip && !self.is_containing_block(id);
        let mut escaped = Vec::new();
        for (_, c) in std::mem::take(&mut g.neg) {
            self.paint_tree(c);
        }
        for f in &g.flow {
            match *f {
                Flow::Decor(c) => self.decor(c),
                Flow::Atomic(c) => self.paint_tree(c),
            }
        }
        for f in std::mem::take(&mut g.flow) {
            if let Flow::Decor(c) = f {
                self.push_outline(c);
            }
        }
        if !clip {
            self.push_outline(id);
        }
        for (_, c) in std::mem::take(&mut g.pos) {
            if escaping && self.style(c).is_some_and(|s| matches!(s.position(), Position::Absolute | Position::Fixed)) {
                escaped.push(c);
            } else {
                self.paint_tree(c);
            }
        }
        if clip {
            self.items.push(DisplayItem::PopLayer);
            self.push_outline(id);
        }
        for c in escaped {
            self.paint_tree(c);
        }
    }

    /// An absolutely positioned child of a box that is not its own containing block is not clipped by that box's overflow.
    fn is_containing_block(&self, id: BoxId) -> bool {
        self.style(id).is_some_and(|s| s.contexts().holds_absolute)
    }

    fn gather(&mut self, id: BoxId, g: &mut Gathered) {
        let style = self.style(id);
        if self.members.contains(&id) {
            g.pos.push((0, id));
            return;
        }
        if let Some(s) = style {
            if s.contexts().stacks || s.position() != Position::Static {
                let z = s.used_z_index().unwrap_or(0);
                if z < 0 {
                    g.neg.push((z, id));
                } else {
                    g.pos.push((z, id));
                }
                return;
            }
            if Self::clips_overflow(s) && !self.overflow_goes_to_viewport(id) {
                g.flow.push(Flow::Atomic(id));
                return;
            }
        }
        g.flow.push(Flow::Decor(id));
        if self.layout.get(id).kind == BoxKind::Svg {
            return;
        }
        for c in self.layout.get(id).children.clone() {
            self.gather(c, g);
        }
    }

    /// The area `overflow` leaves visible. `clip` on one axis has no edge on the other.
    fn overflow_clip(&self, id: BoxId, s: &ComputedStyle) -> (Rect, CornerRadii) {
        const NO_EDGE: f32 = 1e5;
        let (r, radii) = {
            let e = self.layout.get(id).border;
            self.radii(id, s).inset(self.rect_of(id), [e.top, e.right, e.bottom, e.left])
        };
        match (s.overflow_x(), s.overflow_y()) {
            _ if s.contain().paint => (r, radii),
            (Overflow::Visible, _) => (Rect { x: r.x - NO_EDGE, w: r.w + 2.0 * NO_EDGE, ..r }, CornerRadii::default()),
            (_, Overflow::Visible) => (Rect { y: r.y - NO_EDGE, h: r.h + 2.0 * NO_EDGE, ..r }, CornerRadii::default()),
            _ => (r, radii),
        }
    }

    fn radii(&self, id: BoxId, s: &ComputedStyle) -> CornerRadii {
        let r = self.rect_of(id);
        convert::radii(s, r.w, r.h)
    }

    /// An element's own paint: shadows, background, border, text, svg.
    fn decor(&mut self, id: BoxId) {
        if self.owner_style(id).is_some_and(|s| s.visibility() != Visibility::Visible) {
            return;
        }
        let b = self.layout.get(id);
        let rect = b.rect;
        let mut svg_item = Vec::new();
        match b.kind {
            BoxKind::Text => {
                self.paint_text(id);
                return;
            }
            BoxKind::Svg => svg_item = self.svg_items(id, rect),
            _ => {}
        }
        let Some(s) = self.style(id) else {
            self.items.append(&mut svg_item);
            return;
        };
        if rect.w <= 0.0 || rect.h <= 0.0 {
            self.items.append(&mut svg_item);
            return;
        }
        if pixelated(s) && svg_item.iter().any(|i| matches!(i, DisplayItem::Svg { markup, .. } if markup.contains("<image"))) {
            record("image-rendering", s.image_rendering().as_css(), "an <image> inside an inline svg is drawn smooth only");
        }
        if b.lines.len() > 1 {
            for frame in wrapped_frames(&b.lines, s) {
                self.paint_frame(id, s, &frame, &mut svg_item);
            }
            return;
        }
        let radii = self.radii(id, s);
        self.paint_frame(id, s, &Frame { rect, radii, strip: rect, first: true, last: true }, &mut svg_item);
        if b.kind == BoxKind::Replaced && self.doc.is_some_and(|d| d.tag(b.node) == Some("img")) {
            self.paint_img(id, s, rect, radii);
        }
        let node = self.layout.get(id).node;
        if let Some(image) = self.images.and_then(|m| m.get(&node)) {
            let lb = self.layout.get(id);
            let (bd, pd) = (lb.border, lb.padding);
            let content = Rect {
                x: rect.x + bd.left + pd.left,
                y: rect.y + bd.top + pd.top,
                w: rect.w - bd.left - bd.right - pd.left - pd.right,
                h: rect.h - bd.top - bd.bottom - pd.top - pd.bottom,
            };
            if content.w > 0.0 && content.h > 0.0 {
                let device = self.device_scale;
                let dest = snap(geo::object_rect(s.object_fit(), content, (image.width as f32, image.height as f32), s.object_position()), device);
                let content = snap(content, device);
                let iframe = self.doc.is_some_and(|d| d.tag(node) == Some("iframe"));
                let pixelated = pixelated(s);
                let pixels = |side: f32| (side * device).round() as u32;
                let image = &if iframe || pixelated { image.clone() } else { crate::resample::resized(image, pixels(dest.w), pixels(dest.h)) };
                let spills = dest != content;
                if spills || radii != CornerRadii::default() {
                    let (_, radii) = radii.inset(rect, [bd.top + pd.top, bd.right + pd.right, bd.bottom + pd.bottom, bd.left + pd.left]);
                    self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: content, radii }), ..LayerParams::default() }));
                    self.items.push(DisplayItem::Image { node, rect: dest, image: image.clone(), pixelated });
                    self.items.push(DisplayItem::PopLayer);
                } else {
                    self.items.push(DisplayItem::Image { node, rect: content, image: image.clone(), pixelated });
                }
            }
        }
    }

    /// Shadows, background and border of one frame, with `content` between the inset shadows and the border.
    fn paint_frame(&mut self, id: BoxId, s: &ComputedStyle, frame: &Frame, content: &mut Vec<DisplayItem>) {
        let (rect, radii) = (frame.rect, frame.radii);
        let shadows = s.box_shadow();
        for sh in shadows.iter().filter(|x| !x.inset) {
            self.push_shadow(s, rect, radii, sh);
        }
        self.paint_background(id, s, frame);
        let border = frame.cut(self.layout.get(id).border);
        let (inside, inside_radii) = radii.inset(rect, [border.top, border.right, border.bottom, border.left]);
        for sh in shadows.iter().filter(|x| x.inset) {
            self.push_inset_shadow(s, frame, (inside, inside_radii), sh);
        }
        self.items.append(content);
        self.push_border(s, frame);
    }

    /// An inset shadow has no edge where a line break cuts the box: it is drawn past the cut and clipped there.
    fn push_inset_shadow(&mut self, s: &ComputedStyle, frame: &Frame, (inside, radii): (Rect, CornerRadii), sh: &typed::Shadow) {
        if frame.first && frame.last {
            return self.push_shadow(s, inside, radii, sh);
        }
        let reach = sh.dx.abs() + 2.0 * sh.blur.max(0.0) + sh.spread.max(0.0);
        let (left, right) = (if frame.first { 0.0 } else { reach }, if frame.last { 0.0 } else { reach });
        self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: inside, radii }), ..LayerParams::default() }));
        self.push_shadow(s, Rect { x: inside.x - left, w: inside.w + left + right, ..inside }, radii, sh);
        self.items.push(DisplayItem::PopLayer);
    }

    /// The background colour and layers, within the area `background-clip` names.
    fn paint_background(&mut self, id: BoxId, s: &ComputedStyle, frame: &Frame) {
        let (rect, radii) = (frame.rect, frame.radii);
        let bg_is_canvas = self.canvas_source == Some(id);
        let bg = Self::background_color(s);
        let color = (!bg_is_canvas && bg.a > 0).then(|| DisplayItem::FillRect { rect, radii, brush: Brush::Solid(bg) });
        if color.is_none() && s.background_image().iter().all(|i| matches!(i, css::Image::None)) {
            return;
        }
        let clips = s.background_clip();
        let clip = clips[0];
        if clips.iter().any(|c| *c != clip) {
            record("background-clip", "", "background layers with different clip boxes are not supported");
        }
        let text = (clip == BackgroundClip::Text).then(|| self.text_mask(id, frame));
        if text.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        if text.is_some() && bg_is_canvas {
            record("background-clip", "text", "background-clip: text on the element that colours the canvas is not supported");
        }
        let lb = self.layout.get(id);
        let area = match clip {
            BackgroundClip::BorderBox => None,
            BackgroundClip::Text => Some((rect, radii)),
            BackgroundClip::PaddingBox | BackgroundClip::ContentBox => {
                let (b, p) = (frame.cut(lb.border), if clip == BackgroundClip::ContentBox { frame.cut(lb.padding) } else { Default::default() });
                Some(radii.inset(rect, [b.top + p.top, b.right + p.right, b.bottom + p.bottom, b.left + p.left]))
            }
        };
        if let Some((rect, radii)) = area {
            self.items.push(DisplayItem::PushLayer(LayerParams { isolate: true, clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
        }
        self.items.extend(color);
        if frame.strip == rect {
            self.paint_backgrounds(id, s, rect, radii);
        } else {
            self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
            self.paint_backgrounds(id, s, frame.strip, CornerRadii::default());
            self.items.push(DisplayItem::PopLayer);
        }
        if let Some(glyphs) = text {
            self.items.push(DisplayItem::PushLayer(LayerParams {
                blend: BlendMode::DestinationIn,
                isolate: true,
                clip: Some(Clip::Rect { rect, radii }),
                ..LayerParams::default()
            }));
            self.items.extend(glyphs);
            self.items.push(DisplayItem::PopLayer);
        }
        if area.is_some() {
            self.items.push(DisplayItem::PopLayer);
        }
    }

    /// Every glyph of the element's subtree in `frame`, in opaque black. A descendant that paints in a layer of its own is refused,
    /// because its glyphs would not move with the mask.
    fn text_mask(&self, id: BoxId, frame: &Frame) -> Vec<DisplayItem> {
        let mut items = Vec::new();
        let mut stack = self.layout.get(id).children.clone();
        while let Some(c) = stack.pop() {
            if let Some(s) = self.style(c)
                && (s.position() != Position::Static || self.layer_params(c, s).is_some())
            {
                record("background-clip", "text", "background-clip: text over a positioned, transformed or layered descendant is not supported");
            }
            let b = self.layout.get(c);
            if b.kind == BoxKind::Text && self.owner_style(c).is_none_or(|s| s.visibility() == Visibility::Visible) {
                items.extend(self.text_items(c, Some(Rgba::BLACK)));
            }
            stack.extend(b.children.iter().copied());
        }
        // Lines closer than their boxes are high overlap: a glyph belongs to the first line that reaches its baseline.
        let lines = &self.layout.get(id).lines;
        if lines.len() > 1 {
            items.retain(|i| match i {
                DisplayItem::Text { run, .. } => run.glyphs.first().is_some_and(|g| lines.iter().find(|l| g.y <= l.y + l.h) == Some(&frame.rect)),
                _ => true,
            });
        }
        items
    }

    /// A text box's shadows, last one first so that the first ends on top, then the text.
    fn paint_text(&mut self, id: BoxId) {
        // Blink draws no text shadow under a symbol marker.
        let symbol = self.layout.get(id).text.as_ref().is_some_and(|t| t.symbol.is_some());
        if let Some(s) = self.owner_style(id).filter(|_| !symbol) {
            for sh in s.text_shadow().iter().rev() {
                let color = s.resolve_color(sh.color);
                if color.a == 0 {
                    continue;
                }
                let filters = (sh.blur > 0.0).then(|| Filter::Blur(sh.blur / 2.0)).into_iter().collect();
                self.items.push(DisplayItem::PushLayer(LayerParams {
                    transform: Affine::translate(sh.dx as f64, sh.dy as f64),
                    filters,
                    ..LayerParams::default()
                }));
                let items = self.text_items(id, Some(color));
                self.items.extend(items);
                self.items.push(DisplayItem::PopLayer);
            }
        }
        if self.owner_style(id).is_some_and(|s| s.text_stroke_width() > 0.0) && !self.decorations(id).is_empty() {
            record("-webkit-text-stroke", "", "a text stroke on decorated text is not supported");
        }
        let items = self.text_items(id, None);
        self.items.extend(items);
    }

    /// The glyphs and decoration lines of a text box; `only` paints all of them in one colour, as a shadow or a mask.
    fn text_items(&self, id: BoxId, only: Option<Rgba>) -> Vec<DisplayItem> {
        let b = self.layout.get(id);
        let mut items = Vec::new();
        let Some(t) = &b.text else { return items };
        let color = only.unwrap_or_else(|| self.text_color(id));
        if let Some(symbol) = t.symbol {
            items.push(symbol_item(symbol, color));
            return items;
        }
        let mut decorations = self.decorations(id);
        if let Some(c) = only {
            decorations.iter_mut().for_each(|d| d.color = c);
        }
        let font_size = self.owner_style(id).map_or(16.0, ComputedStyle::font_size);
        decoration::paint(&mut items, self.layout, t, font_size, &decorations, Layer::UnderGlyphs);
        let glyphs = |color: Rgba, stroke: Option<f32>| {
            t.runs.iter().map(move |run| DisplayItem::Text { node: b.node, run: run.clone(), brush: Brush::Solid(color), stroke })
        };
        let fill: Vec<_> = if color.a > 0 { glyphs(color, None).collect() } else { Vec::new() };
        let style = self.owner_style(id);
        let outline: Vec<_> = match style {
            Some(s) if s.text_stroke_width() > 0.0 => {
                glyphs(only.unwrap_or_else(|| s.resolve_color(s.text_stroke_color())), Some(s.text_stroke_width())).collect()
            }
            _ => Vec::new(),
        };
        if style.is_some_and(|s| s.paint_order() == PaintOrder::Stroke) {
            items.extend(outline.into_iter().chain(fill));
        } else {
            items.extend(fill.into_iter().chain(outline));
        }
        decoration::paint(&mut items, self.layout, t, font_size, &decorations, Layer::OverGlyphs);
        items
    }

    fn padding_box(&self, id: BoxId, rect: Rect) -> Rect {
        let e = self.layout.get(id).border;
        CornerRadii::default().inset(rect, [e.top, e.right, e.bottom, e.left]).0
    }

    /// `background-image` layers, last layer first so the first one ends on top.
    fn paint_backgrounds(&mut self, id: BoxId, s: &ComputedStyle, rect: Rect, radii: CornerRadii) {
        let images = s.background_image();
        if images.is_empty() {
            return;
        }
        let current = s.color();
        let ctx = s.length_ctx();
        let (sizes, xs, ys, repeats) = (s.background_size(), s.background_position_x(), s.background_position_y(), s.background_repeat());
        let area = self.padding_box(id, rect);
        for (i, layer) in images.iter().enumerate().rev() {
            let spec = sizes[i % sizes.len()];
            let pos = Offset2 { x: xs[i % xs.len()], y: ys[i % ys.len()] };
            let repeat = repeats[i % repeats.len()];
            let g = match layer {
                css::Image::None => continue,
                css::Image::Url(u) => {
                    self.paint_url_layer(id, rect, radii, area, &u.url, spec, pos, repeat, pixelated(s));
                    continue;
                }
                css::Image::Gradient(g) => g,
                css::Image::ImageSet(_) => {
                    record("background-image", "image-set()", "image-set() is not supported");
                    continue;
                }
            };
            let brush_for = |r: Rect| match convert::gradient(g, r, current, ctx) {
                Ok(brush) => Some(brush),
                Err(reason) => {
                    record("background-image", &convert::css_text(layer), &reason);
                    None
                }
            };
            let zero = Offset2 { x: LengthPercentage::ZERO, y: LengthPercentage::ZERO };
            let plain = BackgroundRepeat { x: RepeatAxis::Repeat, y: RepeatAxis::Repeat };
            if area == rect && spec == BackgroundSize::Explicit(typed::SizeSide::Auto, typed::SizeSide::Auto) && pos == zero && repeat == plain {
                if let Some(brush) = brush_for(rect) {
                    self.items.push(DisplayItem::FillRect { rect, radii, brush });
                }
                continue;
            }
            let tile = round_tile(geo::tile_size(spec, None, (area.w, area.h)), &area, repeat);
            if tile.0 <= 0.0 || tile.1 <= 0.0 {
                continue;
            }
            let (ox, oy) = geo::tile_origin(area, tile, pos);
            let xs = geo::axis_starts(ox, tile.0, rect.x, rect.x + rect.w, repeats_on(repeat.x));
            let ys = geo::axis_starts(oy, tile.1, rect.y, rect.y + rect.h, repeats_on(repeat.y));
            if xs.len() * ys.len() > MAX_TILES {
                continue;
            }
            self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
            for &y in &ys {
                for &x in &xs {
                    let t = Rect { x, y, w: tile.0, h: tile.1 };
                    if let Some(brush) = brush_for(t) {
                        self.items.push(DisplayItem::FillRect { rect: t, radii: CornerRadii::default(), brush });
                    }
                }
            }
            self.items.push(DisplayItem::PopLayer);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_url_layer(
        &mut self,
        id: BoxId,
        rect: Rect,
        radii: CornerRadii,
        area: Rect,
        url: &str,
        spec: BackgroundSize,
        pos: Offset2,
        repeat: BackgroundRepeat,
        pixelated: bool,
    ) {
        let Some(img) = self.files.load(url) else { return };
        let tile = round_tile(geo::tile_size(spec, Some(img.size()), (area.w, area.h)), &area, repeat);
        if tile.0 <= 0.0 || tile.1 <= 0.0 {
            return;
        }
        let (ox, oy) = geo::tile_origin(area, tile, pos);
        match &img {
            Image::Raster(r) => {
                let image = if pixelated { r.clone() } else { self.files.mip(r, tile.0 * self.device_scale, tile.1 * self.device_scale) };
                self.items.push(DisplayItem::Picture {
                    clip: rect,
                    radii,
                    image,
                    dest: Rect { x: ox, y: oy, w: tile.0, h: tile.1 },
                    repeat_x: repeats_on(repeat.x),
                    repeat_y: repeats_on(repeat.y),
                    pixelated,
                });
            }
            Image::Svg(svg) => {
                let xs = geo::axis_starts(ox, tile.0, rect.x, rect.x + rect.w, repeats_on(repeat.x));
                let ys = geo::axis_starts(oy, tile.1, rect.y, rect.y + rect.h, repeats_on(repeat.y));
                if xs.len() * ys.len() > MAX_TILES {
                    return;
                }
                let markup = ve_image::svg_at_size(svg, tile.0, tile.1);
                let node = self.layout.get(id).node;
                self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
                for &y in &ys {
                    for &x in &xs {
                        self.push_svg_picture(node, Rect { x, y, w: tile.0, h: tile.1 }, &markup);
                    }
                }
                self.items.push(DisplayItem::PopLayer);
            }
        }
    }

    /// An svg picture at `rect`. A filtered element in it is drawn under a filter layer, as `svg_items` does for an inline svg.
    fn push_svg_picture(&mut self, node: NodeId, rect: Rect, markup: &Arc<str>) {
        if svgfilter::masks_something(markup) {
            return record("mask", "", "an svg picture with a masked element is not supported: put the svg inline");
        }
        let plain = match svgfilter::picture(markup) {
            Ok(None) => {
                self.items.push(DisplayItem::Svg { node, rect, markup: markup.clone() });
                return;
            }
            Ok(Some(plain)) => plain,
            Err(reason) => return record("filter", "", &reason),
        };
        let (filter, opacity) = match svgfilter::resolve(markup, (rect.x, rect.y)) {
            Ok(r) => r,
            Err(reason) => return record("filter", "", &reason),
        };
        if opacity < 1.0 {
            return record("filter", "", "a filtered element with opacity in an svg picture is not supported");
        }
        self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii: CornerRadii::default() }), ..LayerParams::default() }));
        self.items.push(DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Svg(filter)], ..LayerParams::default() }));
        self.items.push(DisplayItem::Svg { node, rect, markup: plain.into() });
        self.items.push(DisplayItem::PopLayer);
        self.items.push(DisplayItem::PopLayer);
    }

    /// The picture of an `<img>`: sized by `object-fit`, placed by `object-position`, clipped to the content box.
    fn paint_img(&mut self, id: BoxId, s: &ComputedStyle, rect: Rect, radii: CornerRadii) {
        let b = self.layout.get(id);
        let (e, p) = (b.border, b.padding);
        let content = Rect {
            x: rect.x + e.left + p.left,
            y: rect.y + e.top + p.top,
            w: (rect.w - e.left - e.right - p.left - p.right).max(0.0),
            h: (rect.h - e.top - e.bottom - p.top - p.bottom).max(0.0),
        };
        let Some(img) = self.doc.and_then(|d| d.get_attribute(b.node, "src")).and_then(|src| self.files.load(src)) else { return };
        let (iw, ih) = img.size();
        if content.w <= 0.0 || content.h <= 0.0 || iw <= 0.0 || ih <= 0.0 {
            return;
        }
        let dest = geo::object_rect(s.object_fit(), content, (iw, ih), s.object_position());
        let inset = |c: Corner, x: f32, y: f32| Corner { x: (c.x - x).max(0.0), y: (c.y - y).max(0.0) };
        let clip_radii = CornerRadii {
            top_left: inset(radii.top_left, e.left + p.left, e.top + p.top),
            top_right: inset(radii.top_right, e.right + p.right, e.top + p.top),
            bottom_right: inset(radii.bottom_right, e.right + p.right, e.bottom + p.bottom),
            bottom_left: inset(radii.bottom_left, e.left + p.left, e.bottom + p.bottom),
        };
        match &img {
            Image::Raster(r) => {
                let pixelated = pixelated(s);
                let image = if pixelated { r.clone() } else { self.files.mip(r, dest.w * self.device_scale, dest.h * self.device_scale) };
                self.items.push(DisplayItem::Picture { clip: content, radii: clip_radii, image, dest, repeat_x: false, repeat_y: false, pixelated });
            }
            Image::Svg(svg) => {
                let markup = ve_image::svg_at_size(svg, dest.w, dest.h);
                self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: content, radii: clip_radii }), ..LayerParams::default() }));
                self.push_svg_picture(b.node, dest, &markup);
                self.items.push(DisplayItem::PopLayer);
            }
        }
    }

    fn push_shadow(&mut self, s: &ComputedStyle, rect: Rect, radii: CornerRadii, sh: &typed::Shadow) {
        let color = s.resolve_color(sh.color);
        if color.a == 0 {
            return;
        }
        if !radii.is_uniform() {
            self.items.extend(border::uneven_shadow(rect, radii, sh, color));
            return;
        }
        self.items.push(DisplayItem::BoxShadow { rect, radii, dx: sh.dx, dy: sh.dy, blur: sh.blur.max(0.0), spread: sh.spread, color, inset: sh.inset });
    }

    fn edge(s: &ComputedStyle, width: f32, style: BorderStyle, color: ColorValue) -> Edge {
        if matches!(style, BorderStyle::Groove | BorderStyle::Ridge | BorderStyle::Inset | BorderStyle::Outset) {
            record("border-style", style.as_css(), "a shaded border is not painted");
        }
        Edge { width, style, color: s.resolve_color(color) }
    }

    fn push_border(&mut self, s: &ComputedStyle, frame: &Frame) {
        let width = frame.cut(Edges { top: s.border_top_width(), right: s.border_right_width(), bottom: s.border_bottom_width(), left: s.border_left_width() });
        let edges = [
            Self::edge(s, width.top, s.border_top_style(), s.border_top_color()),
            Self::edge(s, width.right, s.border_right_style(), s.border_right_color()),
            Self::edge(s, width.bottom, s.border_bottom_style(), s.border_bottom_color()),
            Self::edge(s, width.left, s.border_left_style(), s.border_left_color()),
        ];
        self.items.extend(border::items(frame.rect, frame.radii, edges));
    }

    /// The outline is a border around the border box, `outline-offset` away, painted over the content.
    fn push_outline(&mut self, id: BoxId) {
        let b = self.layout.get(id);
        let Some(s) = self.style(id).filter(|s| s.outline_style() != BorderStyle::None && s.outline_width() > 0.0 && s.visibility() == Visibility::Visible)
        else {
            return;
        };
        if b.kind == BoxKind::Text || b.rect.w <= 0.0 || b.rect.h <= 0.0 {
            return;
        }
        if b.lines.len() > 1 {
            record("outline", s.outline_style().as_css(), "an outline around an inline box that wraps is not supported");
        }
        let edge = Self::edge(s, s.outline_width(), s.outline_style(), s.outline_color());
        let (rect, radii) = self.radii(id, s).inset(b.rect, [-s.outline_offset() - s.outline_width(); 4]);
        self.items.extend(border::items(rect, radii, [edge; 4]));
    }

    /// The items of an inline `<svg>`. A direct child with a `filter` attribute is drawn in a layer of its own, so its filter runs
    /// on that child alone and the svg keeps its paint order.
    fn svg_items(&self, id: BoxId, rect: Rect) -> Vec<DisplayItem> {
        let Some(doc) = self.doc else { return vec![] };
        let node = self.layout.get(id).node;
        let shadowed = |n: NodeId| self.styles.get(n).is_some_and(|s| !s.text_shadow().is_empty());
        if doc.descendants(node).into_iter().any(|d| doc.tag(d) == Some("text") && shadowed(d)) {
            record("text-shadow", "", "a text shadow on svg text is not supported");
        }
        let featured =
            |n: NodeId| self.styles.get(n).is_some_and(|s| !s.font_feature_settings().is_empty() || s.font_variant_ligatures() != Default::default());
        if doc.descendants(node).into_iter().any(|d| doc.tag(d) == Some("text") && featured(d)) {
            record("font-feature-settings", "", "font features on svg text are not supported");
        }
        for font in self.layout.svg_text.values().flat_map(|t| &t.fonts) {
            if let Some(data) = self.layout.font_bytes(*font) {
                self.files.add_svg_font(font.blob_id, font.index, data);
            }
        }
        let kids: Vec<NodeId> = doc.children(node).to_vec();
        let filtered: Vec<bool> = kids.iter().map(|c| self.svg_filtered(*c)).collect();
        let masks: Vec<Option<String>> = kids.iter().map(|c| self.mask_of(*c)).collect();
        for d in doc.descendants(node).into_iter().skip(1) {
            if !kids.contains(&d) && self.mask_of(d).is_some() {
                record("mask", "", "an svg mask below a direct child of the svg is not supported");
            }
        }
        let outside = defs_for(doc, self.styles, &self.layout.svg_text, node, rect);
        if !filtered.contains(&true) && masks.iter().all(Option::is_none) {
            let mut out = String::new();
            write_svg_open(doc, self.styles, &self.layout.svg_text, node, rect, &mut out);
            out.push_str(&outside);
            for c in &kids {
                write_svg(doc, self.styles, &self.layout.svg_text, *c, false, rect, &[], &mut out);
            }
            out.push_str("</svg>");
            return vec![DisplayItem::Svg { node, rect, markup: out.into() }];
        }
        for k in &kids {
            if !self.svg_filtered(*k) && doc.descendants(*k).into_iter().any(|d| self.svg_filtered(d)) {
                record("filter", "", "an svg filter attribute below a direct child of the svg is not supported");
            }
        }
        let chunk = |picked: &[NodeId], strip: &[&str]| {
            let mut out = String::new();
            write_svg_open(doc, self.styles, &self.layout.svg_text, node, rect, &mut out);
            out.push_str(&outside);
            for k in &kids {
                if is_definition(doc, *k) {
                    write_svg(doc, self.styles, &self.layout.svg_text, *k, false, rect, &[], &mut out);
                }
            }
            for k in picked {
                write_svg(doc, self.styles, &self.layout.svg_text, *k, false, rect, strip, &mut out);
            }
            out.push_str("</svg>");
            out
        };
        let mut items = Vec::new();
        let mut run: Vec<NodeId> = Vec::new();
        let flush = |run: &mut Vec<NodeId>, items: &mut Vec<DisplayItem>| {
            if !run.is_empty() {
                items.push(DisplayItem::Svg { node, rect, markup: chunk(run, &[]).into() });
                run.clear();
            }
        };
        for ((k, f), m) in kids.iter().zip(&filtered).zip(&masks) {
            if let Some(mask_id) = m {
                flush(&mut run, &mut items);
                if *f {
                    record("mask", "", "an svg element with both a filter and a mask is not supported");
                    continue;
                }
                let plain = chunk(&[*k], &["mask", "mask-image", "opacity"]);
                items.extend(self.svg_child_mask(id, rect, mask_id, &chunk(&[*k], &[]), plain));
            } else if *f {
                flush(&mut run, &mut items);
                let (filter, opacity) = match svgfilter::resolve(&chunk(&[*k], &[]), (rect.x, rect.y)) {
                    Ok(r) => r,
                    Err(reason) => {
                        record("filter", "", &reason);
                        continue;
                    }
                };
                let markup = chunk(&[*k], &["filter", "opacity"]).into();
                items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii: CornerRadii::default() }), ..LayerParams::default() }));
                let user = Homography::from_affine(filter.to_layer);
                if upright(&self.screen_of(Some(id)).mul(&user)) {
                    items.push(DisplayItem::PushLayer(LayerParams { opacity, filters: vec![Filter::Svg(filter)], ..LayerParams::default() }));
                    items.push(DisplayItem::Svg { node, rect, markup });
                    items.push(DisplayItem::PopLayer);
                } else if let Some(back) = user.invert().and_then(|h| h.as_affine()) {
                    // A turned element is filtered in its own user space and then mapped onto the page, as Blink does.
                    let r = filter.filter.rect();
                    let bounds = Rect { x: r.x(), y: r.y(), w: r.width(), h: r.height() };
                    let local = svgfilter::SvgFilter { to_layer: Affine::IDENTITY.0, ..filter };
                    items.push(DisplayItem::PushLayer(LayerParams {
                        opacity,
                        projection: Some(Projection { matrix: user.0, bounds }),
                        ..LayerParams::default()
                    }));
                    items.push(DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Svg(local)], ..LayerParams::default() }));
                    items.push(DisplayItem::PushLayer(LayerParams { transform: Affine(back), ..LayerParams::default() }));
                    items.push(DisplayItem::Svg { node, rect, markup });
                    items.push(DisplayItem::PopLayer);
                    items.push(DisplayItem::PopLayer);
                    items.push(DisplayItem::PopLayer);
                } else {
                    record("filter", "", "a filtered svg element whose transform flattens it is not drawn");
                }
                items.push(DisplayItem::PopLayer);
            } else if !is_definition(doc, *k) && matches!(doc.node(*k).kind, NodeKind::Element(_)) {
                run.push(*k);
            }
        }
        flush(&mut run, &mut items);
        items
    }

    /// The `<mask>` id an svg element's computed `mask-image` names.
    fn mask_of(&self, node: NodeId) -> Option<String> {
        let s = self.styles.get(node)?;
        match s.mask_image().as_slice() {
            [css::Image::Url(u)] if u.url.starts_with('#') => Some(u.url[1..].to_string()),
            images if images.iter().all(|i| matches!(i, css::Image::None)) => None,
            _ => {
                record("mask", "", "a mask on an svg element other than one url(#id) is not supported");
                None
            }
        }
    }

    /// Whether an svg element's computed `filter` names an svg `<filter>`.
    fn svg_filtered(&self, node: NodeId) -> bool {
        self.styles.get(node).is_some_and(|s| matches!(s.filter().as_slice(), [typed::FilterOp::Url(_)]))
    }

    /// The affine map from the page coordinates of `id` (its own transform included) to the target, back to the nearest
    /// ancestor drawn through a projection, whose content is drawn upright in a texture of its own.
    fn screen_of(&self, id: Option<BoxId>) -> Homography {
        let mut m = Homography::from_affine(Affine::IDENTITY.0);
        let mut cur = id;
        while let Some(b) = cur {
            if let Some(s) = self.style(b) {
                let plane = self.plane(b, s).flatten();
                if plane.as_affine().is_none() {
                    break;
                }
                m = plane.mul(&m);
            }
            cur = self.layout.get(b).parent;
        }
        m
    }

    /// `filter: url(#id)` on an html element: the `<filter>` element is read as if it filtered a rect of the element's border box.
    fn css_svg_filter(&self, id: &str, rect: Rect) -> Result<Filter, String> {
        let doc = self.doc.ok_or("the page has no document to find the filter in")?;
        let node = doc.get_element_by_id(id).filter(|n| doc.tag(*n) == Some("filter")).ok_or_else(|| format!("no <filter id=\"{id}\"> in the page"))?;
        let mut def = String::new();
        write_svg(doc, self.styles, &self.layout.svg_text, node, false, rect, &[], &mut def);
        let (w, h) = (rect.w.max(1.0), rect.h.max(1.0));
        let markup = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><defs>{def}</defs><rect width=\"{w}\" height=\"{h}\" filter=\"url(#{id})\"/></svg>"
        );
        svgfilter::resolve(&markup, (rect.x, rect.y)).map(|(f, _)| Filter::Svg(f))
    }
}

/// Whether `m` keeps the axes upright and unflipped, the only maps under which a layer's svg filter runs in page pixels.
fn upright(m: &Homography) -> bool {
    m.as_affine().is_some_and(|a| a[1].abs() < 1e-9 && a[2].abs() < 1e-9 && a[0] > 0.0 && a[3] > 0.0)
}

/// `base` grown to hold the region of every svg filter in `filters`, in the layer's coordinates.
fn filter_bounds(filters: &[Filter], base: Rect) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (base.x as f64, base.y as f64, (base.x + base.w) as f64, (base.y + base.h) as f64);
    for f in filters {
        let Filter::Svg(svg) = f else { continue };
        let (r, [a, b, c, d, e, g]) = (svg.filter.rect(), svg.to_layer);
        for (x, y) in [(r.left(), r.top()), (r.right(), r.top()), (r.left(), r.bottom()), (r.right(), r.bottom())] {
            let (px, py) = (a * x as f64 + c * y as f64 + e, b * x as f64 + d * y as f64 + g);
            (x0, y0, x1, y1) = (x0.min(px), y0.min(py), x1.max(px), y1.max(py));
        }
    }
    Rect { x: x0 as f32, y: y0 as f32, w: (x1 - x0) as f32, h: (y1 - y0) as f32 }
}

/// Elements that paint nothing by themselves but are named by others.
fn is_definition(doc: &Document, node: NodeId) -> bool {
    matches!(
        doc.tag(node).map(str::to_ascii_lowercase).as_deref(),
        Some("defs" | "filter" | "lineargradient" | "radialgradient" | "pattern" | "mask" | "clippath" | "symbol" | "style" | "title" | "desc" | "marker")
    )
}

const MAX_TILES: usize = 2048;

/// `image-rendering` of a box asks for nearest sampling.
fn pixelated(s: &ComputedStyle) -> bool {
    s.image_rendering() != typed::ImageRendering::Auto
}

fn repeats_on(a: RepeatAxis) -> bool {
    a != RepeatAxis::NoRepeat
}

fn round_tile(tile: (f32, f32), area: &Rect, repeat: BackgroundRepeat) -> (f32, f32) {
    let fit = |t: f32, a: f32, axis: RepeatAxis| if axis == RepeatAxis::Round && t > 0.0 { a / (a / t).round().max(1.0) } else { t };
    (fit(tile.0, area.w, repeat.x), fit(tile.1, area.h, repeat.y))
}

fn escape(s: &str, out: &mut String) {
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
fn paint_attr(s: &ComputedStyle, p: &Paint) -> String {
    match p {
        Paint::None => "none".into(),
        Paint::Color(c) => {
            let c = s.resolve_color(*c);
            if c.a == 255 { format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b) } else { format!("rgba({},{},{},{})", c.r, c.g, c.b, c.a as f32 / 255.0) }
        }
        Paint::Url(u) => format!("url({u})"),
    }
}

/// The opening tag of the root `<svg>`, sized to `rect`, with computed paint values.
fn write_svg_open(doc: &Document, styles: &StyleMap, text: &SvgTexts, node: NodeId, rect: Rect, out: &mut String) {
    if let NodeKind::Element(el) = &doc.node(node).kind {
        write_open(doc, styles, text, node, el, true, rect, &[], out);
        out.push('>');
    }
}

#[allow(clippy::too_many_arguments)]
fn write_open(doc: &Document, styles: &StyleMap, text: &SvgTexts, node: NodeId, el: &ve_dom::Element, root: bool, rect: Rect, skip: &[&str], out: &mut String) {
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
fn leftover_style(style: &str, computed: Option<&ComputedStyle>, written: impl Fn(&str) -> bool) -> String {
    let vars = computed.map_or_else(Default::default, ComputedStyle::custom_map);
    parse_declarations(style)
        .into_iter()
        .filter(|d| !d.name.starts_with("--") && !written(&d.name))
        .filter_map(|d| Some(format!("{}:{}", d.name, substitute_vars(&d.value, &vars)?)))
        .collect::<Vec<_>>()
        .join(";")
}

type SvgTexts = HashMap<NodeId, ve_layout::SvgText>;

/// The computed text properties of an svg element as the attributes usvg reads. The font is named by its file.
fn text_attrs(doc: &Document, node: NodeId, s: &ComputedStyle, text: Option<&ve_layout::SvgText>) -> Vec<(&'static str, Option<String>)> {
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
fn box_attrs(doc: &Document, node: NodeId, s: &ComputedStyle, root: bool, rect: Rect) -> Vec<(&'static str, Option<String>)> {
    let clip = match s.clip_path() {
        Some(css::ClipPath::Url(u)) => Some(format!("url({})", u.url)),
        Some(c) if !root => {
            record("clip-path", &convert::css_text(c), "a css clip-path shape on an svg element is not supported");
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
#[allow(clippy::too_many_arguments, reason = "one node of the walk; every argument is the state of the walk")]
fn write_svg(doc: &Document, styles: &StyleMap, text: &SvgTexts, node: NodeId, root: bool, rect: Rect, skip: &[&str], out: &mut String) {
    match &doc.node(node).kind {
        NodeKind::Text(t) => escape(t, out),
        NodeKind::Element(el) => {
            if !root && styles.get(node).is_some_and(|s| s.display() == typed::Display::None) {
                return;
            }
            write_open(doc, styles, text, node, el, root, rect, skip, out);
            out.push('>');
            for c in doc.children(node) {
                write_svg(doc, styles, text, *c, false, rect, &[], out);
            }
            out.push_str("</");
            out.push_str(&el.tag);
            out.push('>');
        }
        _ => {}
    }
}

/// The ids an element names with `url(#id)` or `href="#id"`, in its attributes or its computed style.
fn named_ids(doc: &Document, styles: &StyleMap, node: NodeId) -> Vec<String> {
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
        if let Some(css::ClipPath::Url(u)) = s.clip_path() {
            ids.extend(u.url.strip_prefix('#').map(str::to_string));
        }
    }
    ids
}

/// Every element outside `root` that `root`'s subtree names, and what those name in turn, in document order.
fn referenced(doc: &Document, styles: &StyleMap, root: NodeId) -> Vec<NodeId> {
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

fn has_ancestor_in(doc: &Document, list: &[NodeId], node: NodeId) -> bool {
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
fn defs_for(doc: &Document, styles: &StyleMap, text: &SvgTexts, node: NodeId, rect: Rect) -> String {
    let refs = referenced(doc, styles, node);
    if refs.is_empty() {
        return String::new();
    }
    let mut out = String::from("<defs>");
    for r in refs {
        write_svg(doc, styles, text, r, false, rect, &[], &mut out);
    }
    out.push_str("</defs>");
    out
}

/// Chrome draws a replaced element's pixels on whole device pixels. The CPU compositor also gives different bytes for the same
/// scaled picture at a fractional offset depending on what it drew before, so a pixel grid keeps frames deterministic.
fn snap(r: Rect, device_scale: f32) -> Rect {
    let whole = |v: f32| (v * device_scale).round() / device_scale;
    let (x0, y0, x1, y1) = (whole(r.x), whole(r.y), whole(r.x + r.w), whole(r.y + r.h));
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// A projected layer keeps its compositing (opacity, blend, isolation); its clip and filters move to an inner layer, so they apply
/// in the element's own plane before the projection, as in Chrome. The filters of a layer with a backdrop move inward too: Chrome
/// filters the backdrop (by the colour functions only) and the content apart.
fn split_layer(mut l: LayerParams) -> Vec<LayerParams> {
    let mut inner = LayerParams::default();
    if l.projection.is_some() {
        inner.clip = l.clip.take();
    }
    if l.projection.is_some() || l.backdrop.is_some() {
        inner.filters = std::mem::take(&mut l.filters);
    }
    if inner == LayerParams::default() { vec![l] } else { vec![l, inner] }
}

fn outline(polygon: &[[f64; 3]]) -> Clip {
    let points: Vec<String> = polygon.iter().map(|[x, y, _]| format!("{x:.3} {y:.3}")).collect();
    Clip::Path(format!("M {} Z", points.join(" L ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::resolved;
    use ve_layout::{LayoutBox, TextLayout};

    fn add(tree: &mut LayoutTree, node: NodeId, rect: Rect, parent: Option<BoxId>) -> BoxId {
        tree.push(LayoutBox {
            node,
            kind: BoxKind::Block,
            rect,
            parent,
            children: vec![],
            text: None::<TextLayout>,
            border: Default::default(),
            padding: Default::default(),
            lines: vec![],
        })
    }

    #[test]
    fn a_gradient_is_laid_over_the_padding_box_and_tiles_under_the_border() {
        let (doc, styles) = resolved(
            "<html><head><style>#a{border:5px solid #000;background:repeating-linear-gradient(45deg,#fff 0 4px,transparent 4px 11px)}</style></head><body><div id=a></div></body></html>",
        );
        let a = doc.get_element_by_id("a").unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, doc.document_element().unwrap(), Rect { x: 0.0, y: 0.0, w: 200.0, h: 200.0 }, None);
        let b = add(&mut tree, a, Rect { x: 10.0, y: 10.0, w: 110.0, h: 60.0 }, Some(r));
        let edges = ve_layout::Edges { top: 5.0, right: 5.0, bottom: 5.0, left: 5.0 };
        tree.boxes[b.0 as usize].border = edges;
        let list = build_display_list(&tree, &styles, 200, 200);
        let tiles: Vec<Rect> = list
            .items
            .iter()
            .filter_map(|i| match i {
                DisplayItem::FillRect { rect, brush: crate::Brush::Linear { .. }, .. } => Some(*rect),
                _ => None,
            })
            .collect();
        assert!(tiles.contains(&Rect { x: 15.0, y: 15.0, w: 100.0, h: 50.0 }), "{tiles:?}");
    }

    #[test]
    fn z_index_orders_siblings_and_opacity_makes_a_layer() {
        let (doc, styles) = resolved(
            "<html><head><style>#a,#b{background:#ff0000}#a{position:relative;z-index:5}#b{opacity:.5}</style></head><body><div id=a></div><div id=b></div></body></html>",
        );
        let a = doc.get_element_by_id("a").unwrap();
        let b = doc.get_element_by_id("b").unwrap();
        let root = doc.document_element().unwrap();
        let mut tree = LayoutTree::default();
        let full = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let r = add(&mut tree, root, full, None);
        add(&mut tree, a, Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, Some(r));
        add(&mut tree, b, Rect { x: 20.0, y: 0.0, w: 10.0, h: 10.0 }, Some(r));
        let list = build_display_list(&tree, &styles, 100, 100);
        let kinds: Vec<&str> = list
            .items
            .iter()
            .map(|i| match i {
                DisplayItem::FillRect { rect, .. } if rect.x == 0.0 => "a",
                DisplayItem::FillRect { .. } => "b",
                DisplayItem::PushLayer(_) => "push",
                DisplayItem::PopLayer => "pop",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, vec!["push", "b", "pop", "a"]);
    }

    #[test]
    fn overflow_clip_spares_an_absolute_child_whose_containing_block_is_outside() {
        let (doc, styles) = resolved(
            "<html><head><style>#w{overflow:hidden}#a{position:absolute;background:#ff0000}</style></head><body><div id=w><div id=a></div></div></body></html>",
        );
        let w = doc.get_element_by_id("w").unwrap();
        let a = doc.get_element_by_id("a").unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, doc.document_element().unwrap(), Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, None);
        let wb = add(&mut tree, w, Rect { x: 0.0, y: 0.0, w: 100.0, h: 0.0 }, Some(r));
        add(&mut tree, a, Rect { x: 10.0, y: 10.0, w: 20.0, h: 20.0 }, Some(wb));
        let list = build_display_list(&tree, &styles, 100, 100);
        let fill = list.items.iter().position(|i| matches!(i, DisplayItem::FillRect { rect, .. } if rect.x == 10.0)).unwrap();
        let pop = list.items.iter().position(|i| matches!(i, DisplayItem::PopLayer)).unwrap();
        assert!(fill > pop, "the absolute child is painted outside the clip layer");
    }

    #[test]
    fn root_overflow_hidden_clips_nothing() {
        let (doc, styles) = resolved("<html><head><style>html{overflow-x:hidden}#a{background:#ff0000}</style></head><body><div id=a></div></body></html>");
        let a = doc.get_element_by_id("a").unwrap();
        let root = doc.document_element().unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, root, Rect { x: 0.0, y: 0.0, w: 100.0, h: 0.0 }, None);
        add(&mut tree, a, Rect { x: 10.0, y: 10.0, w: 20.0, h: 20.0 }, Some(r));
        let list = build_display_list(&tree, &styles, 100, 100);
        assert!(!list.items.iter().any(|i| matches!(i, DisplayItem::PushLayer(_))));
    }

    #[test]
    fn transform_origin_is_baked_into_the_layer_matrix() {
        let (doc, styles) = resolved("<html><head><style>#a{transform:scale(2)}</style></head><body><div id=a></div></body></html>");
        let a = doc.get_element_by_id("a").unwrap();
        let mut tree = LayoutTree::default();
        add(&mut tree, a, Rect { x: 100.0, y: 100.0, w: 100.0, h: 100.0 }, None);
        let list = build_display_list(&tree, &styles, 400, 400);
        let DisplayItem::PushLayer(l) = &list.items[0] else { panic!("no layer") };
        assert_eq!(l.transform.0, [2.0, 0.0, 0.0, 2.0, -150.0, -150.0]);
    }

    fn layers_of(html: &str) -> Vec<LayerParams> {
        let (doc, styles) = resolved(html);
        let (p, a) = (doc.get_element_by_id("p").unwrap(), doc.get_element_by_id("a").unwrap());
        let mut tree = LayoutTree::default();
        let pb = add(&mut tree, p, Rect { x: 0.0, y: 0.0, w: 400.0, h: 200.0 }, None);
        add(&mut tree, a, Rect { x: 100.0, y: 50.0, w: 200.0, h: 100.0 }, Some(pb));
        let list = build_display_list(&tree, &styles, 400, 200);
        list.items.iter().filter_map(|i| if let DisplayItem::PushLayer(l) = i { Some(l.clone()) } else { None }).collect()
    }

    #[test]
    fn a_rotate_y_under_the_parent_perspective_is_a_projection_about_the_perspective_origin() {
        let ls =
            layers_of("<style>#p{perspective:400px;perspective-origin:0 0}#a{transform:rotateY(30deg);background:red}</style><div id=p><div id=a></div></div>");
        let p = ls[0].projection.expect("projected");
        let m = p.matrix;
        let at = |x: f64, y: f64| ((m[0] * x + m[1] * y + m[2]) / (m[6] * x + m[7] * y + m[8]), (m[3] * x + m[4] * y + m[5]) / (m[6] * x + m[7] * y + m[8]));
        let (cx, cy) = at(200.0, 100.0);
        assert!((cx - 200.0).abs() < 1e-9 && (cy - 100.0).abs() < 1e-9, "the origin stays: {cx} {cy}");
        let (rx, _) = at(300.0, 100.0);
        let z = 100.0 * 30f64.to_radians().sin();
        let want = 400.0 * (200.0 + 100.0 * 30f64.to_radians().cos()) / (400.0 + z);
        assert!((rx - want).abs() < 1e-4, "{rx} {want}");
        assert_eq!(ls[0].transform, Affine::IDENTITY);
    }

    #[test]
    fn a_projected_layer_keeps_its_clip_and_filter_inside_its_plane() {
        let ls = layers_of("<style>#a{transform:perspective(300px) rotateX(20deg);filter:blur(2px);opacity:.5}</style><div id=p><div id=a></div></div>");
        assert_eq!(ls.len(), 2);
        assert!(ls[0].projection.is_some() && ls[0].filters.is_empty() && ls[0].opacity == 0.5);
        assert!(ls[1].projection.is_none() && !ls[1].filters.is_empty() && ls[1].opacity == 1.0);
    }

    #[test]
    fn a_hidden_back_face_draws_nothing_and_a_flat_3d_transform_stays_affine() {
        let ls = layers_of("<style>#a{transform:rotateY(180deg);backface-visibility:hidden;background:red}</style><div id=p><div id=a></div></div>");
        assert!(ls.is_empty());
        let ls = layers_of("<style>#a{transform:rotateX(60deg) translateZ(50px)}</style><div id=p><div id=a></div></div>");
        assert!(ls[0].projection.is_none());
        assert!((ls[0].transform.0[3] - 0.5).abs() < 1e-6, "{:?}", ls[0].transform);
    }

    fn reds_of(html: &str) -> Vec<u8> {
        let (doc, styles) = resolved(html);
        let id = |n: &str| doc.get_element_by_id(n).unwrap();
        let mut tree = LayoutTree::default();
        let r = Rect { x: 100.0, y: 50.0, w: 200.0, h: 200.0 };
        let pb = add(&mut tree, id("p"), r, None);
        add(&mut tree, id("a"), r, Some(pb));
        add(&mut tree, id("b"), r, Some(pb));
        let list = build_display_list(&tree, &styles, 400, 300);
        list.items
            .iter()
            .filter_map(|i| match i {
                DisplayItem::FillRect { brush: Brush::Solid(c), .. } => Some(c.r),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_child_with_preserve_3d_and_no_transform_extends_the_context() {
        let html = "<style>div{transform-style:preserve-3d}#a{background:rgb(10,0,0);transform:translateZ(20px)}#b{background:rgb(20,0,0);transform:translateZ(1px)}</style><div id=p><div id=group><div id=a></div></div><div id=b></div></div>";
        let (doc, styles) = resolved(html);
        let id = |n: &str| doc.get_element_by_id(n).unwrap();
        let mut tree = LayoutTree::default();
        let r = Rect { x: 100.0, y: 50.0, w: 200.0, h: 200.0 };
        let p = add(&mut tree, id("p"), r, None);
        let group = add(&mut tree, id("group"), Rect { w: 0.0, h: 0.0, ..r }, Some(p));
        add(&mut tree, id("a"), r, Some(group));
        add(&mut tree, id("b"), r, Some(p));
        let reds: Vec<u8> = build_display_list(&tree, &styles, 400, 300)
            .items
            .iter()
            .filter_map(|i| match i {
                DisplayItem::FillRect { brush: Brush::Solid(c), .. } => Some(c.r),
                _ => None,
            })
            .collect();
        assert_eq!(reds, [20, 10], "a is nearer than b, so it is drawn last");
    }

    #[test]
    fn a_preserve_3d_context_draws_its_planes_back_to_front() {
        let _ = ve_dom::diag::take();
        let page = |far: &str| {
            format!(
                "<style>#p{{perspective:600px;transform-style:preserve-3d}}#a{{background:rgb(10,0,0);transform:translateZ({far})}}#b{{background:rgb(20,0,0);transform:translateZ(1px)}}</style><div id=p><div id=a></div><div id=b></div></div>"
            )
        };
        assert_eq!(reds_of(&page("50px")), vec![20, 10], "the nearer plane is drawn last");
        assert_eq!(reds_of(&page("-50px")), vec![10, 20]);
        let flat = page("50px").replace("transform-style:preserve-3d", "transform-style:preserve-3d;opacity:0.5");
        assert_eq!(reds_of(&flat), vec![10, 20], "opacity flattens: DOM order");
        assert!(ve_dom::diag::take_problems().is_empty());
        let crossing = "<style>#p{transform-style:preserve-3d}#a{background:red;transform:rotateY(40deg)}#b{background:blue;transform:rotateY(-40deg)}</style><div id=p><div id=a></div><div id=b></div></div>";
        assert_eq!(reds_of(crossing), vec![0, 255, 0], "the second plane is cut in two");
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn svg_box_serialises_with_css_paint_and_rect_size() {
        let (doc, styles) = resolved(
            "<html><head><style>#c{fill:blue}</style></head><body><svg id=s viewBox='0 0 10 10'><circle id=c cx=5 cy=5 r=4 fill=red></circle></svg></body></html>",
        );
        let s = doc.get_element_by_id("s").unwrap();
        let mut tree = LayoutTree::default();
        tree.push(LayoutBox {
            node: s,
            kind: BoxKind::Svg,
            rect: Rect { x: 10.0, y: 20.0, w: 80.0, h: 40.0 },
            parent: None,
            children: vec![],
            text: None,
            border: Default::default(),
            padding: Default::default(),
            lines: vec![],
        });
        let list = build_display_list_with_doc(&doc, &tree, &styles, 200, 100);
        let DisplayItem::Svg { markup, rect, .. } = &list.items[0] else { panic!("no svg item") };
        assert_eq!(rect.w, 80.0);
        assert!(markup.contains("width=\"80\" height=\"40\""), "{markup}");
        assert!(markup.contains("fill=\"#0000ff\"") && !markup.contains("fill=\"red\""), "{markup}");
    }

    #[test]
    fn svg_children_serialise_css_transform_opacity_and_display_none() {
        let html = "<html><head><style>#g{translate:10px 20px;opacity:0.5}#h{display:none}</style></head><body><svg id=s viewBox='0 0 100 100'><g id=g><rect width=10 height=10/></g><g id=h><rect width=10 height=10/></g></svg></body></html>";
        let (doc, styles) = resolved(html);
        let s = doc.get_element_by_id("s").unwrap();
        let mut tree = LayoutTree::default();
        tree.push(LayoutBox {
            node: s,
            kind: BoxKind::Svg,
            rect: Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 },
            parent: None,
            children: vec![],
            text: None,
            border: Default::default(),
            padding: Default::default(),
            lines: vec![],
        });
        let list = build_display_list_with_doc(&doc, &tree, &styles, 100, 100);
        let DisplayItem::Svg { markup, .. } = &list.items[0] else { panic!("no svg item") };
        assert!(markup.contains("transform=\"matrix(1 0 0 1 10 20)\""), "{markup}");
        assert!(markup.contains("opacity=\"0.5\""), "{markup}");
        assert!(!markup.contains("id=\"h\""), "{markup}");
    }

    fn svg_markup(html: &str) -> String {
        let (doc, styles) = resolved(html);
        let s = doc.get_element_by_id("s").unwrap();
        let mut tree = LayoutTree::default();
        tree.push(LayoutBox {
            node: s,
            kind: BoxKind::Svg,
            rect: Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 },
            parent: None,
            children: vec![],
            text: None,
            border: Default::default(),
            padding: Default::default(),
            lines: vec![],
        });
        let list = build_display_list_with_doc(&doc, &tree, &styles, 100, 100);
        list.items.iter().filter_map(|i| if let DisplayItem::Svg { markup, .. } = i { Some(markup.to_string()) } else { None }).collect()
    }

    #[test]
    fn author_css_turns_off_the_presentation_attributes_of_an_svg_element_and_their_absence_keeps_them() {
        let body = "<svg id=s><clipPath id=c><rect width=9 height=9 /></clipPath><rect id=r width=10 height=10 opacity='.5' transform='rotate(30 5 5)' clip-path='url(#c)' /></svg>";
        let kept = svg_markup(&format!("<html><body>{body}</body></html>"));
        for attr in ["opacity=\"0.5\"", "transform=\"rotate(30 5 5)\"", "clip-path=\"url(#c)\""] {
            assert!(kept.contains(attr), "{attr} in {kept}");
        }
        let off = svg_markup(&format!("<html><head><style>#r{{opacity:1;transform:none;clip-path:none}}</style></head><body>{body}</body></html>"));
        for attr in [" opacity=", "transform=", "clip-path="] {
            assert!(!off.contains(attr), "{attr} in {off}");
        }
        let replaced = svg_markup(&format!("<html><head><style>#r{{opacity:.25;transform:translate(3px,4px)}}</style></head><body>{body}</body></html>"));
        assert!(replaced.contains("opacity=\"0.25\"") && replaced.contains("transform=\"matrix(1 0 0 1 3 4)\""), "{replaced}");
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn a_css_filter_or_mask_of_none_turns_off_the_svg_attribute() {
        let defs = "<filter id=f><feOffset dx='4'/></filter><mask id=m><rect width=9 height=9 fill=white /></mask>";
        let html = |css: &str| {
            format!(
                "<html><head><style>{css}</style></head><body><svg id=s>{defs}<rect id=r width=10 height=10 filter='url(#f)' /><rect id=q width=10 height=10 mask='url(#m)' /></svg></body></html>"
            )
        };
        let markup = svg_markup(&html("#r{filter:none} #q{mask:none}"));
        assert!(!markup.contains("filter=\"url") && !markup.contains("mask=\"url"), "{markup}");
        let (doc, styles) = resolved(&html(""));
        let s = doc.get_element_by_id("s").unwrap();
        let mut tree = LayoutTree::default();
        tree.push(LayoutBox {
            node: s,
            kind: BoxKind::Svg,
            rect: Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 },
            parent: None,
            children: vec![],
            text: None,
            border: Default::default(),
            padding: Default::default(),
            lines: vec![],
        });
        let list = build_display_list_with_doc(&doc, &tree, &styles, 100, 100);
        assert!(
            list.items.iter().any(|i| matches!(i, DisplayItem::PushLayer(l) if matches!(l.filters.as_slice(), [Filter::Svg(_)]))),
            "the attribute filters without css"
        );
        assert!(list.items.iter().any(|i| matches!(i, DisplayItem::PushLayer(l) if l.blend == BlendMode::DestinationIn)), "the attribute masks without css");
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn presentation_attributes_of_html_elements_are_not_css() {
        let (doc, styles) = resolved("<div id=a opacity='.5' filter='url(#f)' transform='scale(2)'></div>");
        let s = styles.get(doc.get_element_by_id("a").unwrap()).unwrap();
        assert!(s.opacity() == 1.0 && s.filter().is_empty() && s.transform().is_empty());
    }

    #[test]
    fn body_background_becomes_the_canvas() {
        let (doc, styles) = resolved("<html><head><style>body{background:#102030}</style></head><body></body></html>");
        let root = doc.document_element().unwrap();
        let body = doc.body().unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, root, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, None);
        add(&mut tree, body, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, Some(r));
        let list = build_display_list_with_doc(&doc, &tree, &styles, 100, 100);
        assert_eq!(list.background, Rgba::new(16, 32, 48, 255));
        assert!(list.items.is_empty());
    }

    fn layers_with_doc(html: &str) -> Vec<LayerParams> {
        let (doc, styles) = resolved(html);
        let (p, a) = (doc.get_element_by_id("p").unwrap(), doc.get_element_by_id("a").unwrap());
        let mut tree = LayoutTree::default();
        let pb = add(&mut tree, p, Rect { x: 0.0, y: 0.0, w: 400.0, h: 200.0 }, None);
        add(&mut tree, a, Rect { x: 100.0, y: 50.0, w: 200.0, h: 100.0 }, Some(pb));
        let list = build_display_list_with_doc(&doc, &tree, &styles, 400, 200);
        list.items.iter().filter_map(|i| if let DisplayItem::PushLayer(l) = i { Some(l.clone()) } else { None }).collect()
    }

    const OFFSET: &str = "<svg width=0 height=0><filter id=f x='-50%' y='0' width='200%' height='100%'><feOffset dx='10'/></filter></svg>";

    #[test]
    fn an_svg_filter_on_a_turned_element_runs_in_its_plane_and_an_upright_one_in_page_pixels() {
        let ls = layers_with_doc(&format!("{OFFSET}<div id=p><div id=a style='transform:rotate(30deg);filter:url(#f)'></div></div>"));
        assert_eq!(ls.len(), 2, "{ls:?}");
        let p = ls[0].projection.expect("a turned svg filter is projected");
        assert!((p.matrix[3] - 30f64.to_radians().sin()).abs() < 1e-6, "{:?}", p.matrix);
        assert!(p.bounds.x <= 0.0 && p.bounds.x + p.bounds.w >= 400.0, "the filter region fits: {:?}", p.bounds);
        assert!(matches!(ls[1].filters.as_slice(), [Filter::Svg(_)]) && ls[1].projection.is_none());
        let upright = layers_with_doc(&format!("{OFFSET}<div id=p><div id=a style='transform:translate(5px,0) scale(2);filter:url(#f)'></div></div>"));
        assert!(upright.len() == 1 && upright[0].projection.is_none() && upright[0].transform.0[0] == 2.0, "{upright:?}");
        let under = layers_with_doc(&format!("{OFFSET}<div id=p style='transform:scaleX(-1)'><div id=a style='filter:url(#f)'></div></div>"));
        assert!(
            under.iter().any(|l| l.projection.is_some_and(|p| p.matrix[0] == 1.0)),
            "a mirrored parent makes the child's own plane a projection: {under:?}"
        );
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn the_filter_attribute_of_an_outer_svg_filters_its_box() {
        let ls = layers_with_doc(&format!("{OFFSET}<div id=p><svg id=a filter='url(#f)'></svg></div>"));
        assert!(ls.iter().any(|l| matches!(l.filters.as_slice(), [Filter::Svg(_)])), "{ls:?}");
        let blurred = layers_with_doc(&format!("{OFFSET}<div id=p><svg id=a filter='url(#f)' style='filter:blur(2px)'></svg></div>"));
        assert!(blurred.iter().any(|l| matches!(l.filters.as_slice(), [Filter::Blur(_)])), "the css property wins: {blurred:?}");
        let none = layers_with_doc(&format!("<style>svg{{filter:none}}</style>{OFFSET}<div id=p><svg id=a filter='url(#f)'></svg></div>"));
        assert!(none.iter().all(|l| l.filters.is_empty()), "a specified none turns the attribute off: {none:?}");
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    fn items_with_doc(html: &str) -> Vec<DisplayItem> {
        let (doc, styles) = resolved(html);
        let (p, a) = (doc.get_element_by_id("p").unwrap(), doc.get_element_by_id("a").unwrap());
        let mut tree = LayoutTree::default();
        let pb = add(&mut tree, p, Rect { x: 0.0, y: 0.0, w: 400.0, h: 200.0 }, None);
        add(&mut tree, a, Rect { x: 100.0, y: 50.0, w: 200.0, h: 100.0 }, Some(pb));
        build_display_list_with_doc(&doc, &tree, &styles, 400, 200).items
    }

    #[test]
    fn an_svg_mask_draws_its_region_through_a_luminance_filter_unless_it_works_on_alpha() {
        let mask = |attrs: &str| format!("<svg width=0 height=0><mask id=m {attrs}><circle cx=50 cy=50 r=40 fill=white /></mask></svg>");
        let items = items_with_doc(&format!("{}<div id=p><div id=a style='background:red;mask-image:url(#m)'></div></div>", mask("")));
        let svg = items
            .iter()
            .find_map(|i| if let DisplayItem::Svg { rect, markup, .. } = i { Some((*rect, markup.clone())) } else { None })
            .expect("the mask is drawn");
        let r = svg.0;
        assert!(
            [r.x - 80.0, r.y - 40.0, r.w - 240.0, r.h - 120.0].iter().all(|d| d.abs() < 1e-3),
            "the default region is the box grown by 10% on each side: {r:?}"
        );
        assert!(svg.1.contains("<circle") && svg.1.contains("vawe-mask-region"), "{}", svg.1);
        let luminance =
            |items: &[DisplayItem]| items.iter().any(|i| matches!(i, DisplayItem::PushLayer(l) if matches!(l.filters.as_slice(), [Filter::Svg(_)])));
        assert!(luminance(&items));
        let alpha = items_with_doc(&format!("{}<div id=p><div id=a style='background:red;mask-image:url(#m)'></div></div>", mask("mask-type=alpha")));
        assert!(!luminance(&alpha));
        let forced = items_with_doc(&format!(
            "{}<div id=p><div id=a style='background:red;mask-image:url(#m);mask-mode:luminance'></div></div>",
            mask("mask-type=alpha")
        ));
        assert!(luminance(&forced), "mask-mode overrides mask-type");
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn a_mask_inside_a_mask_and_a_missing_mask_are_refused() {
        let nested = "<svg width=0 height=0><mask id=n><rect width=9 height=9 fill=white /></mask><mask id=m mask='url(#n)'><rect width=9 height=9 fill=white /></mask></svg>";
        items_with_doc(&format!("{nested}<div id=p><div id=a style='background:red;mask-image:url(#m)'></div></div>"));
        assert!(!ve_dom::diag::take_problems().is_empty());
        items_with_doc("<div id=p><div id=a style='background:red;mask-image:url(#none)'></div></div>");
        assert!(!ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn a_filtered_svg_background_tile_is_drawn_under_its_filter() {
        let grain = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='50' height='50'><filter id='n'><feTurbulence baseFrequency='0.9'/></filter><rect width='50' height='50' filter='url(%23n)'/></svg>";
        let (doc, styles) = resolved(&format!("<html><head><style>#g{{background-image:url(\"{grain}\")}}</style></head><body><div id=g></div></body></html>"));
        let mut tree = LayoutTree::default();
        add(&mut tree, doc.get_element_by_id("g").unwrap(), Rect { x: 0.0, y: 0.0, w: 100.0, h: 50.0 }, None);
        let list = build_display_list_with_doc(&doc, &tree, &styles, 100, 50);
        let filtered: Vec<&LayerParams> = list
            .items
            .iter()
            .filter_map(|i| if let DisplayItem::PushLayer(l) = i { Some(l) } else { None })
            .filter(|l| matches!(l.filters.as_slice(), [Filter::Svg(_)]))
            .collect();
        assert_eq!(filtered.len(), 2, "one filter layer per tile");
        let svgs: Vec<&str> = list.items.iter().filter_map(|i| if let DisplayItem::Svg { markup, .. } = i { Some(&**markup) } else { None }).collect();
        assert!(svgs.len() == 2 && svgs.iter().all(|m| !m.contains("url(#n)")), "{svgs:?}");
        assert!(ve_dom::diag::take_problems().is_empty());
    }

    #[test]
    fn a_backdrop_filter_marks_its_layer_and_its_roots_and_refuses_what_it_cannot_draw() {
        let _ = ve_dom::diag::take_problems();
        let (doc, styles) = resolved(
            "<html><body><div id=a style='opacity:.5'></div><div id=b style='backdrop-filter:blur(4px) saturate(2)'></div><div id=c style='backdrop-filter:blur(4px);rotate:10deg'></div><div id=d style='-webkit-backdrop-filter:blur(4px)'></div></body></html>",
        );
        let mut tree = LayoutTree::default();
        let area = Rect { x: 0.0, y: 0.0, w: 40.0, h: 30.0 };
        let root = add(&mut tree, doc.get_element_by_id("a").unwrap(), area, None);
        for id in ["b", "c", "d"] {
            add(&mut tree, doc.get_element_by_id(id).unwrap(), area, Some(root));
        }
        let list = build_display_list(&tree, &styles, 100, 100);
        let layers: Vec<&LayerParams> = list.items.iter().filter_map(|i| if let DisplayItem::PushLayer(l) = i { Some(l) } else { None }).collect();
        assert!(layers.iter().any(|l| l.opacity == 0.5 && l.backdrop_root && l.backdrop.is_none()));
        let filtered: Vec<&Backdrop> = layers.iter().filter_map(|l| l.backdrop.as_ref()).collect();
        assert_eq!(filtered.len(), 1);
        assert_eq!((filtered[0].rect, filtered[0].filters.len()), (area, 2));
        assert!(ve_dom::diag::take_problems().join("\n").contains("rotated"));
    }

    #[test]
    fn a_filter_beside_a_backdrop_filter_colours_the_backdrop_and_the_content_apart() {
        let _ = ve_dom::diag::take_problems();
        let (doc, styles) = resolved("<html><body><div id=a style='backdrop-filter:blur(4px);filter:blur(2px) brightness(1.5)'></div></body></html>");
        let mut tree = LayoutTree::default();
        add(&mut tree, doc.get_element_by_id("a").unwrap(), Rect { x: 0.0, y: 0.0, w: 40.0, h: 30.0 }, None);
        let list = build_display_list(&tree, &styles, 100, 100);
        let layers: Vec<&LayerParams> = list.items.iter().filter_map(|i| if let DisplayItem::PushLayer(l) = i { Some(l) } else { None }).collect();
        let [outer, inner] = layers[..] else { panic!("{layers:?}") };
        assert!(outer.filters.is_empty() && inner.backdrop.is_none());
        assert!(matches!(outer.backdrop.as_ref().unwrap().filters[..], [Filter::Blur(b), Filter::Matrix(_)] if b == 4.0));
        assert!(matches!(inner.filters[..], [Filter::Blur(b), Filter::Matrix(_)] if b == 2.0));
        assert!(ve_dom::diag::take_problems().is_empty());
    }
}
