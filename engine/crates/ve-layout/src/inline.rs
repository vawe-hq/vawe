//! Inline formatting: where the text layout puts glyphs, atomic inlines and the boxes of plain inline elements, line by line.

use std::collections::HashMap;

use parley::{PositionedLayoutItem, VerticalAlign};
use taffy::style_helpers::length;
use ve_dom::NodeId;
use ve_style::typed::{self as css, ComputedStyle, Display, Position, TextAlign};

use crate::build::{Anchor, Ctx, Holder, Item, break_lines, ensure_layout, keep};
use crate::engine::{Walk, content_area, ellipsis_layout, push_run, snap, union};
use crate::text_style::{TextStyle, parley_vertical_align};
use crate::{BoxId, BoxKind, Edges, LayoutBox, Rect, Symbol, SymbolShape, TextCluster, TextLayout, list};

/// The place of one text box, in page pixels.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    /// The corner of the block container that holds the text.
    pub block: (f32, f32),
    pub corner: (f32, f32),
    pub width: f32,
}

struct Line {
    top: f32,
    bottom: f32,
    baseline: f32,
}

/// What one item covers on one line, before any `position: relative` offset.
struct Piece {
    item: usize,
    line: usize,
    left: f32,
    right: f32,
    /// Baseline, ascent and descent of the text; an atomic inline has none.
    font: Option<(f32, f32, f32)>,
}

struct Lines {
    text: HashMap<usize, TextLayout>,
    atomics: HashMap<usize, (f32, f32)>,
    /// The U+2026 of every cut line.
    ellipsis: Option<TextLayout>,
    lines: Vec<Line>,
    pieces: Vec<Piece>,
}

impl Lines {
    /// The line and the x that something of no width has just before `item`.
    fn at(&self, item: usize) -> Option<(usize, f32)> {
        let before = self.pieces.iter().rev().find(|p| p.item < item);
        let after = self.pieces.iter().find(|p| p.item >= item);
        match (before, after) {
            (Some(b), Some(a)) if a.line == b.line => Some((a.line, a.left)),
            (Some(b), _) => Some((b.line, b.right)),
            (None, a) => a.map(|a| (a.line, a.left)),
        }
    }
}

enum ItemInfo {
    Text { node: NodeId, owners: Vec<NodeId>, is_br: bool, collapse: bool },
    Atomic { built: usize, owners: Vec<NodeId>, margin_left: f32, margin_top: f32 },
    Edge { owners: Vec<NodeId>, margin: f32, start: bool, ascent: f32, descent: f32 },
    Symbol { node: NodeId, shape: SymbolShape, ascent: f32 },
}

impl ItemInfo {
    fn of(it: &Item) -> ItemInfo {
        match it {
            Item::Text { node, owners, raw, collapse, .. } => {
                ItemInfo::Text { node: *node, owners: owners.clone(), is_br: raw == "\n" && !*collapse, collapse: *collapse }
            }
            Item::Atomic { built, owners, margin_left, margin_top, .. } => {
                ItemInfo::Atomic { built: *built, owners: owners.clone(), margin_left: *margin_left, margin_top: *margin_top }
            }
            Item::Symbol { node, shape, ascent, .. } => ItemInfo::Symbol { node: *node, shape: *shape, ascent: *ascent },
            Item::Edge { owners, margin, start, ascent, descent, .. } => {
                ItemInfo::Edge { owners: owners.clone(), margin: *margin, start: *start, ascent: *ascent, descent: *descent }
            }
        }
    }

    fn owners(&self) -> &[NodeId] {
        match self {
            ItemInfo::Text { owners, .. } | ItemInfo::Atomic { owners, .. } | ItemInfo::Edge { owners, .. } => owners,
            ItemInfo::Symbol { .. } => &[],
        }
    }
}

/// The inline content of one text box while it is placed.
struct Content {
    items: Vec<ItemInfo>,
    anchors: Vec<Anchor>,
    lines: Lines,
    place: Place,
    /// The border box of every plain inline element on each of its lines.
    boxes: HashMap<NodeId, Vec<Rect>>,
}

