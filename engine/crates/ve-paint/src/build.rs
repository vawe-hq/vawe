//! LayoutTree + StyleMap to DisplayList: paint order (stacking contexts, z-index), decorations and effect layers.

use crate::css::{self, LenCtx, ShadowSpec};
use crate::{Affine, BlendMode, Brush, Clip, CornerRadii, DisplayItem, DisplayList, LayerParams, RasterImage};
use std::collections::HashMap;
use std::sync::Arc;
use ve_dom::{Document, NodeId, NodeKind};
use ve_layout::{BoxId, BoxKind, LayoutTree, Rect};
use ve_style::{ComputedStyle, Property, Rgba, StyleMap};

/// Display list without inline svg markup (an `<svg>` box draws nothing).
pub fn build_display_list(layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32) -> DisplayList {
    Builder::new(None, layout, styles, width, height).run()
}

pub fn build_display_list_with_doc(doc: &Document, layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32) -> DisplayList {
    Builder::new(Some(doc), layout, styles, width, height).run()
}

/// As `build_display_list_with_doc`, with the pixels of the `<canvas>` elements that a script drew on.
pub fn build_display_list_with_images(doc: &Document, layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32, images: &HashMap<NodeId, Arc<RasterImage>>) -> DisplayList {
    let mut b = Builder::new(Some(doc), layout, styles, width, height);
    b.images = Some(images);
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
    images: Option<&'a HashMap<NodeId, Arc<RasterImage>>>,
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

fn text_of(s: &ComputedStyle, p: Property) -> Option<String> {
    s.get(p).map(css::value_text)
}

impl<'a> Builder<'a> {
    fn new(doc: Option<&'a Document>, layout: &'a LayoutTree, styles: &'a StyleMap, width: u32, height: u32) -> Self {
        Builder { doc, layout, styles, width, height, items: Vec::new(), canvas_source: None, images: None }
    }

    fn style(&self, id: BoxId) -> Option<&'a ComputedStyle> {
        self.styles.get(self.layout.get(id).node)
    }

    fn font_size(&self, id: BoxId) -> f32 {
        let cx = LenCtx { percent_base: 16.0, font_size: 16.0, vw: self.width as f32, vh: self.height as f32 };
        let mut chain = Vec::new();
        let mut cur = Some(id);
        while let Some(b) = cur {
            chain.push(b);
            cur = self.layout.get(b).parent;
        }
        let mut size = 16.0;
        for b in chain.into_iter().rev() {
            if let Some(t) = self.style(b).and_then(|s| text_of(s, Property::FontSize))
                && let Some(v) = css::parse_len(&t, &LenCtx { percent_base: size, font_size: size, ..cx }) {
                    size = v;
                }
        }
        size
    }

    fn text_color(&self, id: BoxId) -> Rgba {
        let mut cur = Some(id);
        while let Some(b) = cur {
            if let Some(c) = self.style(b).and_then(|s| s.color(Property::Color)) {
                return c;
            }
            if let Some(c) = self.style(b).and_then(|s| text_of(s, Property::Color)).and_then(|t| css::parse_color(&t)) {
                return c;
            }
            cur = self.layout.get(b).parent;
        }
        Rgba::BLACK
    }

    fn cx(&self, id: BoxId, percent_base: f32) -> LenCtx {
        LenCtx { percent_base, font_size: self.font_size(id), vw: self.width as f32, vh: self.height as f32 }
    }

    fn color_prop(&self, id: BoxId, s: &ComputedStyle, p: Property) -> Option<Rgba> {
        if let Some(c) = s.color(p) {
            return Some(c);
        }
        let t = text_of(s, p)?;
        if t.eq_ignore_ascii_case("currentcolor") {
            return Some(self.text_color(id));
        }
        css::parse_color(&t)
    }

    fn run(mut self) -> DisplayList {
        let mut background = Rgba::TRANSPARENT;
        if let Some(root) = self.layout.root {
            let body = self
                .layout
                .get(root)
                .children
                .iter()
                .copied()
                .find(|c| self.doc.is_some_and(|d| d.tag(self.layout.get(*c).node) == Some("body")));
            let mut source = Some(root);
            let mut bg = self.style(root).and_then(|s| self.color_prop(root, s, Property::BackgroundColor)).filter(|c| c.a > 0);
            if bg.is_none()
                && let Some(b) = body {
                    bg = self.style(b).and_then(|s| self.color_prop(b, s, Property::BackgroundColor)).filter(|c| c.a > 0);
                    source = Some(b);
                }
            if let Some(c) = bg {
                background = c;
                self.canvas_source = source;
            }
            self.paint_tree(root);
        }
        DisplayList { width: self.width, height: self.height, background, items: self.items }
    }

    fn position_is_static(&self, s: &ComputedStyle) -> bool {
        text_of(s, Property::Position).is_none_or(|p| p == "static")
    }

    fn z_index(s: &ComputedStyle) -> Option<i32> {
        text_of(s, Property::ZIndex).and_then(|t| t.trim().parse().ok())
    }

    fn clips_overflow(s: &ComputedStyle) -> bool {
        text_of(s, Property::Overflow).is_some_and(|t| t.split_whitespace().any(|v| v != "visible"))
    }

    fn rect_of(&self, id: BoxId) -> Rect {
        self.layout.get(id).rect
    }

    /// Opacity, transform, filter, blend, clip-path and isolation of one element, if any is set.
    fn layer_params(&self, id: BoxId, s: &ComputedStyle) -> Option<LayerParams> {
        let rect = self.rect_of(id);
        let cx = self.cx(id, rect.w);
        let mut l = LayerParams::default();
        let mut any = false;
        if let Some(o) = text_of(s, Property::Opacity).and_then(|t| {
            let t = t.trim();
            match t.strip_suffix('%') {
                Some(p) => p.parse::<f32>().ok().map(|v| v / 100.0),
                None => t.parse::<f32>().ok(),
            }
        })
            && o < 1.0 {
                l.opacity = o.clamp(0.0, 1.0);
                any = true;
            }
        if let Some(t) = transform_text(s) {
            let m = css::parse_transform(&t, rect.w, rect.h, &cx);
            if !m.is_identity() {
                let (ox, oy) = text_of(s, Property::TransformOrigin)
                    .map(|o| css::parse_origin(&o, rect.w, rect.h, &cx))
                    .unwrap_or((rect.w / 2.0, rect.h / 2.0));
                let (px, py) = ((rect.x + ox) as f64, (rect.y + oy) as f64);
                l.transform = Affine::translate(px, py).then_after(m).then_after(Affine::translate(-px, -py));
                any = true;
            }
        }
        if let Some(t) = text_of(s, Property::Filter).filter(|t| t.trim() != "none") {
            l.filters = css::parse_filters(&t, self.text_color(id), &cx);
            any |= !l.filters.is_empty();
        }
        if let Some(t) = text_of(s, Property::MixBlendMode) {
            l.blend = parse_blend(&t);
            any |= l.blend != BlendMode::Normal;
        }
        if let Some(t) = text_of(s, Property::ClipPath).filter(|t| t.trim() != "none")
            && let Some(c) = css::parse_clip_path(&t, rect, &cx) {
                l.clip = Some(c);
                any = true;
            }
        if text_of(s, Property::Isolation).is_some_and(|t| t.trim() == "isolate") {
            l.isolate = true;
            any = true;
        }
        if any && l.clip.is_none() && l.filters.is_empty() && (l.opacity < 1.0 || l.blend != BlendMode::Normal || l.isolate) && text_of(s, Property::BoxShadow).is_none_or(|t| t.trim() == "none") {
            l.clip = Some(Clip::Rect { rect: self.ink_bounds(id), radii: CornerRadii::default() });
        }
        any.then_some(l)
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
        let m = 2.0 * self.font_size(id) + 8.0;
        Rect { x: r.x - m, y: r.y - m, w: r.w + 2.0 * m, h: r.h + 2.0 * m }
    }

    fn forms_context(&self, s: &ComputedStyle, layer: &Option<LayerParams>) -> bool {
        layer.is_some() || (!self.position_is_static(s) && Self::z_index(s).is_some())
    }

    fn subtree_blends(&self, id: BoxId) -> bool {
        self.layout.get(id).children.iter().any(|c| {
            self.style(*c).and_then(|s| text_of(s, Property::MixBlendMode)).is_some_and(|t| parse_blend(&t) != BlendMode::Normal) || self.subtree_blends(*c)
        })
    }

    /// Paints one element and everything inside it as a unit.
    fn paint_tree(&mut self, id: BoxId) {
        let style = self.style(id);
        let mut layer = style.and_then(|s| self.layer_params(id, s));
        if let (Some(s), None) = (style, &layer)
            && self.forms_context(s, &layer) && self.subtree_blends(id) {
                layer = Some(LayerParams { isolate: true, ..LayerParams::default() });
            }
        if let Some(l) = &layer {
            self.items.push(DisplayItem::PushLayer(l.clone()));
        }
        self.decor(id);
        self.paint_children(id);
        if layer.is_some() {
            self.items.push(DisplayItem::PopLayer);
        }
    }

    fn paint_children(&mut self, id: BoxId) {
        let b = self.layout.get(id);
        if b.kind == BoxKind::Svg {
            return;
        }
        let style = self.style(id);
        let clip = style.is_some_and(Self::clips_overflow);
        if clip {
            let rect = self.rect_of(id);
            let radii = style.map(|s| self.radii(id, s)).unwrap_or_default();
            self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
        }
        let mut g = Gathered::default();
        for c in self.layout.get(id).children.clone() {
            self.gather(c, &mut g);
        }
        g.neg.sort_by_key(|(z, _)| *z);
        g.pos.sort_by_key(|(z, _)| *z);
        for (_, c) in std::mem::take(&mut g.neg) {
            self.paint_tree(c);
        }
        for f in std::mem::take(&mut g.flow) {
            match f {
                Flow::Decor(c) => self.decor(c),
                Flow::Atomic(c) => self.paint_tree(c),
            }
        }
        for (_, c) in std::mem::take(&mut g.pos) {
            self.paint_tree(c);
        }
        if clip {
            self.items.push(DisplayItem::PopLayer);
        }
    }

    fn gather(&mut self, id: BoxId, g: &mut Gathered) {
        let style = self.style(id);
        if let Some(s) = style {
            let layer = self.layer_params(id, s);
            let positioned = !self.position_is_static(s);
            if self.forms_context(s, &layer) || positioned {
                let z = Self::z_index(s).unwrap_or(0);
                if z < 0 {
                    g.neg.push((z, id));
                } else {
                    g.pos.push((z, id));
                }
                return;
            }
            if Self::clips_overflow(s) {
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

    fn radii(&self, id: BoxId, s: &ComputedStyle) -> CornerRadii {
        let r = self.rect_of(id);
        text_of(s, Property::BorderRadius).map(|t| css::parse_radii(&t, r.w, r.h, &self.cx(id, r.w))).unwrap_or_default()
    }

    /// An element's own paint: shadows, background, border, text, svg.
    fn decor(&mut self, id: BoxId) {
        if self.style(id).and_then(|s| s.keyword(Property::Visibility)).is_some_and(|k| k == "hidden" || k == "collapse") {
            return;
        }
        let b = self.layout.get(id);
        let rect = b.rect;
        match b.kind {
            BoxKind::Text => {
                if let Some(t) = &b.text {
                    let color = self.text_color(id);
                    if color.a > 0 {
                        for run in &t.runs {
                            self.items.push(DisplayItem::Text { node: b.node, run: run.clone(), brush: Brush::Solid(color) });
                        }
                    }
                }
                return;
            }
            BoxKind::Svg => {
                if let Some(markup) = self.svg_markup(id) {
                    self.items.push(DisplayItem::Svg { node: b.node, rect, markup });
                }
                return;
            }
            _ => {}
        }
        let Some(s) = self.style(id) else { return };
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }
        let cx = self.cx(id, rect.w);
        let radii = self.radii(id, s);
        let current = self.text_color(id);
        let shadows = text_of(s, Property::BoxShadow).map(|t| css::parse_shadows(&t, current, &cx)).unwrap_or_default();
        for sh in shadows.iter().filter(|x| !x.inset) {
            self.push_shadow(rect, radii, sh);
        }
        let bg_is_canvas = self.canvas_source == Some(id);
        if !bg_is_canvas
            && let Some(c) = self.color_prop(id, s, Property::BackgroundColor).filter(|c| c.a > 0) {
                self.items.push(DisplayItem::FillRect { rect, radii, brush: Brush::Solid(c) });
            }
        let image = text_of(s, Property::BackgroundImage).or_else(|| {
            text_of(s, Property::Background).filter(|t| t.contains("gradient("))
        });
        if let Some(img) = image {
            let layers = css::gradient_layers(&img);
            for layer in layers.iter().rev() {
                let g = extract_gradient(layer);
                if let Some(brush) = css::parse_gradient(g, rect, current, &cx) {
                    self.items.push(DisplayItem::FillRect { rect, radii, brush });
                }
            }
        }
        for sh in shadows.iter().filter(|x| x.inset) {
            self.push_shadow(rect, radii, sh);
        }
        if let Some(t) = text_of(s, Property::Border)
            && let Some((width, color)) = self.parse_border(id, &t, current, &cx) {
                self.items.push(DisplayItem::StrokeRect { rect, radii, width, brush: Brush::Solid(color) });
            }
        let node = self.layout.get(id).node;
        if let Some(image) = self.images.and_then(|m| m.get(&node)) {
            let lb = self.layout.get(id);
            let (bd, pd) = (lb.border, lb.padding);
            let content = Rect { x: rect.x + bd.left + pd.left, y: rect.y + bd.top + pd.top, w: rect.w - bd.left - bd.right - pd.left - pd.right, h: rect.h - bd.top - bd.bottom - pd.top - pd.bottom };
            if content.w > 0.0 && content.h > 0.0 {
                let fit = s.keyword(Property::ObjectFit).unwrap_or("fill");
                let dest = crate::fit::fitted_rect(content, (image.width as f32, image.height as f32), fit, s.raw(Property::ObjectPosition));
                let spills = dest != content;
                if spills || radii != CornerRadii::default() {
                    let inner = (bd.left.max(bd.right).max(bd.top).max(bd.bottom)).max(0.0);
                    let radii = CornerRadii { top_left: (radii.top_left - inner).max(0.0), top_right: (radii.top_right - inner).max(0.0), bottom_right: (radii.bottom_right - inner).max(0.0), bottom_left: (radii.bottom_left - inner).max(0.0) };
                    self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: content, radii }), ..LayerParams::default() }));
                    self.items.push(DisplayItem::Image { node, rect: dest, image: image.clone() });
                    self.items.push(DisplayItem::PopLayer);
                } else {
                    self.items.push(DisplayItem::Image { node, rect: content, image: image.clone() });
                }
            }
        }
    }

    fn push_shadow(&mut self, rect: Rect, radii: CornerRadii, sh: &ShadowSpec) {
        if sh.color.a == 0 {
            return;
        }
        self.items.push(DisplayItem::BoxShadow {
            rect,
            radii,
            dx: sh.dx,
            dy: sh.dy,
            blur: sh.blur,
            spread: sh.spread,
            color: sh.color,
            inset: sh.inset,
        });
    }

    fn parse_border(&self, id: BoxId, text: &str, current: Rgba, cx: &LenCtx) -> Option<(f32, Rgba)> {
        let toks = css::split_ws(text);
        if toks.iter().any(|t| matches!(*t, "none" | "hidden")) {
            return None;
        }
        let mut width = 3.0;
        let mut color = current;
        for t in &toks {
            if t.eq_ignore_ascii_case("currentcolor") {
                color = self.text_color(id);
            } else if let Some(c) = css::parse_color(t) {
                color = c;
            } else if let Some(w) = css::parse_len(t, cx) {
                width = w;
            } else if *t == "thin" {
                width = 1.0;
            } else if *t == "medium" {
                width = 3.0;
            } else if *t == "thick" {
                width = 5.0;
            }
        }
        (width > 0.0 && color.a > 0).then_some((width, color))
    }

    fn svg_markup(&self, id: BoxId) -> Option<Arc<str>> {
        let doc = self.doc?;
        let node = self.layout.get(id).node;
        let rect = self.rect_of(id);
        let mut out = String::new();
        write_svg(doc, self.styles, node, true, rect, &mut out);
        Some(out.into())
    }
}

