//! The Taffy and Parley layout engine, and the walk that turns its result into a `LayoutTree`.

use std::collections::HashMap;
use std::sync::Arc;

use parley::{PositionedLayoutItem, VerticalAlign};
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::types::F2Dot14;
use taffy::TaffyTree;
use ve_dom::{Document, NodeId, NodeKind};
use ve_style::FontUnits;
use ve_style::typed::{ComputedStyle, StyleMap};

use crate::build::{Built, Builder, Ctx, Env, Ifc, Item, TextStyle, ensure_layout};
use crate::{BoxId, BoxKind, Edges, FontRef, FontRegistry, GlyphRun, LayoutBox, LayoutEngine, LayoutError, LayoutTree, PositionedGlyph, Rect, SvgText, TextFragment, TextLayout, Viewport};

/// Block, flex, grid and absolute layout through Taffy, text through Parley. Keep one per worker: it holds the font database.
pub struct TaffyLayout {
    env: Env,
    kept: Option<Kept>,
}

/// The tree of the last layout. The next layout of the same document restyles the boxes whose style changed in place,
/// and Taffy lays out again only those boxes and the boxes above them.
struct Kept {
    key: KeptKey,
    taffy: TaffyTree<Ctx>,
    built: Vec<Built>,
    top: usize,
    boxes: HashMap<NodeId, usize>,
    /// The properties whose value differs from the computed style of the document, by node.
    changed: Vec<(NodeId, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct KeptKey {
    doc: u64,
    fonts: usize,
    viewport: [u32; 3],
}

/// Properties that change the size of a box or the spacing of its text, never which boxes exist.
fn restyles_in_place(property: &str) -> bool {
    matches!(
        property,
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height"
            | "margin" | "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
            | "padding" | "padding-top" | "padding-right" | "padding-bottom" | "padding-left"
            | "inset" | "top" | "right" | "bottom" | "left"
            | "gap" | "row-gap" | "column-gap" | "flex-basis" | "flex-grow" | "flex-shrink"
            | "letter-spacing" | "word-spacing" | "contain"
    )
}

impl Default for TaffyLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl TaffyLayout {
    pub fn new() -> Self {
        TaffyLayout { env: Env::new(), kept: None }
    }

    /// `ch`, `ex` and `cap` of the font that `style` draws text in, for the cascade to resolve those units.
    pub fn font_units(&mut self, fonts: &FontRegistry, style: &ComputedStyle) -> FontUnits {
        self.env.sync_fonts(fonts);
        font_units(&mut self.env, style)
    }

    /// Where `<img src>` files load from and what is already decoded. Without it every image is 0 by 0.
    pub fn set_images(&mut self, images: Arc<ve_image::ImageCache>) {
        self.env.images = Some(images);
    }

    /// The lowercase `@font-face` families text must fall back past, as Chrome does while their files load.
    pub fn hold_families(&mut self, held: std::collections::HashSet<String>) -> bool {
        let changed = self.env.hold(held);
        if changed {
            self.kept = None;
        }
        changed
    }

    /// Lays out `doc` with `styles`, the computed styles of the document with the values in `changed` laid over them.
    pub fn layout_changed(&mut self, doc: &Document, styles: &StyleMap, fonts: &FontRegistry, viewport: Viewport, changed: &[(NodeId, String)]) -> Result<LayoutTree, LayoutError> {
        self.env.sync_fonts(fonts);
        let key = KeptKey { doc: doc.version(), fonts: fonts.faces().len(), viewport: [viewport.width.to_bits(), viewport.height.to_bits(), viewport.scale.to_bits()] };
        let mut tree = LayoutTree::default();
        let Some(root) = doc.document_element() else { return Ok(tree) };
        let kept = self.kept.take().filter(|k| k.key == key && k.changed.iter().chain(changed).all(|(_, p)| restyles_in_place(p)));
        let mut b = Builder { doc, styles, taffy: TaffyTree::new(), built: Vec::new(), env: &mut self.env, errors: Vec::new(), atomic_depth: 0 };
        let mut reused = None;
        if let Some(k) = kept {
            let nodes = k.changed.iter().chain(changed).map(|(n, _)| *n).collect();
            (b.taffy, b.built) = (k.taffy, k.built);
            if b.restyle(&k.boxes, &nodes) && b.errors.is_empty() {
                reused = Some((k.top, k.boxes));
            } else {
                (b.taffy, b.built, b.errors) = (TaffyTree::new(), Vec::new(), Vec::new());
            }
        }
        let (top, boxes, keepable) = match reused {
            Some((top, boxes)) => {
                let t = b.built[top].t;
                b.compute_root(t, viewport.width, viewport.height);
                (top, boxes, true)
            }
            None => {
                b.taffy.disable_rounding();
                let top = b.build_root(root, viewport.width, viewport.height);
                if !b.errors.is_empty() {
                    return Err(LayoutError::Failed(b.errors.join("; ")));
                }
                let Some(top) = top else { return Ok(tree) };
                let t = b.built[top].t;
                b.compute_root(t, viewport.width, viewport.height);
                let keepable = !b.resolve_percentages(top, viewport.width, viewport.height);
                let boxes = b.built.iter().enumerate().filter_map(|(i, x)| x.dom.map(|n| (n, i))).collect();
                (top, boxes, keepable)
            }
        };
        if !b.errors.is_empty() {
            return Err(LayoutError::Failed(b.errors.join("; ")));
        }
        let device_scale = if viewport.scale > 0.0 { viewport.scale } else { 1.0 };
        let containing_block = b.built.iter().flat_map(|x| b.taffy.hoisted_children(x.t).unwrap_or(&[]).iter().map(move |&h| (h, x.t))).collect();
        let mut walk = Walk { b: &mut b, tree: &mut tree, device_scale, containing_block, corners: HashMap::new() };
        walk.built(top, (0.0, 0.0), None, false);
        if !b.errors.is_empty() {
            return Err(LayoutError::Failed(b.errors.join("; ")));
        }
        for (id, bytes) in &b.env.font_bytes {
            if tree.font_data.is_empty() || !tree.font_data.contains_key(id) {
                tree.font_data.insert(*id, bytes.clone());
            }
        }
        if keepable {
            self.kept = Some(Kept { key, taffy: b.taffy, built: b.built, top, boxes, changed: changed.to_vec() });
        }
        Ok(tree)
    }
}

impl LayoutEngine for TaffyLayout {
    fn layout(&mut self, doc: &Document, styles: &StyleMap, fonts: &FontRegistry, viewport: Viewport) -> Result<LayoutTree, LayoutError> {
        self.kept = None;
        let tree = self.layout_changed(doc, styles, fonts, viewport, &[]);
        self.kept = None;
        tree
    }
}

struct Walk<'w, 'a> {
    b: &'w mut Builder<'a>,
    tree: &'w mut LayoutTree,
    /// Device pixels per layout pixel.
    device_scale: f32,
    /// Taffy gives an absolutely positioned box its location from its containing block, not from its parent.
    containing_block: HashMap<taffy::NodeId, taffy::NodeId>,
    corners: HashMap<taffy::NodeId, (f32, f32)>,
}

struct IfcOut {
    text: HashMap<usize, TextLayout>,
    atomics: HashMap<usize, (f32, f32)>,
    /// The U+2026 of every cut line.
    ellipsis: Option<TextLayout>,
}

fn union(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.min(b.x);
    let y0 = a.y.min(b.y);
    let x1 = (a.x + a.w).max(b.x + b.w);
    let y1 = (a.y + a.h).max(b.y + b.h);
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

fn edges(r: taffy::Rect<f32>) -> Edges {
    Edges { top: r.top, right: r.right, bottom: r.bottom, left: r.left }
}

impl Walk<'_, '_> {
    /// `abs`: `origin` is already the border-box corner (an atomic inline placed by the text layout).
    fn built(&mut self, bi: usize, origin: (f32, f32), parent: Option<BoxId>, abs: bool) -> Option<BoxId> {
        let (t, dom, kind, is_ifc) = {
            let bt = &self.b.built[bi];
            (bt.t, bt.dom, bt.kind, bt.ifc)
        };
        let lay = *crate::build::keep(&mut self.b.errors, self.b.taffy.layout(t), "box layout")?;
        let base = self.containing_block.get(&t).and_then(|cb| self.corners.get(cb)).copied().unwrap_or(origin);
        let (x, y) = if abs { origin } else { (base.0 + lay.location.x, base.1 + lay.location.y) };
        self.corners.insert(t, (x, y));
        if is_ifc {
            self.ifc(bi, (x, y), lay.size.width, parent);
            return None;
        }
        let id = match dom {
            Some(node) => Some(self.tree.push(LayoutBox {
                node,
                kind,
                rect: Rect { x, y, w: lay.size.width, h: lay.size.height },
                parent,
                children: vec![],
                text: None,
                border: edges(lay.border),
                padding: edges(lay.padding),
            })),
            None => None,
        };
        if kind == BoxKind::Svg {
            self.svg_text(dom);
        }
        let children = self.b.built[bi].children.clone();
        for c in children {
            self.built(c, (x, y), id.or(parent), false);
        }
        id
    }

    fn svg_text(&mut self, svg: Option<NodeId>) {
        let doc = self.b.doc;
        for node in svg.map_or_else(Vec::new, |n| doc.descendants(n)) {
            if !matches!(doc.tag(node), Some("text" | "tspan" | "textPath" | "a")) {
                continue;
            }
            let own: String = doc.children(node).iter().filter_map(|&c| if let NodeKind::Text(t) = &doc.node(c).kind { Some(t.as_str()) } else { None }).collect();
            let Some(cs) = self.b.styles.get(node).filter(|_| !own.trim().is_empty()) else { continue };
            let style = TextStyle::of(cs);
            let variations = format!("\"wght\" {}, \"wdth\" {}, {}", style.weight, style.font_stretch, style.variations);
            let ifc = one_line(self.b.env, node, own.trim(), style);
            let mut line = TextLayout::default();
            for item in ifc.layout.iter().flat_map(|l| l.lines()).flat_map(|l| l.items().collect::<Vec<_>>()) {
                if let PositionedLayoutItem::GlyphRun(run) = item {
                    push_run(&mut self.b.env.font_bytes, &mut line, &run, (0.0, 0.0), self.device_scale, |_, _| true);
                }
            }
            let mut fonts: Vec<FontRef> = Vec::new();
            line.runs.iter().for_each(|r| if !fonts.contains(&r.font) { fonts.push(r.font) });
            let synthetic = line.runs.iter().any(|r| r.skew != 0.0 || r.embolden != 0.0);
            self.tree.svg_text.insert(node, SvgText { fonts, variations, synthetic });
        }
    }

    fn ifc(&mut self, bi: usize, origin: (f32, f32), width: f32, parent: Option<BoxId>) {
        let t = self.b.built[bi].t;
        let Some(out) = self.shape(t, origin, width) else { return };
        let mut owner_boxes: HashMap<NodeId, BoxId> = HashMap::new();
        let mut contributions: Vec<(Vec<NodeId>, Rect)> = Vec::new();
        let items: Vec<(usize, ItemInfo)> = match self.b.taffy.get_node_context(t) {
            Some(Ctx::Ifc(ifc)) => ifc.items.iter().enumerate().map(|(i, it)| (i, ItemInfo::of(it))).collect(),
            None => return,
        };
        for (idx, info) in items {
            let owners = info.owners().to_vec();
            let mut parent_box = parent;
            for o in &owners {
                let id = *owner_boxes.entry(*o).or_insert_with(|| {
                    self.tree.push(LayoutBox { node: *o, kind: BoxKind::Inline, rect: Rect::default(), parent: parent_box, children: vec![], text: None, border: Edges::default(), padding: Edges::default() })
                });
                parent_box = Some(id);
            }
            match info {
                ItemInfo::Text { node, is_br, .. } => {
                    if is_br {
                        continue;
                    }
                    let Some(tl) = out.text.get(&idx) else { continue };
                    let rect = tl.line_rects.iter().copied().reduce(union).unwrap_or(Rect::ZERO);
                    contributions.push((owners, rect));
                    self.tree.push(LayoutBox { node, kind: BoxKind::Text, rect, parent: parent_box, children: vec![], text: Some(tl.clone()), border: Edges::default(), padding: Edges::default() });
                }
                ItemInfo::Edge { margin, size, start, ascent, descent, .. } => {
                    let Some(&(ax, ay)) = out.atomics.get(&idx) else { continue };
                    let rect = Rect { x: origin.0 + ax + if start { margin } else { 0.0 }, y: origin.1 + ay - ascent, w: size, h: ascent + descent };
                    contributions.push((owners, rect));
                }
                ItemInfo::Atomic { built, margin_left, margin_top, .. } => {
                    let Some(&(ax, ay)) = out.atomics.get(&idx) else { continue };
                    let id = self.built(built, (origin.0 + ax + margin_left, origin.1 + ay + margin_top), parent_box, true);
                    if let Some(id) = id {
                        contributions.push((owners, self.tree.get(id).rect));
                    }
                }
            }
        }
        if let Some(tl) = out.ellipsis
            && let Some(Ctx::Ifc(ifc)) = self.b.taffy.get_node_context(t)
        {
            let rect = tl.line_rects.iter().copied().reduce(union).unwrap_or(Rect::ZERO);
            self.tree.push(LayoutBox { node: ifc.owner, kind: BoxKind::Text, rect, parent, children: vec![], text: Some(tl), border: Edges::default(), padding: Edges::default() });
        }
        for (owners, rect) in contributions {
            for o in owners {
                if let Some(&id) = owner_boxes.get(&o) {
                    let b = &mut self.tree.boxes[id.0 as usize];
                    b.rect = if b.rect.w == 0.0 && b.rect.h == 0.0 && b.rect.x == 0.0 && b.rect.y == 0.0 { rect } else { union(b.rect, rect) };
                }
            }
        }
        // Vertical border and padding paint outside the content area and move no line.
        for (node, id) in owner_boxes {
            let Some(cs) = self.b.styles.get(node) else { continue };
            let b = &mut self.tree.boxes[id.0 as usize];
            if b.rect.h == 0.0 {
                continue;
            }
            let top = cs.border_top_width() + cs.padding_top().px;
            let bottom = cs.border_bottom_width() + cs.padding_bottom().px;
            b.rect.y -= top;
            b.rect.h += top + bottom;
        }
    }

    /// Breaks the lines at the final width and reads glyph runs and atomic positions out of parley.
    fn shape(&mut self, t: taffy::NodeId, origin: (f32, f32), width: f32) -> Option<IfcOut> {
        let env = &mut *self.b.env;
        let scale = self.device_scale;
        let Some(Ctx::Ifc(ifc)) = self.b.taffy.get_node_context_mut(t) else { return None };
        ensure_layout(env, ifc);
        ifc.layout.as_mut()?.set_alignment(ifc.align, parley::AlignmentOptions::default());
        let free = width - crate::build::break_lines(ifc, Some(width))?;
        // The lines are aligned in the width they were broken at.
        let shift = match ifc.align {
            parley::Alignment::Center => free / 2.0,
            parley::Alignment::Right | parley::Alignment::End => free,
            parley::Alignment::Justify if free > 0.0 => {
                ve_dom::diag::unsupported("text-wrap", "balance", "balanced lines are not justified");
                0.0
            }
            _ => 0.0,
        };
        let origin = (origin.0 + shift, origin.1);
        let layout = ifc.layout.as_ref()?;
        let mut out = IfcOut { text: HashMap::new(), atomics: HashMap::new(), ellipsis: None };
        let mut ellipsis = ifc.ellipsis.then(|| ellipsis_layout(env, ifc.owner, ifc.block.clone()));
        let dots = ellipsis.as_mut().and_then(|e| e.layout.as_mut());
        for line in layout.lines() {
            let m = line.metrics();
            let overflows = dots.is_some() && m.advance - m.hanging_advance > width + 0.01;
            let limit = overflows.then(|| width - dots.as_ref().map_or(0.0, |d| d.full_width()));
            let mut end = m.offset;
            let edge = |item: &PositionedLayoutItem<'_, u32>| match item {
                PositionedLayoutItem::InlineBox(ib) => match ifc.items.get(ib.id as usize) {
                    Some(Item::Edge { start, .. }) => Some(*start),
                    _ => None,
                },
                PositionedLayoutItem::GlyphRun(_) => None,
            };
            let split = line.items().next().as_ref().and_then(edge) == Some(false) || line.items().last().as_ref().and_then(edge) == Some(true);
            if split {
                ve_dom::diag::unsupported("padding", "inline", "a line breaks between an inline box's edge and its text");
            }
            for item in line.items() {
                match item {
                    PositionedLayoutItem::GlyphRun(gr) => {
                        let tl = out.text.entry(gr.style().brush as usize).or_default();
                        // The first character of a line stays even when it does not fit.
                        let keep = |x: f32, advance: f32| limit.is_none_or(|l| x + advance <= l + 0.01 || x <= m.offset + 0.01);
                        if let Some(right) = push_run(&mut env.font_bytes, tl, &gr, origin, scale, keep) {
                            end = end.max(right);
                        }
                    }
                    PositionedLayoutItem::InlineBox(ib) => {
                        if edge(&PositionedLayoutItem::InlineBox(ib.clone())).is_none() && limit.is_some_and(|l| ib.x + ib.width > l + 0.01) {
                            ve_dom::diag::unsupported("text-overflow", "ellipsis", "an inline block, image or canvas cannot be cut by an ellipsis");
                        }
                        out.atomics.insert(ib.id as usize, (ib.x + shift, ib.y));
                    }
                }
            }
            if overflows && let Some(dots) = &dots {
                for dot_line in dots.lines() {
                    let at = (origin.0 + end, origin.1 + m.baseline - dot_line.metrics().baseline);
                    for item in dot_line.items() {
                        if let PositionedLayoutItem::GlyphRun(gr) = item {
                            push_run(&mut env.font_bytes, out.ellipsis.get_or_insert_default(), &gr, at, scale, |_, _| true);
                        }
                    }
                }
            }
        }
        Some(out)
    }
}

/// U+2026 shaped alone in the block's own style, which is what draws it.
fn ellipsis_layout(env: &mut Env, owner: NodeId, block: TextStyle) -> Ifc {
    one_line(env, owner, "\u{2026}", block)
}

/// `ch`, `ex` and `cap` of the font `cs` draws text in.
fn font_units(env: &mut Env, cs: &ComputedStyle) -> FontUnits {
    let style = TextStyle::of(cs);
    let size = style.size;
    let (bold, italic) = (style.weight >= 600.0, style.italic);
    let key = format!("{}|{size}|{}|{}|{}|{}", style.family, style.weight, style.italic, style.font_stretch, style.variations);
    if let Some(units) = env.units.get(&key) {
        return *units;
    }
    let mut units = FontUnits::fallback(size);
    // Most elements hold no text in their own font, so measuring one is not a use of its family.
    env.measuring = true;
    let ifc = one_line(env, NodeId(0), "0", style);
    env.measuring = false;
    if let Some(PositionedLayoutItem::GlyphRun(gr)) = ifc.layout.as_ref().and_then(|l| l.lines().next()).and_then(|l| l.items().next()) {
        units.ch = gr.advance();
        let font = gr.run().font();
        let coords: Vec<F2Dot14> = gr.run().normalized_coords().iter().map(|c| F2Dot14::from_bits(c.to_bits())).collect();
        if let Ok(face) = skrifa::FontRef::from_index(font.data.as_ref(), font.index) {
            let metrics = skrifa::MetadataProvider::metrics(&face, Size::new(size), LocationRef::new(&coords));
            // An old `OS/2` table has neither height: Chrome then takes the top of the glyph.
            let top = |c: char| {
                let glyph = skrifa::MetadataProvider::charmap(&face).map(c)?;
                Some(skrifa::MetadataProvider::glyph_metrics(&face, Size::new(size), LocationRef::new(&coords)).bounds(glyph)?.y_max)
            };
            units.ex = metrics.x_height.or_else(|| top('x')).unwrap_or(units.ex);
            units.cap = metrics.cap_height.or_else(|| top('H')).unwrap_or(units.cap);
            // Chrome on macOS reads these from Helvetica and Times, which the pinned stand-ins do not share.
            let family = skrifa::MetadataProvider::localized_strings(&face, skrifa::string::StringId::FAMILY_NAME).english_or_first().map(|n| n.to_string());
            // Read from Chrome's boxes; the bold italic faces take the bold numbers.
            let real = match (family.as_deref(), bold, italic) {
                (Some("Helvetica"), false, _) => Some((1071.0, 1469.0)),
                (Some("Helvetica"), true, _) => Some((1088.0, 1474.0)),
                (Some("Times"), false, false) => Some((916.0, 1356.0)),
                (Some("Times"), false, true) => Some((910.0, 1336.0)),
                (Some("Times"), true, _) => Some((943.0, 1384.0)),
                _ => None,
            };
            if let Some((ex, cap)) = real {
                (units.ex, units.cap) = (size * ex / 2048.0, size * cap / 2048.0);
            }
        }
    }
    env.units.insert(key, units);
    units
}

/// The ascent and descent of the font's content area in `style`, each rounded as Blink's inline box is.
pub(crate) fn content_area(env: &mut Env, owner: NodeId, style: TextStyle) -> (f32, f32) {
    let ifc = one_line(env, owner, "x", style);
    let run = ifc.layout.as_ref().and_then(|l| l.lines().next()).and_then(|line| line.items().find_map(|i| if let PositionedLayoutItem::GlyphRun(g) = i { Some((g.span_metrics().ascent.round(), g.span_metrics().descent.round())) } else { None }));
    run.unwrap_or_default()
}

fn one_line(env: &mut Env, owner: NodeId, raw: &str, block: TextStyle) -> Ifc {
    let text = Item::Text { node: owner, owners: vec![], raw: raw.into(), style: block.clone(), collapse: false, range: 0..0, align: VerticalAlign::BASELINE };
    let mut ifc = Ifc { owner, items: vec![text], text: String::new(), block, nowrap: true, wrap: Default::default(), ellipsis: false, align: parley::Alignment::Left, layout: None };
    ensure_layout(env, &mut ifc);
    if let Some(l) = &mut ifc.layout {
        l.break_all_lines(None);
    }
    ifc
}

/// Adds the glyphs of one run that `keep(x, advance)` accepts, at `origin`. Returns their right edge within the line.
fn push_run(font_bytes: &mut HashMap<u64, Arc<Vec<u8>>>, tl: &mut TextLayout, gr: &parley::layout::GlyphRun<'_, u32>, origin: (f32, f32), scale: f32, keep: impl Fn(f32, f32) -> bool) -> Option<f32> {
    let run = gr.run();
    let font = run.font();
    let blob_id = font.data.id();
    font_bytes.entry(blob_id).or_insert_with(|| Arc::new(font.data.as_ref().to_vec()));
    let mut right = None;
    let mut cut = false;
    let glyphs: Vec<PositionedGlyph> = gr
        .positioned_glyphs()
        .filter(|g| {
            let kept = keep(g.x, g.advance);
            cut |= !kept;
            if kept {
                right = Some(g.x + g.advance);
            }
            kept
        })
        .map(|g| PositionedGlyph { id: g.id, x: snap(origin.0 + g.x, scale * 4.0), y: snap(origin.1 + g.y, scale) })
        .collect();
    let width = if cut { right? - gr.offset() } else { gr.advance() };
    let mut r = GlyphRun::new(FontRef { blob_id, index: font.index }, run.font_size(), glyphs);
    r.normalized_coords = run.normalized_coords().iter().map(|c| c.to_bits()).collect();
    let synth = run.synthesis();
    (r.skew, r.embolden) = crate::outline::synthesis(synth.skew(), synth.embolden(), run.font_size());
    tl.runs.push(r);
    let (fm, sm) = (run.font_metrics(), gr.span_metrics());
    let piece = TextFragment {
        x: origin.0 + gr.offset(),
        w: width,
        baseline: snap(origin.1 + gr.baseline(), scale),
        ascent: sm.ascent,
        descent: sm.descent,
        underline_offset: fm.underline_offset,
        underline_size: fm.underline_size,
        strikethrough_offset: fm.strikethrough_offset,
        strikethrough_size: fm.strikethrough_size,
    };
    match tl.fragments.last_mut() {
        Some(last) if (last.baseline - piece.baseline).abs() < 0.01 => last.w = piece.x + piece.w - last.x,
        _ => tl.fragments.push(piece),
    }
    // Blink's inline box is the font's content area, its ascent and descent each rounded, not the line box.
    let (ascent, descent) = (sm.ascent.round(), sm.descent.round());
    let frag = Rect { x: origin.0 + gr.offset(), y: origin.1 + gr.baseline() - ascent, w: width, h: ascent + descent };
    match tl.line_rects.last_mut() {
        Some(last) if (last.y - frag.y).abs() < 0.01 => *last = union(*last, frag),
        _ => tl.line_rects.push(frag),
    }
    right
}

/// `v` on a grid of `per_px` steps per layout pixel. Skia places an unrotated glyph on a whole device pixel vertically
/// and on a quarter device pixel horizontally (its subpixel glyph variants).
fn snap(v: f32, per_px: f32) -> f32 {
    (v * per_px).round() / per_px
}

enum ItemInfo {
    Text { node: NodeId, owners: Vec<NodeId>, is_br: bool },
    Atomic { built: usize, owners: Vec<NodeId>, margin_left: f32, margin_top: f32 },
    Edge { owners: Vec<NodeId>, margin: f32, size: f32, start: bool, ascent: f32, descent: f32 },
}

impl ItemInfo {
    fn of(it: &Item) -> ItemInfo {
        match it {
            Item::Text { node, owners, raw, collapse, .. } => ItemInfo::Text { node: *node, owners: owners.clone(), is_br: raw == "\n" && !*collapse },
            Item::Atomic { built, owners, margin_left, margin_top, .. } => ItemInfo::Atomic { built: *built, owners: owners.clone(), margin_left: *margin_left, margin_top: *margin_top },
            Item::Edge { owners, margin, size, start, ascent, descent, .. } => ItemInfo::Edge { owners: owners.clone(), margin: *margin, size: *size, start: *start, ascent: *ascent, descent: *descent },
        }
    }

    fn owners(&self) -> &[NodeId] {
        match self {
            ItemInfo::Text { owners, .. } | ItemInfo::Atomic { owners, .. } | ItemInfo::Edge { owners, .. } => owners,
        }
    }
}