fn is_auto(start: css::LengthPercentageAuto, end: css::LengthPercentageAuto) -> bool {
    start == css::LengthPercentageAuto::Auto && end == css::LengthPercentageAuto::Auto
}

/// How far `position: relative` moves a plain inline box.
fn relative_offset(cs: &ComputedStyle, width: f32) -> (f32, f32) {
    use css::LengthPercentageAuto::{Auto, Lp};
    if cs.position() != Position::Relative {
        return (0.0, 0.0);
    }
    let y = match (cs.top(), cs.bottom()) {
        (Lp(l), _) => (l, 1.0),
        (Auto, Lp(l)) => (l, -1.0),
        (Auto, Auto) => (css::LengthPercentage::ZERO, 1.0),
    };
    if y.0.percent != 0.0 {
        ve_dom::diag::unsupported("top", "%", "a percentage top or bottom on an inline box is not applied");
    }
    let x = match (cs.left(), cs.right()) {
        (Lp(l), _) => l.resolve(width),
        (Auto, Lp(l)) => -l.resolve(width),
        (Auto, Auto) => 0.0,
    };
    (x, y.0.px * y.1)
}

impl Walk<'_, '_> {
    /// Adds the boxes of one text box to the tree: text, atomic inlines, plain inline elements, and the out-of-flow boxes among them.
    pub fn ifc(&mut self, bi: usize, place: Place, parent: Option<BoxId>) {
        let t = self.b.built[bi].t;
        let (items, anchors, holders): (Vec<ItemInfo>, _, _) = match self.b.taffy.get_node_context(t) {
            Some(Ctx::Ifc(ifc)) => (ifc.items.iter().map(ItemInfo::of).collect(), ifc.anchors.clone(), ifc.holders.clone()),
            None => return,
        };
        let shifts: Vec<(f32, f32)> = items.iter().map(|it| self.shift(it.owners(), place.width)).collect();
        let Some(lines) = self.shape(t, place, &items, &shifts) else { return };
        let mut c = Content { items, anchors, lines, place, boxes: HashMap::new() };
        self.inline_boxes(&mut c);
        for h in &holders {
            self.lay_out_held(h, &c);
        }

        let mut opened: HashMap<NodeId, BoxId> = HashMap::new();
        for (idx, info) in c.items.iter().enumerate() {
            self.anchored(&c, idx, parent, &mut opened);
            let parent_box = self.open(info.owners(), parent, &c.boxes, &mut opened);
            match info {
                ItemInfo::Text { is_br: true, .. } | ItemInfo::Edge { .. } => {}
                ItemInfo::Text { node, .. } => {
                    if let Some(tl) = c.lines.text.remove(&idx) {
                        self.push_text(*node, parent_box, tl);
                    }
                }
                ItemInfo::Symbol { node, shape, ascent } => {
                    let Some(&(ax, ay)) = c.lines.atomics.get(&idx) else { continue };
                    let Some(id) = parent_box else { continue };
                    // The marker box starts 1px before the room taken for it.
                    let rect = list::symbol_rect(*ascent, ax - 1.0, snap(ay, self.device_scale));
                    self.push_marker(*node, id, TextLayout { symbol: Some(Symbol { shape: *shape, rect }), ..TextLayout::default() });
                }
                ItemInfo::Atomic { built, margin_left, margin_top, .. } => {
                    let Some(&(ax, ay)) = c.lines.atomics.get(&idx) else { continue };
                    self.built(*built, place.block, parent_box, (Some(ax + margin_left), Some(ay + margin_top)));
                }
            }
        }
        self.anchored(&c, c.items.len(), parent, &mut opened);
        if let Some(tl) = c.lines.ellipsis.take()
            && let Some(Ctx::Ifc(ifc)) = self.b.taffy.get_node_context(t)
        {
            let owner = ifc.owner;
            self.push_text(owner, parent, tl);
        }
    }

    fn push_text(&mut self, node: NodeId, parent: Option<BoxId>, text: TextLayout) {
        let rect = text.line_rects.iter().copied().reduce(union).unwrap_or(Rect::ZERO);
        self.tree.push(LayoutBox {
            node,
            kind: BoxKind::Text,
            rect,
            parent,
            children: vec![],
            text: Some(text),
            border: Edges::default(),
            padding: Edges::default(),
            lines: vec![],
        });
    }