/// The gradient function inside one background layer (`url(..) center / cover, linear-gradient(..)` keeps just the function).
fn extract_gradient(layer: &str) -> &str {
    for key in ["linear-gradient(", "radial-gradient("] {
        if let Some(start) = layer.find(key) {
            let mut depth = 0;
            for (i, c) in layer[start..].char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            return &layer[start..start + i + 1];
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    layer
}

pub(crate) fn parse_blend(s: &str) -> BlendMode {
    match s.trim() {
        "multiply" => BlendMode::Multiply,
        "screen" => BlendMode::Screen,
        "overlay" => BlendMode::Overlay,
        "darken" => BlendMode::Darken,
        "lighten" => BlendMode::Lighten,
        "color-dodge" => BlendMode::ColorDodge,
        "color-burn" => BlendMode::ColorBurn,
        "hard-light" => BlendMode::HardLight,
        "soft-light" => BlendMode::SoftLight,
        "difference" => BlendMode::Difference,
        "exclusion" => BlendMode::Exclusion,
        "plus-lighter" => BlendMode::PlusLighter,
        _ => BlendMode::Normal,
    }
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

/// Serialises an `<svg>` subtree. Computed fill, stroke and stroke-* values replace the presentation attributes.
fn write_svg(doc: &Document, styles: &StyleMap, node: NodeId, root: bool, rect: Rect, out: &mut String) {
    match &doc.node(node).kind {
        NodeKind::Text(t) => escape(t, out),
        NodeKind::Element(el) => {
            let overrides = [
                (Property::Fill, "fill"),
                (Property::Stroke, "stroke"),
                (Property::StrokeWidth, "stroke-width"),
                (Property::StrokeLinecap, "stroke-linecap"),
                (Property::StrokeLinejoin, "stroke-linejoin"),
            ];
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
                if overrides.iter().any(|(p, n)| *n == lname && styles.get(node).is_some_and(|s| s.get(*p).is_some())) {
                    continue;
                }
                out.push(' ');
                out.push_str(&a.name);
                out.push_str("=\"");
                escape(&a.value, out);
                out.push('"');
            }
            if let Some(s) = styles.get(node) {
                for (p, n) in overrides {
                    if let Some(v) = s.get(p) {
                        out.push_str(&format!(" {n}=\""));
                        escape(&css::value_text(v), out);
                        out.push('"');
                    }
                }
            }
            out.push('>');
            for c in doc.children(node) {
                write_svg(doc, styles, *c, false, rect, out);
            }
            out.push_str("</");
            out.push_str(&el.tag);
            out.push('>');
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_layout::{LayoutBox, TextLayout};

    fn doc_and_styles(html: &str) -> (Document, StyleMap) {
        let doc = Document::parse(html);
        let styles = StyleMap::with_len(doc.len());
        (doc, styles)
    }

    fn add(tree: &mut LayoutTree, node: NodeId, rect: Rect, parent: Option<BoxId>) -> BoxId {
        tree.push(LayoutBox { node, kind: BoxKind::Block, rect, parent, children: vec![], text: None::<TextLayout>, border: Default::default(), padding: Default::default() })
    }

    fn set(styles: &mut StyleMap, node: NodeId, p: Property, raw: &str) {
        styles.get_mut(node).unwrap().set(p, ve_style::Value::Raw(raw.into()));
    }

    #[test]
    fn z_index_orders_siblings_and_opacity_makes_a_layer() {
        let (doc, mut styles) = doc_and_styles("<html><body><div id=a></div><div id=b></div></body></html>");
        let a = doc.get_element_by_id("a").unwrap();
        let b = doc.get_element_by_id("b").unwrap();
        let root = doc.document_element().unwrap();
        let mut tree = LayoutTree::default();
        let full = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let r = add(&mut tree, root, full, None);
        add(&mut tree, a, Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 }, Some(r));
        add(&mut tree, b, Rect { x: 20.0, y: 0.0, w: 10.0, h: 10.0 }, Some(r));
        for n in [a, b] {
            set(&mut styles, n, Property::BackgroundColor, "#ff0000");
        }
        set(&mut styles, a, Property::Position, "relative");
        set(&mut styles, a, Property::ZIndex, "5");
        set(&mut styles, b, Property::Opacity, "0.5");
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
    fn transform_origin_is_baked_into_the_layer_matrix() {
        let (doc, mut styles) = doc_and_styles("<html><body><div id=a></div></body></html>");
        let a = doc.get_element_by_id("a").unwrap();
        let mut tree = LayoutTree::default();
        add(&mut tree, a, Rect { x: 100.0, y: 100.0, w: 100.0, h: 100.0 }, None);
        set(&mut styles, a, Property::Transform, "scale(2)");
        let list = build_display_list(&tree, &styles, 400, 400);
        let DisplayItem::PushLayer(l) = &list.items[0] else { panic!("no layer") };
        assert_eq!(l.transform.0, [2.0, 0.0, 0.0, 2.0, -150.0, -150.0]);
    }

    #[test]
    fn svg_box_serialises_with_css_paint_and_rect_size() {
        let (doc, mut styles) = doc_and_styles("<html><body><svg id=s viewBox='0 0 10 10'><circle id=c cx=5 cy=5 r=4 fill=red></circle></svg></body></html>");
        let s = doc.get_element_by_id("s").unwrap();
        let c = doc.get_element_by_id("c").unwrap();
        let mut tree = LayoutTree::default();
        tree.push(LayoutBox { node: s, kind: BoxKind::Svg, rect: Rect { x: 10.0, y: 20.0, w: 80.0, h: 40.0 }, parent: None, children: vec![], text: None, border: Default::default(), padding: Default::default() });
        set(&mut styles, c, Property::Fill, "blue");
        let list = build_display_list_with_doc(&doc, &tree, &styles, 200, 100);
        let DisplayItem::Svg { markup, rect, .. } = &list.items[0] else { panic!("no svg item") };
        assert_eq!(rect.w, 80.0);
        assert!(markup.contains("width=\"80\" height=\"40\""), "{markup}");
        assert!(markup.contains("fill=\"blue\"") && !markup.contains("fill=\"red\""), "{markup}");
    }

    #[test]
    fn body_background_becomes_the_canvas() {
        let (doc, mut styles) = doc_and_styles("<html><body></body></html>");
        let root = doc.document_element().unwrap();
        let body = doc.body().unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, root, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, None);
        add(&mut tree, body, Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, Some(r));
        set(&mut styles, body, Property::BackgroundColor, "#102030");
        let list = build_display_list_with_doc(&doc, &tree, &styles, 100, 100);
        assert_eq!(list.background, Rgba::new(16, 32, 48, 255));
        assert!(list.items.is_empty());
    }
}

/// `translate`, `rotate`, `scale` and `transform` as one function list, in the order CSS applies them.
fn transform_text(s: &ComputedStyle) -> Option<String> {
    let mut out = String::new();
    let none = |t: &String| t.trim() == "none";
    if let Some(t) = text_of(s, Property::Translate).filter(|t| !none(t)) {
        let mut parts = t.split_whitespace();
        let (x, y) = (parts.next().unwrap_or("0"), parts.next().unwrap_or("0"));
        out.push_str(&format!("translate({x}, {y}) "));
    }
    if let Some(t) = text_of(s, Property::Rotate).filter(|t| !none(t)) {
        out.push_str(&format!("rotate({}) ", t.trim()));
    }
    if let Some(t) = text_of(s, Property::Scale).filter(|t| !none(t)) {
        let mut parts = t.split_whitespace();
        let x = parts.next().unwrap_or("1");
        out.push_str(&format!("scale({x}, {}) ", parts.next().unwrap_or(x)));
    }
    if let Some(t) = text_of(s, Property::Transform).filter(|t| !none(t)) {
        out.push_str(&t);
    }
    (!out.trim().is_empty()).then_some(out)
}
