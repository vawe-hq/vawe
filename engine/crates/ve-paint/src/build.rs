//! LayoutTree + StyleMap to DisplayList: paint order (stacking contexts, z-index), decorations and effect layers.

use crate::css::{self, LenCtx, ShadowSpec};
use crate::image::{self as geo, Position};
use crate::{Affine, BlendMode, Brush, Clip, CornerRadii, DisplayItem, DisplayList, Image, ImageCache, LayerParams, RasterImage};
use std::cell::RefCell;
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

/// As `build_display_list_with_images`, and the files of the page too (`<img>`, `background-image: url()`, svg `<image>`).
pub fn build_display_list_with_files(doc: &Document, layout: &LayoutTree, styles: &StyleMap, width: u32, height: u32, canvases: &HashMap<NodeId, Arc<RasterImage>>, files: Arc<ImageCache>) -> DisplayList {
    let mut b = Builder::new(Some(doc), layout, styles, width, height);
    b.images = Some(canvases);
    b.files = files;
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
    font_sizes: RefCell<HashMap<BoxId, f32>>,
    layers: RefCell<HashMap<BoxId, Option<LayerParams>>>,
    blends: RefCell<HashMap<BoxId, bool>>,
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
        Builder { doc, layout, styles, width, height, items: Vec::new(), canvas_source: None, images: None, files: ImageCache::without_files(), font_sizes: Default::default(), layers: Default::default(), blends: Default::default() }
    }

    fn style(&self, id: BoxId) -> Option<&'a ComputedStyle> {
        self.styles.get(self.layout.get(id).node)
    }

    fn font_size(&self, id: BoxId) -> f32 {
        if let Some(v) = self.font_sizes.borrow().get(&id) {
            return *v;
        }
        let parent = self.layout.get(id).parent.map_or(16.0, |p| self.font_size(p));
        let cx = LenCtx { percent_base: parent, font_size: parent, vw: self.width as f32, vh: self.height as f32 };
        let size = self.style(id).and_then(|s| text_of(s, Property::FontSize)).and_then(|t| css::parse_len(&t, &cx)).unwrap_or(parent);
        self.font_sizes.borrow_mut().insert(id, size);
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
        if self.files.root().is_some() {
            self.items.push(DisplayItem::Resources(self.files.clone()));
        }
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
        [Property::OverflowX, Property::OverflowY].into_iter().any(|p| s.keyword(p).is_some_and(|v| v != "visible"))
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
        if let Some(hit) = self.blends.borrow().get(&id) {
            return *hit;
        }
        let found = self.layout.get(id).children.iter().any(|c| {
            self.style(*c).and_then(|s| text_of(s, Property::MixBlendMode)).is_some_and(|t| parse_blend(&t) != BlendMode::Normal) || self.subtree_blends(*c)
        });
        self.blends.borrow_mut().insert(id, found);
        found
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
        let clip = style.is_some_and(Self::clips_overflow) && !self.overflow_goes_to_viewport(id);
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
        let escaping = clip && !self.is_containing_block(id);
        let mut escaped = Vec::new();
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
            if escaping && self.style(c).is_some_and(|s| text_of(s, Property::Position).is_some_and(|p| p == "absolute" || p == "fixed")) {
                escaped.push(c);
            } else {
                self.paint_tree(c);
            }
        }
        if clip {
            self.items.push(DisplayItem::PopLayer);
        }
        for c in escaped {
            self.paint_tree(c);
        }
    }

    /// An absolutely positioned child of a box that is not its own containing block is not clipped by that box's overflow.
    fn is_containing_block(&self, id: BoxId) -> bool {
        self.style(id).is_some_and(|s| {
            !self.position_is_static(s) || text_of(s, Property::Transform).is_some_and(|t| t.trim() != "none") || text_of(s, Property::Filter).is_some_and(|t| t.trim() != "none")
        })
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

    fn radii(&self, id: BoxId, s: &ComputedStyle) -> CornerRadii {
        let r = self.rect_of(id);
        let corners = [Property::BorderTopLeftRadius, Property::BorderTopRightRadius, Property::BorderBottomRightRadius, Property::BorderBottomLeftRadius];
        if corners.iter().all(|p| s.get(*p).is_none()) {
            return CornerRadii::default();
        }
        let text: Vec<String> = corners.iter().map(|p| text_of(s, *p).unwrap_or_else(|| "0".into())).collect();
        css::parse_radii(&text.join(" "), r.w, r.h, &self.cx(id, r.w))
    }

    /// An element's own paint: shadows, background, border, text, svg.
    fn decor(&mut self, id: BoxId) {
        if self.style(id).and_then(|s| s.keyword(Property::Visibility)).is_some_and(|k| k == "hidden" || k == "collapse") {
            return;
        }
        let b = self.layout.get(id);
        let rect = b.rect;
        let mut svg_item = None;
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
            BoxKind::Svg => svg_item = self.svg_markup(id).map(|markup| DisplayItem::Svg { node: b.node, rect, markup }),
            _ => {}
        }
        let Some(s) = self.style(id) else {
            self.items.extend(svg_item);
            return;
        };
        if rect.w <= 0.0 || rect.h <= 0.0 {
            self.items.extend(svg_item);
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
        self.paint_backgrounds(id, s, rect, radii, current);
        for sh in shadows.iter().filter(|x| x.inset) {
            self.push_shadow(rect, radii, sh);
        }
        self.items.extend(svg_item);
        self.push_border(id, s, rect, radii);
        if b.kind == BoxKind::Replaced && self.doc.is_some_and(|d| d.tag(b.node) == Some("img")) {
            self.paint_img(id, s, rect, radii);
        }
        let node = self.layout.get(id).node;
        if let Some(image) = self.images.and_then(|m| m.get(&node)) {
            let lb = self.layout.get(id);
            let (bd, pd) = (lb.border, lb.padding);
            let content = Rect { x: rect.x + bd.left + pd.left, y: rect.y + bd.top + pd.top, w: rect.w - bd.left - bd.right - pd.left - pd.right, h: rect.h - bd.top - bd.bottom - pd.top - pd.bottom };
            if content.w > 0.0 && content.h > 0.0 {
                let cx = self.cx(id, content.w);
                let pos = text_of(s, Property::ObjectPosition).map_or(Position::CENTER, |t| geo::parse_position(&t, &cx, Position::CENTER));
                let dest = snap(geo::object_rect(geo::parse_fit(s.keyword(Property::ObjectFit)), content, (image.width as f32, image.height as f32), pos));
                let content = snap(content);
                let image = &crate::resample::resized(image, dest.w as u32, dest.h as u32);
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

    fn list_of(s: &ComputedStyle, p: Property) -> Vec<String> {
        text_of(s, p).map(|t| css::split_top(&t, ',').iter().map(|x| x.trim().to_string()).collect()).unwrap_or_default()
    }

    fn padding_box(&self, id: BoxId, rect: Rect) -> Rect {
        let e = self.layout.get(id).border;
        Rect { x: rect.x + e.left, y: rect.y + e.top, w: (rect.w - e.left - e.right).max(0.0), h: (rect.h - e.top - e.bottom).max(0.0) }
    }

    /// `background-image` layers, last layer first so the first one ends on top.
    fn paint_backgrounds(&mut self, id: BoxId, s: &ComputedStyle, rect: Rect, radii: CornerRadii, current: Rgba) {
        let Some(image) = text_of(s, Property::BackgroundImage).or_else(|| text_of(s, Property::Background).filter(|t| t.contains("gradient(") || t.contains("url("))) else { return };
        let cx = self.cx(id, rect.w);
        let layers = css::gradient_layers(&image);
        let (sizes, positions, repeats) = (Self::list_of(s, Property::BackgroundSize), Self::list_of(s, Property::BackgroundPosition), Self::list_of(s, Property::BackgroundRepeat));
        let pick = |v: &[String], i: usize| -> String { if v.is_empty() { String::new() } else { v[i % v.len()].clone() } };
        let area = self.padding_box(id, rect);
        for (i, layer) in layers.iter().enumerate().rev() {
            let spec = geo::parse_size(&pick(&sizes, i), &cx);
            let pos = geo::parse_position(&pick(&positions, i), &cx, Position::default());
            let repeat = geo::parse_repeat(&pick(&repeats, i));
            if let Some(url) = url_of(layer) {
                self.paint_url_layer(id, rect, radii, area, &url, spec, pos, repeat);
                continue;
            }
            let g = extract_gradient(layer);
            if spec == geo::SizeSpec::Explicit(geo::Side::Auto, geo::Side::Auto) && pos == Position::default() && repeat.x && repeat.y {
                if let Some(brush) = css::parse_gradient(g, rect, current, &cx) {
                    self.items.push(DisplayItem::FillRect { rect, radii, brush });
                }
                continue;
            }
            let mut tile = geo::tile_size(spec, None, (area.w, area.h));
            if repeat.round {
                tile = round_tile(tile, &area, repeat);
            }
            if tile.0 <= 0.0 || tile.1 <= 0.0 {
                continue;
            }
            let (ox, oy) = geo::tile_origin(area, tile, pos);
            let xs = geo::axis_starts(ox, tile.0, rect.x, rect.x + rect.w, repeat.x);
            let ys = geo::axis_starts(oy, tile.1, rect.y, rect.y + rect.h, repeat.y);
            if xs.len() * ys.len() > MAX_TILES {
                continue;
            }
            self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
            for &y in &ys {
                for &x in &xs {
                    let t = Rect { x, y, w: tile.0, h: tile.1 };
                    if let Some(brush) = css::parse_gradient(g, t, current, &cx) {
                        self.items.push(DisplayItem::FillRect { rect: t, radii: CornerRadii::default(), brush });
                    }
                }
            }
            self.items.push(DisplayItem::PopLayer);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_url_layer(&mut self, id: BoxId, rect: Rect, radii: CornerRadii, area: Rect, url: &str, spec: geo::SizeSpec, pos: Position, repeat: geo::Repeat) {
        let Some(img) = self.files.load(url) else { return };
        let mut tile = geo::tile_size(spec, Some(img.size()), (area.w, area.h));
        if repeat.round {
            tile = round_tile(tile, &area, repeat);
        }
        if tile.0 <= 0.0 || tile.1 <= 0.0 {
            return;
        }
        let (ox, oy) = geo::tile_origin(area, tile, pos);
        match &img {
            Image::Raster(r) => {
                let image = self.files.fit(r, (tile.0 * 1.5).ceil() as u32, (tile.1 * 1.5).ceil() as u32);
                self.items.push(DisplayItem::Picture { clip: rect, radii, image, dest: Rect { x: ox, y: oy, w: tile.0, h: tile.1 }, repeat_x: repeat.x, repeat_y: repeat.y });
            }
            Image::Svg(svg) => {
                let xs = geo::axis_starts(ox, tile.0, rect.x, rect.x + rect.w, repeat.x);
                let ys = geo::axis_starts(oy, tile.1, rect.y, rect.y + rect.h, repeat.y);
                if xs.len() * ys.len() > MAX_TILES {
                    return;
                }
                let markup = ve_image::svg_at_size(svg, tile.0, tile.1);
                let node = self.layout.get(id).node;
                self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect, radii }), ..LayerParams::default() }));
                for &y in &ys {
                    for &x in &xs {
                        self.items.push(DisplayItem::Svg { node, rect: Rect { x, y, w: tile.0, h: tile.1 }, markup: markup.clone() });
                    }
                }
                self.items.push(DisplayItem::PopLayer);
            }
        }
    }

    /// The picture of an `<img>`: sized by `object-fit`, placed by `object-position`, clipped to the content box.
    fn paint_img(&mut self, id: BoxId, s: &ComputedStyle, rect: Rect, radii: CornerRadii) {
        let b = self.layout.get(id);
        let (e, p) = (b.border, b.padding);
        let content = Rect { x: rect.x + e.left + p.left, y: rect.y + e.top + p.top, w: (rect.w - e.left - e.right - p.left - p.right).max(0.0), h: (rect.h - e.top - e.bottom - p.top - p.bottom).max(0.0) };
        let Some(img) = self.doc.and_then(|d| d.get_attribute(b.node, "src")).and_then(|src| self.files.load(src)) else { return };
        let (iw, ih) = img.size();
        if content.w <= 0.0 || content.h <= 0.0 || iw <= 0.0 || ih <= 0.0 {
            return;
        }
        let cx = self.cx(id, content.w);
        let pos = text_of(s, Property::ObjectPosition).map_or(Position::CENTER, |t| geo::parse_position(&t, &cx, Position::CENTER));
        let dest = geo::object_rect(geo::parse_fit(s.keyword(Property::ObjectFit)), content, (iw, ih), pos);
        let inset = |r: f32, a: f32, b: f32| (r - a.max(b)).max(0.0);
        let clip_radii = CornerRadii {
            top_left: inset(radii.top_left, e.top + p.top, e.left + p.left),
            top_right: inset(radii.top_right, e.top + p.top, e.right + p.right),
            bottom_right: inset(radii.bottom_right, e.bottom + p.bottom, e.right + p.right),
            bottom_left: inset(radii.bottom_left, e.bottom + p.bottom, e.left + p.left),
        };
        match &img {
            Image::Raster(r) => {
                let image = self.files.fit(r, (dest.w * 1.5).ceil() as u32, (dest.h * 1.5).ceil() as u32);
                self.items.push(DisplayItem::Picture { clip: content, radii: clip_radii, image, dest, repeat_x: false, repeat_y: false });
            }
            Image::Svg(svg) => {
                let markup = ve_image::svg_at_size(svg, dest.w, dest.h);
                self.items.push(DisplayItem::PushLayer(LayerParams { clip: Some(Clip::Rect { rect: content, radii: clip_radii }), ..LayerParams::default() }));
                self.items.push(DisplayItem::Svg { node: b.node, rect: dest, markup });
                self.items.push(DisplayItem::PopLayer);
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

    fn border_side(&self, id: BoxId, s: &ComputedStyle, side: [Property; 3]) -> Option<(f32, Rgba)> {
        let [w, st, c] = side;
        if s.keyword(st).is_none_or(|k| matches!(k, "none" | "hidden")) {
            return None;
        }
        let width = text_of(s, w).and_then(|t| css::parse_len(&t, &self.cx(id, 0.0)))?;
        let color = self.color_prop(id, s, c).unwrap_or_else(|| self.text_color(id));
        (width > 0.0 && color.a > 0).then_some((width, color))
    }

    fn push_border(&mut self, id: BoxId, s: &ComputedStyle, rect: Rect, radii: CornerRadii) {
        use Property as P;
        let sides = [
            self.border_side(id, s, [P::BorderTopWidth, P::BorderTopStyle, P::BorderTopColor]),
            self.border_side(id, s, [P::BorderRightWidth, P::BorderRightStyle, P::BorderRightColor]),
            self.border_side(id, s, [P::BorderBottomWidth, P::BorderBottomStyle, P::BorderBottomColor]),
            self.border_side(id, s, [P::BorderLeftWidth, P::BorderLeftStyle, P::BorderLeftColor]),
        ];
        if sides.iter().all(Option::is_none) {
            return;
        }
        if let [Some(a), Some(b), Some(c), Some(d)] = sides
            && a == b
            && b == c
            && c == d
        {
            self.items.push(DisplayItem::StrokeRect { rect, radii, width: a.0, brush: Brush::Solid(a.1) });
            return;
        }
        let w = |i: usize| sides[i].map_or(0.0, |x| x.0);
        let (t, r, b, l) = (w(0), w(1), w(2), w(3));
        let quads = [
            (0, Rect { x: rect.x, y: rect.y, w: rect.w, h: t }),
            (2, Rect { x: rect.x, y: rect.y + rect.h - b, w: rect.w, h: b }),
            (3, Rect { x: rect.x, y: rect.y + t, w: l, h: rect.h - t - b }),
            (1, Rect { x: rect.x + rect.w - r, y: rect.y + t, w: r, h: rect.h - t - b }),
        ];
        for (i, q) in quads {
            if let Some((_, color)) = sides[i]
                && q.w > 0.0
                && q.h > 0.0
            {
                self.items.push(DisplayItem::FillRect { rect: q, radii: CornerRadii::default(), brush: Brush::Solid(color) });
            }
        }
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

const MAX_TILES: usize = 2048;

fn round_tile(tile: (f32, f32), area: &Rect, repeat: geo::Repeat) -> (f32, f32) {
    let fit = |t: f32, a: f32, on: bool| if on && t > 0.0 { a / (a / t).round().max(1.0) } else { t };
    (fit(tile.0, area.w, repeat.x), fit(tile.1, area.h, repeat.y))
}

/// The path or data URL inside a `url(...)` layer.
fn url_of(layer: &str) -> Option<String> {
    let start = layer.to_ascii_lowercase().find("url(")?;
    let rest = &layer[start + 4..];
    let rest = rest.trim_start();
    let (quote, body) = match rest.chars().next() {
        Some(q @ ('"' | '\'')) => (Some(q), &rest[1..]),
        _ => (None, rest),
    };
    let end = match quote {
        Some(q) => body.find(q)?,
        None => body.rfind(')')?,
    };
    Some(body[..end].trim().to_string())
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
    fn overflow_clip_spares_an_absolute_child_whose_containing_block_is_outside() {
        let (doc, mut styles) = doc_and_styles("<html><body><div id=w><div id=a></div></div></body></html>");
        let w = doc.get_element_by_id("w").unwrap();
        let a = doc.get_element_by_id("a").unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, doc.document_element().unwrap(), Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 }, None);
        let wb = add(&mut tree, w, Rect { x: 0.0, y: 0.0, w: 100.0, h: 0.0 }, Some(r));
        add(&mut tree, a, Rect { x: 10.0, y: 10.0, w: 20.0, h: 20.0 }, Some(wb));
        styles.get_mut(w).unwrap().set(Property::OverflowX, ve_style::Value::Keyword("hidden".into()));
        styles.get_mut(w).unwrap().set(Property::OverflowY, ve_style::Value::Keyword("hidden".into()));
        set(&mut styles, a, Property::Position, "absolute");
        set(&mut styles, a, Property::BackgroundColor, "#ff0000");
        let list = build_display_list(&tree, &styles, 100, 100);
        let fill = list.items.iter().position(|i| matches!(i, DisplayItem::FillRect { rect, .. } if rect.x == 10.0)).unwrap();
        let pop = list.items.iter().position(|i| matches!(i, DisplayItem::PopLayer)).unwrap();
        assert!(fill > pop, "the absolute child is painted outside the clip layer");
    }

    #[test]
    fn root_overflow_hidden_clips_nothing() {
        let (doc, mut styles) = doc_and_styles("<html><body><div id=a></div></body></html>");
        let a = doc.get_element_by_id("a").unwrap();
        let root = doc.document_element().unwrap();
        let mut tree = LayoutTree::default();
        let r = add(&mut tree, root, Rect { x: 0.0, y: 0.0, w: 100.0, h: 0.0 }, None);
        add(&mut tree, a, Rect { x: 10.0, y: 10.0, w: 20.0, h: 20.0 }, Some(r));
        styles.get_mut(root).unwrap().set(Property::OverflowX, ve_style::Value::Keyword("hidden".into()));
        set(&mut styles, a, Property::BackgroundColor, "#ff0000");
        let list = build_display_list(&tree, &styles, 100, 100);
        assert!(!list.items.iter().any(|i| matches!(i, DisplayItem::PushLayer(_))));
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

/// Chrome draws a replaced element's pixels on whole device pixels. The CPU compositor also gives different bytes for the same
/// scaled picture at a fractional offset depending on what it drew before, so a pixel grid keeps frames deterministic.
fn snap(r: Rect) -> Rect {
    let (x0, y0, x1, y1) = (r.x.round(), r.y.round(), (r.x + r.w).round(), (r.y + r.h).round());
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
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