    /// The box of the innermost of `owners`, made with those around it when it is not in the tree yet.
    fn open(&mut self, owners: &[NodeId], parent: Option<BoxId>, boxes: &HashMap<NodeId, Vec<Rect>>, opened: &mut HashMap<NodeId, BoxId>) -> Option<BoxId> {
        owners.iter().fold(parent, |parent, &node| {
            if let Some(&id) = opened.get(&node) {
                return Some(id);
            }
            let lines = boxes.get(&node).map_or_else(Vec::new, Vec::clone);
            let (border, padding) = self.b.styles.get(node).map_or_else(Default::default, inline_sides);
            let rect = lines.iter().copied().reduce(union).unwrap_or(Rect::ZERO);
            let id = self.tree.push(LayoutBox { node, kind: BoxKind::Inline, rect, parent, children: vec![], text: None, border, padding, lines });
            opened.insert(node, id);
            Some(id)
        })
    }

    /// Adds the out-of-flow boxes that stand just before `item`.
    fn anchored(&mut self, c: &Content, item: usize, parent: Option<BoxId>, opened: &mut HashMap<NodeId, BoxId>) {
        for a in c.anchors.iter().filter(|a| a.item == item) {
            let parent_box = self.open(&a.owners, parent, &c.boxes, opened);
            let at = self.static_corner(a, c);
            self.built(a.built, c.place.block, parent_box, at);
        }
    }

    /// Where an out-of-flow box starts on each axis that has no inset: on its line for an inline element, under what precedes it for
    /// a block.
    fn static_corner(&mut self, a: &Anchor, c: &Content) -> (Option<f32>, Option<f32>) {
        let t = self.b.built[a.built].t;
        let Some(cs) = self.b.built[a.built].dom.and_then(|n| self.b.styles.get(n)) else { return (None, None) };
        let (x_free, y_free) = (is_auto(cs.left(), cs.right()), is_auto(cs.top(), cs.bottom()));
        let Some((line, x)) = c.lines.at(a.item).filter(|_| x_free || y_free) else { return (None, None) };
        let Some(lay) = keep(&mut self.b.errors, self.b.taffy.layout(t), "static position").copied() else { return (None, None) };
        let (dx, dy) = self.shift(&a.owners, c.place.width);
        let follows = c.lines.pieces.iter().any(|p| p.line == line && p.item < a.item);
        let line = &c.lines.lines[line];
        let (x, y) = match (cs.specified_inline(), follows) {
            (true, _) => (x, line.top),
            (false, true) => (c.place.corner.0, line.bottom),
            (false, false) => (c.place.corner.0, line.top),
        };
        let x = x + dx + lay.margin.left;
        if x_free && let Some(&cb) = self.containing_block.get(&t) {
            let room = self.corners.get(&cb).zip(self.b.taffy.layout(cb).ok()).map(|(corner, l)| corner.0 + l.size.width - x);
            if !matches!(cs.width(), css::Size::Lp(_)) && cs.text_wrap_mode() != css::TextWrapMode::NoWrap && room.is_some_and(|r| lay.size.width > r + 0.5) {
                ve_dom::diag::unsupported("left", "auto", "text in an absolutely positioned box with no left or right that would wrap at the edge");
            }
        }
        (x_free.then_some(x), y_free.then_some(y + dy + lay.margin.top))
    }

    /// The page x of out-of-flow child `c` of block `parent` when `text-align` gives it: an inline element with no left or right in a
    /// block that holds no text beside it.
    pub fn aligned_start(&self, parent: usize, c: usize, parent_x: f32) -> Option<f32> {
        let style = |bi: usize| self.b.built[bi].dom.and_then(|n| self.b.styles.get(n));
        let (block, cs) = (style(parent)?, style(c)?);
        let part = match block.text_align() {
            TextAlign::Center => 0.5,
            TextAlign::Right | TextAlign::End => 1.0,
            TextAlign::Start | TextAlign::Left | TextAlign::Justify | TextAlign::MatchParent => return None,
        };
        let out_of_flow = matches!(cs.position(), Position::Absolute | Position::Fixed);
        if self.b.built[parent].kind != BoxKind::Block || !out_of_flow || !cs.specified_inline() || !is_auto(cs.left(), cs.right()) {
            return None;
        }
        let (outer, own) = (self.b.taffy.layout(self.b.built[parent].t).ok()?, self.b.taffy.layout(self.b.built[c].t).ok()?);
        let (start, end) = (outer.border.left + outer.padding.left, outer.border.right + outer.padding.right);
        Some(parent_x + start + (outer.size.width - start - end) * part + own.margin.left)
    }

    /// The sum of the relative offsets of `owners`.
    fn shift(&self, owners: &[NodeId], width: f32) -> (f32, f32) {
        owners.iter().filter_map(|o| self.b.styles.get(*o)).map(|cs| relative_offset(cs, width)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
    }

    /// Lays out the out-of-flow boxes that a plain inline box holds, in its padding box: from the start of its first line to the end of
    /// its last.
    fn lay_out_held(&mut self, h: &Holder, c: &Content) {
        let lines = c.boxes.get(&h.owner).map_or(&[][..], Vec::as_slice);
        let (Some(first), Some(last), Some(cs)) = (lines.first(), lines.last(), self.b.styles.get(h.owner)) else {
            return ve_dom::diag::unsupported("position", "absolute", "a box placed against an inline element that holds no text");
        };
        let (border, _) = inline_sides(cs);
        let corner = (first.x + border.left, first.y + border.top);
        let size = ((last.x + last.w - border.right - corner.0).max(0.0), (last.y + last.h - border.bottom - corner.1).max(0.0));
        let style = taffy::Style {
            display: taffy::Display::Block,
            position: taffy::Position::Relative,
            size: taffy::Size { width: length(size.0), height: length(size.1) },
            ..Default::default()
        };
        if self.b.taffy.style(h.t).is_ok_and(|old| *old != style) {
            let r = self.b.taffy.set_style(h.t, style);
            keep(&mut self.b.errors, r, "inline containing block");
        }
        self.b.compute_subtree(h.t);
        self.corners.insert(h.t, corner);
        let held = keep(&mut self.b.errors, self.b.taffy.children(h.t), "inline containing block");
        let hoisted = keep(&mut self.b.errors, self.b.taffy.hoisted_children(h.t).map(<[_]>::to_vec), "inline containing block");
        self.containing_block.extend(held.into_iter().chain(hoisted).flatten().map(|b| (b, h.t)));
    }

    fn inline_boxes(&mut self, c: &mut Content) {
        let chains: Vec<Vec<NodeId>> =
            c.items.iter().map(ItemInfo::owners).chain(c.anchors.iter().map(|a| &a.owners[..])).filter(|o| !o.is_empty()).map(<[_]>::to_vec).collect();
        for owners in chains {
            for depth in 1..=owners.len() {
                if !c.boxes.contains_key(&owners[depth - 1]) {
                    let rects = self.inline_box(&owners[..depth], c);
                    c.boxes.insert(owners[depth - 1], rects);
                }
            }
        }
    }

    /// The border box on each line of the innermost element of `chain`. Its height is the content area of its own font, whatever it
    /// holds; vertical border and padding paint outside that and move no line.
    fn inline_box(&mut self, chain: &[NodeId], c: &Content) -> Vec<Rect> {
        let (depth, Some(&node)) = (chain.len(), chain.last()) else { return vec![] };
        let Some(cs) = self.b.styles.get(node) else { return vec![] };
        let (dx, dy) = self.shift(chain, c.place.width);
        let (border, padding) = inline_sides(cs);
        let (above, below) = (border.top + padding.top, border.bottom + padding.bottom);
        let mut own_font = None;
        let mut spans: Vec<(f32, f32, f32, (f32, f32))> = Vec::new();
        for (n, line) in c.lines.lines.iter().enumerate() {
            let mine: Vec<&Piece> = c.lines.pieces.iter().filter(|p| p.line == n && c.items[p.item].owners().get(depth - 1) == Some(&node)).collect();
            if mine.is_empty() {
                continue;
            }
            let own = |p: &Piece| c.items[p.item].owners().len() == depth;
            let shifted = |p: &Piece| c.items[p.item].owners()[depth..].iter().any(|o| self.shifts_baseline(*o));
            let text = mine.iter().filter(|p| own(p)).chain(&mine).find(|p| p.font.is_some() && !shifted(p));
            let baseline = text.and_then(|p| p.font).map_or(line.baseline, |f| f.0);
            let (ascent, descent) = match text.filter(|p| own(p)).and_then(|p| p.font) {
                Some((_, ascent, descent)) => (ascent, descent),
                None => *own_font.get_or_insert_with(|| content_area(self.b.env, node, TextStyle::of(cs))),
            };
            // The margin of an element is outside its own box and inside the boxes around it.
            let margin = |p: &Piece, at_start: bool| match &c.items[p.item] {
                ItemInfo::Edge { margin, start, .. } if own(p) && *start == at_start => *margin,
                _ => 0.0,
            };
            let left = mine.iter().map(|p| p.left + margin(p, true)).fold(f32::INFINITY, f32::min);
            let right = mine.iter().map(|p| p.right - margin(p, false)).fold(f32::NEG_INFINITY, f32::max);
            spans.push((left, right, baseline, (ascent, descent)));
        }
        if spans.is_empty()
            && let Some((line, x)) = c.anchors.iter().find(|a| a.owners.get(depth - 1) == Some(&node)).and_then(|a| c.lines.at(a.item))
        {
            spans.push((x, x, c.lines.lines[line].baseline, content_area(self.b.env, node, TextStyle::of(cs))));
        }
        spans
            .into_iter()
            .map(|(left, right, baseline, (ascent, descent))| Rect {
                x: left + dx,
                y: baseline - ascent - above + dy,
                w: right - left,
                h: ascent + descent + above + below,
            })
            .collect()
    }

    fn shifts_baseline(&self, node: NodeId) -> bool {
        self.b.styles.get(node).is_some_and(|cs| cs.display() == Display::Inline && parley_vertical_align(cs) != VerticalAlign::BASELINE)
    }

    /// Breaks the lines at the final width and reads glyph runs and atomic positions out of parley, each moved by its item's shift.
    fn shape(&mut self, t: taffy::NodeId, place: Place, items: &[ItemInfo], shifts: &[(f32, f32)]) -> Option<Lines> {
        let env = &mut *self.b.env;
        let scale = self.device_scale;
        let width = place.width;
        let Some(Ctx::Ifc(ifc)) = self.b.taffy.get_node_context_mut(t) else { return None };
        ensure_layout(env, ifc);
        ifc.layout.as_mut()?.set_alignment(ifc.align, parley::AlignmentOptions::default());
        let free = width - break_lines(ifc, Some(width))?;
        // The lines are aligned in the width they were broken at.
        let aligned = match ifc.align {
            parley::Alignment::Center => free / 2.0,
            parley::Alignment::Right | parley::Alignment::End => free,
            parley::Alignment::Justify if free > 0.0 => {
                ve_dom::diag::unsupported("text-wrap", "balance", "balanced lines are not justified");
                0.0
            }
            _ => 0.0,
        };
        let origin = (place.corner.0 + aligned, place.corner.1);
        let layout = ifc.layout.as_ref()?;
        let mut out = Lines { text: HashMap::new(), atomics: HashMap::new(), ellipsis: None, lines: Vec::new(), pieces: Vec::new() };
        let mut ellipsis = ifc.ellipsis.then(|| ellipsis_layout(env, ifc.owner, ifc.block.clone()));
        let dots = ellipsis.as_mut().and_then(|e| e.layout.as_mut());
        for (n, line) in layout.lines().enumerate() {
            let m = line.metrics();
            out.lines.push(Line { top: origin.1 + m.block_min_coord, bottom: origin.1 + m.block_max_coord, baseline: origin.1 + m.baseline });
            let visible = m.offset + m.advance - m.hanging_advance;
            let overflows = dots.is_some() && m.advance - m.hanging_advance > width + 0.01;
            let limit = overflows.then(|| width - dots.as_ref().map_or(0.0, |d| d.full_width()));
            let mut end = m.offset;
            let edge = |item: &PositionedLayoutItem<'_, u32>| match item {
                PositionedLayoutItem::InlineBox(ib) => match items.get(ib.id as usize) {
                    Some(ItemInfo::Edge { start, .. }) => Some(*start),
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
                        let idx = gr.style().brush as usize;
                        let tl = out.text.entry(idx).or_default();
                        let (dx, dy) = shifts[idx];
                        // The first character of a line stays even when it does not fit.
                        let keep = |x: f32, advance: f32| limit.is_none_or(|l| x + advance <= l + 0.01 || x <= m.offset + 0.01);
                        let Some(right) = push_run(&mut env.font_bytes, tl, &gr, (origin.0 + dx, origin.1 + dy), scale, keep) else { continue };
                        end = end.max(right);
                        // A collapsible space at the end of a line hangs outside the inline box.
                        let hangs = matches!(items[idx], ItemInfo::Text { collapse: true, .. });
                        if let Some(Item::Text { raw, range, style, .. }) = ifc.items.get(idx) {
                            if tl.text.is_empty() {
                                tl.text.clone_from(raw);
                            }
                            push_clusters(tl, &gr, (raw, range.start, &style.family), (origin.0 + dx, if hangs { visible } else { f32::INFINITY }));
                        }
                        let right = if hangs { right.min(visible) } else { right };
                        if right > gr.offset() || !hangs {
                            let sm = gr.span_metrics();
                            out.pieces.push(Piece {
                                item: idx,
                                line: n,
                                left: origin.0 + gr.offset(),
                                right: origin.0 + right,
                                font: Some((origin.1 + gr.baseline(), sm.ascent.round(), sm.descent.round())),
                            });
                        }
                    }
                    PositionedLayoutItem::InlineBox(ib) => {
                        let idx = ib.id as usize;
                        if edge(&PositionedLayoutItem::InlineBox(ib.clone())).is_none() && limit.is_some_and(|l| ib.x + ib.width > l + 0.01) {
                            ve_dom::diag::unsupported("text-overflow", "ellipsis", "an inline block, image or canvas cannot be cut by an ellipsis");
                        }
                        let (dx, dy) = shifts[idx];
                        let (x, y) = (origin.0 + ib.x, origin.1 + ib.y);
                        out.atomics.insert(idx, (x + dx, y + dy));
                        let font = if let ItemInfo::Edge { ascent, descent, .. } = &items[idx] { Some((y, *ascent, *descent)) } else { None };
                        out.pieces.push(Piece { item: idx, line: n, left: x, right: x + ib.width, font });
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

/// Adds the clusters of `gr`, whose text starts at byte `start` of the block's text. No cluster reaches past `limit` on its line.
fn push_clusters(tl: &mut TextLayout, gr: &parley::layout::GlyphRun<'_, u32>, (raw, start, stack): (&str, usize, &str), (left, limit): (f32, f32)) {
    let line = tl.line_rects.len().saturating_sub(1) as u32;
    let mut x = gr.offset();
    for c in gr.run().visual_clusters().filter(|c| c.style_index() == gr.style_index()) {
        let range = c.text_range();
        let (first, last) = (range.start.saturating_sub(start), range.end.saturating_sub(start));
        if let Some(text) = raw.get(first..last) {
            crate::fonts::note_missing(&c, text, stack);
        }
        let (from, to) = (x.min(limit), (x + c.advance()).min(limit));
        tl.clusters.push(TextCluster { start: first as u32, end: last as u32, line, x: left + from, w: to - from });
        x += c.advance();
    }
}

fn inline_sides(cs: &ComputedStyle) -> (Edges, Edges) {
    (
        Edges { top: cs.border_top_width(), right: cs.border_right_width(), bottom: cs.border_bottom_width(), left: cs.border_left_width() },
        Edges { top: cs.padding_top().px, right: cs.padding_right().px, bottom: cs.padding_bottom().px, left: cs.padding_left().px },
    )
}
