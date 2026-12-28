//! DOM and computed styles to a Taffy tree. Inline content becomes one text leaf per inline formatting context.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use parley::{
    FontContext, FontStyle, FontWeight, FontWidth, InlineBox, LayoutContext, LineHeight, StyleProperty, TextWrapMode, VerticalAlign, WhiteSpaceCollapse,
};
use taffy::style_helpers::{TaffyAuto, length};
use taffy::{AvailableSpace, ContainingBlockClaims, CoreStyle, Size, TaffyTree, compute_leaf_layout};
use ve_dom::{Document, NodeId, NodeKind};
use ve_style::typed::{self as css, ComputedStyle, StyleMap};

use crate::list::{self, Marker};
use crate::map::{Basis, Inner, display_of, filled_width, intrinsic_widths, lp, resolve_pct, taffy_style, uses_pct, uses_pct_size};
use crate::{BoxKind, FontRegistry, SymbolShape};

pub(crate) type TNode = taffy::NodeId;

/// Shared text machinery. One per engine, reused across frames.
pub(crate) struct Env {
    pub font_cx: FontContext,
    pub layout_cx: LayoutContext<u32>,
    pub font_bytes: HashMap<u64, Arc<Vec<u8>>>,
    pub registered: usize,
    /// Lowercase family names of the page's `@font-face` faces.
    families: std::collections::HashSet<String>,
    /// Font-family lists already compared with `families`.
    checked: std::collections::HashSet<String>,
    /// Shaped layouts by text and style, kept across frames; cleared when a font registers.
    pub shaped: HashMap<String, parley::Layout<u32>>,
    /// `VE_NO_SHAPE_CACHE` set: shape every frame again.
    no_shape_cache: bool,
    /// `ch` and friends by font, cleared when a face registers or is held.
    pub units: HashMap<String, ve_style::FontUnits>,
    pub measuring: bool,
    /// Lowercase `@font-face` families whose file Chrome would not have loaded yet: text falls back past them.
    held: std::collections::HashSet<String>,
    pub images: Option<Arc<ve_image::ImageCache>>,
}

impl Env {
    pub fn new() -> Self {
        let mut env = Env {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
            font_bytes: HashMap::new(),
            registered: 0,
            families: Default::default(),
            checked: Default::default(),
            shaped: HashMap::new(),
            no_shape_cache: std::env::var_os("VE_NO_SHAPE_CACHE").is_some(),
            held: Default::default(),
            images: None,
            units: HashMap::new(),
            measuring: false,
        };
        for face in &crate::fonts::BUNDLED {
            let data = Arc::new(face.sfnt());
            let blob = parley::fontique::Blob::new(data.clone() as Arc<dyn AsRef<[u8]> + Send + Sync>);
            env.font_bytes.insert(blob.id(), data);
            let info = parley::fontique::FontInfoOverride { family_name: Some(face.family), ..Default::default() };
            env.font_cx.collection.register_fonts(blob, Some(info));
        }
        env
    }

    /// Returns whether the held families changed; text shaped before then is dropped.
    pub fn hold(&mut self, held: std::collections::HashSet<String>) -> bool {
        if held == self.held {
            return false;
        }
        self.held = held;
        self.shaped.clear();
        self.units.clear();
        true
    }

    /// `stack` (a `pin_generics` list) without the held families; the default serif when nothing is left, as Chrome draws.
    fn stack<'a>(&self, stack: &'a str) -> std::borrow::Cow<'a, str> {
        if self.held.is_empty() {
            return stack.into();
        }
        let kept: Vec<&str> = stack.split(", ").filter(|f| !self.held.contains(&f.trim_matches('"').to_ascii_lowercase())).collect();
        if kept.is_empty() { crate::fonts::pin_generics(&["serif".to_string()]).into() } else { kept.join(", ").into() }
    }

    /// Records a `font-family` list that none of the page's faces provides: parley would pick a system font, which differs per machine.
    fn note_family(&mut self, stack: &str) {
        if !self.checked.insert(stack.to_string()) {
            return;
        }
        for name in stack.split(',').map(|f| f.trim().trim_matches(['"', '\''])) {
            if self.families.contains(&name.to_ascii_lowercase()) || crate::fonts::BUNDLED.iter().any(|b| b.family == name) {
                return;
            }
            if crate::fonts::is_system_ui(name) {
                if self.font_cx.collection.generic_families(parley::GenericFamily::SystemUi).next().is_some() {
                    ve_dom::diag::warn("font-family", stack, "system-ui is the system UI font of this machine; other machines may draw another font");
                    return;
                }
                continue;
            }
            if self.font_cx.collection.family_id(name).is_some() {
                ve_dom::diag::warn("font-family", stack, &format!("{name} is a system font here; other machines may draw another font"));
                return;
            }
        }
        ve_dom::diag::unsupported("font-family", stack, "no @font-face of the page, pinned font or installed font provides it");
    }

    /// Registers page fonts not yet known. Faces register under the `@font-face` family name.
    pub fn sync_fonts(&mut self, fonts: &FontRegistry) {
        if self.registered != fonts.faces().len() {
            self.shaped.clear();
            self.checked.clear();
            self.units.clear();
        }
        for face in &fonts.faces()[self.registered.min(fonts.faces().len())..] {
            let blob = parley::fontique::Blob::new(face.data.clone() as Arc<dyn AsRef<[u8]> + Send + Sync>);
            self.font_bytes.insert(blob.id(), face.data.clone());
            self.families.insert(face.family.to_ascii_lowercase());
            let weight = (face.weight_min == face.weight_max).then(|| parley::fontique::FontWeight::new(face.weight_min as f32));
            let range = (parley::fontique::FontWeight::new(face.weight_min as f32), parley::fontique::FontWeight::new(face.weight_max as f32));
            let info = parley::fontique::FontInfoOverride {
                family_name: Some(face.family.as_str()),
                weight,
                style: face.italic.then_some(parley::fontique::FontStyle::Italic),
                weight_range: Some(range),
                width_range: face.stretch.map(|(lo, hi)| (FontWidth::from_percentage(lo), FontWidth::from_percentage(hi))),
                ..Default::default()
            };
            self.font_cx.collection.register_fonts(blob, Some(info));
        }
        self.registered = fonts.faces().len();
    }
}

/// `font-optical-sizing: auto` (the only value ve-style takes): Blink sets a font's `opsz` axis to the font size in px.
pub(crate) fn optical_size(size: f32) -> parley::FontVariations<'static> {
    parley::FontVariations::Source(format!("\"opsz\" {size}").into())
}

/// A text item's variations: Blink's `opsz` first, then `font-variation-settings`, which CSS Fonts 4 applies after
/// weight, width and optical size, so its axes win.
fn variation_source(size: f32, settings: &[css::FontVariation]) -> String {
    let mut source = format!("\"opsz\" {size}");
    for v in settings {
        let _ = std::fmt::Write::write_fmt(&mut source, format_args!(", \"{}\" {}", String::from_utf8_lossy(&v.tag), v.value));
    }
    source
}

/// What parley needs for one text item.
#[derive(Clone, Debug)]
pub(crate) struct TextStyle {
    pub family: String,
    pub size: f32,
    pub weight: f32,
    pub italic: bool,
    pub letter_spacing: f32,
    pub word_spacing: f32,
    /// `font-stretch` in percent of normal width.
    pub font_stretch: f32,
    pub line_height: LineHeightSpec,
    pub word_break: parley::WordBreak,
    pub overflow_anywhere: bool,
    /// `font-feature-settings` source; empty when none applies.
    pub features: String,
    /// `FontVariations` source: optical size and `font-variation-settings`.
    pub variations: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum LineHeightSpec {
    Normal,
    Number(f32),
    Px(f32),
}

impl TextStyle {
    pub fn of(cs: &ComputedStyle) -> TextStyle {
        let (word_break, word_break_anywhere) = match cs.word_break() {
            css::WordBreak::Normal => (parley::WordBreak::Normal, false),
            css::WordBreak::KeepAll => (parley::WordBreak::KeepAll, false),
            css::WordBreak::BreakAll => (parley::WordBreak::BreakAll, false),
            css::WordBreak::BreakWord => (parley::WordBreak::Normal, true),
        };
        TextStyle {
            family: crate::fonts::pin_generics(cs.font_family()),
            size: cs.font_size(),
            weight: cs.font_weight(),
            italic: match cs.font_style() {
                css::FontStyle::Normal => false,
                css::FontStyle::Italic | css::FontStyle::Oblique => true,
            },
            letter_spacing: cs.letter_spacing(),
            word_spacing: cs.word_spacing(),
            font_stretch: cs.font_stretch(),
            line_height: match cs.line_height() {
                css::LineHeight::Normal => LineHeightSpec::Normal,
                css::LineHeight::Number(n) => LineHeightSpec::Number(n),
                css::LineHeight::Px(v) => LineHeightSpec::Px(v),
            },
            word_break,
            overflow_anywhere: word_break_anywhere
                || match cs.overflow_wrap() {
                    css::OverflowWrap::Normal => false,
                    css::OverflowWrap::Anywhere | css::OverflowWrap::BreakWord => true,
                },
            features: feature_source(cs),
            variations: variation_source(cs.font_size(), cs.font_variation_settings()),
        }
    }

    /// The `::marker` style of list item `cs`: its own text style with Chrome's `font-variant-numeric: tabular-nums`.
    pub fn marker(cs: &ComputedStyle) -> TextStyle {
        let mut style = TextStyle::of(cs);
        style.features = ["\"tnum\" 1", &style.features].iter().filter(|f| !f.is_empty()).copied().collect::<Vec<_>>().join(", ");
        style
    }

    /// Every field, floats as their bits and strings with their length, so two styles share a key only when they are equal.
    fn write_key(&self, k: &mut String) {
        use std::fmt::Write;
        let lh = match self.line_height {
            LineHeightSpec::Normal => (0, 0),
            LineHeightSpec::Number(n) => (1, n.to_bits()),
            LineHeightSpec::Px(v) => (2, v.to_bits()),
        };
        let _ = write!(
            k,
            "{}:{}:{:x}:{:x}:{}:{:x}:{:x}:{:x}:{}.{:x}:{:?}:{}:{}:{}:{}:{}",
            self.family.len(),
            self.family,
            self.size.to_bits(),
            self.weight.to_bits(),
            self.italic as u8,
            self.letter_spacing.to_bits(),
            self.word_spacing.to_bits(),
            self.font_stretch.to_bits(),
            lh.0,
            lh.1,
            self.word_break,
            self.overflow_anywhere as u8,
            self.features.len(),
            self.features,
            self.variations.len(),
            self.variations
        );
    }

    fn line_height(&self) -> LineHeight {
        // Blink keeps a line height as a LayoutUnit, a whole number of 1/64 px, rounded to nearest.
        let layout_unit = |px: f32| (px * 64.0).round() / 64.0;
        match self.line_height {
            LineHeightSpec::Normal => LineHeight::MetricsRelative(1.0),
            LineHeightSpec::Number(n) => LineHeight::Absolute(layout_unit(n * self.size)),
            LineHeightSpec::Px(v) => LineHeight::Absolute(layout_unit(v)),
        }
    }
}

/// `vertical-align` for parley. A percentage is of the element's own line height.
pub(crate) fn parley_vertical_align(cs: &ComputedStyle) -> VerticalAlign {
    match cs.vertical_align() {
        css::VerticalAlign::Baseline => VerticalAlign::BASELINE,
        css::VerticalAlign::Sub => VerticalAlign::SUB,
        css::VerticalAlign::Super => VerticalAlign::SUPER,
        css::VerticalAlign::TextTop => VerticalAlign::TEXT_TOP,
        css::VerticalAlign::TextBottom => VerticalAlign::TEXT_BOTTOM,
        css::VerticalAlign::Middle => VerticalAlign::MIDDLE,
        css::VerticalAlign::Top => VerticalAlign::TOP,
        css::VerticalAlign::Bottom => VerticalAlign::BOTTOM,
        css::VerticalAlign::Shift(lp) => {
            let line_height = match cs.line_height() {
                css::LineHeight::Number(n) => Some(n * cs.font_size()),
                css::LineHeight::Px(v) => Some(v),
                css::LineHeight::Normal => None,
            };
            match line_height {
                Some(h) => VerticalAlign::length(lp.resolve(h)),
                None if lp.is_px_only() => VerticalAlign::length(lp.px),
                None => {
                    ve_dom::diag::unsupported("vertical-align", "<percentage>", "a percentage needs a line-height that is not `normal`");
                    VerticalAlign::BASELINE
                }
            }
        }
    }
}

/// The `font-variant-*` features, then `font-feature-settings`, which wins because it comes last.
fn feature_source(cs: &ComputedStyle) -> String {
    let n = cs.font_variant_numeric();
    let numeric = [(n.tabular, "tnum"), (n.proportional, "pnum"), (n.lining, "lnum"), (n.oldstyle, "onum"), (n.slashed_zero, "zero")];
    let mut tags: Vec<(&[u8], u32)> = numeric.iter().filter(|(on, _)| *on).map(|(_, tag)| (tag.as_bytes(), 1)).collect();
    let l = cs.font_variant_ligatures();
    let ligatures: [(Option<bool>, &[&str]); 4] =
        [(l.common, &["liga", "clig"]), (l.discretionary, &["dlig"]), (l.historical, &["hlig"]), (l.contextual, &["calt"])];
    for (on, names) in ligatures {
        if let Some(on) = on {
            tags.extend(names.iter().map(|tag| (tag.as_bytes(), u32::from(on))));
        }
    }
    tags.extend(cs.font_feature_settings().iter().map(|f| (&f.tag[..], f.value)));
    tags.iter().map(|(tag, value)| format!("\"{}\" {value}", String::from_utf8_lossy(tag))).collect::<Vec<_>>().join(", ")
}

pub(crate) enum Item {
    /// `marker`: the text of an inside list marker, whose `node` is the list item.
    Text {
        node: NodeId,
        owners: Vec<NodeId>,
        raw: String,
        style: TextStyle,
        collapse: bool,
        range: std::ops::Range<usize>,
        align: VerticalAlign,
        marker: bool,
    },
    /// An inside `disc`, `circle` or `square` marker: room at the start of the line.
    Symbol {
        node: NodeId,
        shape: SymbolShape,
        advance: f32,
        ascent: f32,
    },
    Atomic {
        built: usize,
        owners: Vec<NodeId>,
        width: f32,
        height: f32,
        baseline: Option<f32>,
        margin_left: f32,
        margin_top: f32,
        align: VerticalAlign,
    },
    /// The margin, border and padding at one side of an inline box: room in the line. `size` is border plus padding.
    Edge {
        owners: Vec<NodeId>,
        margin: f32,
        size: f32,
        start: bool,
        ascent: f32,
        descent: f32,
        align: VerticalAlign,
    },
}

/// An out-of-flow box among inline content, just before item `item`.
#[derive(Clone)]
pub(crate) struct Anchor {
    pub built: usize,
    pub owners: Vec<NodeId>,
    pub item: usize,
}

/// A plain inline element that is the containing block of out-of-flow boxes. They are the children of Taffy box `t`, which is in no
/// tree: it takes the size of the element once the lines are known.
#[derive(Clone)]
pub(crate) struct Holder {
    pub owner: NodeId,
    pub t: TNode,
}

/// One inline formatting context: its items, the string handed to parley, and the shaped layout once built.
pub(crate) struct Ifc {
    pub anchors: Vec<Anchor>,
    pub holders: Vec<Holder>,
    /// The block container whose style is the default text style.
    pub owner: NodeId,
    pub items: Vec<Item>,
    pub text: String,
    pub block: TextStyle,
    pub nowrap: bool,
    pub wrap: css::TextWrapStyle,
    /// Lines that overflow are cut and end in U+2026.
    pub ellipsis: bool,
    pub align: parley::Alignment,
    pub layout: Option<parley::Layout<u32>>,
}

pub(crate) enum Ctx {
    Ifc(Box<Ifc>),
}

pub(crate) struct Built {
    pub dom: Option<NodeId>,
    pub kind: BoxKind,
    pub t: TNode,
    pub children: Vec<usize>,
    pub ifc: bool,
    /// Inside an atomic inline, whose size the enclosing text took at build time.
    pub in_atomic: bool,
    /// An out-of-flow box that the text box beside it places.
    pub anchored: bool,
}

enum Flow {
    Text {
        node: NodeId,
        owners: Vec<NodeId>,
    },
    Br {
        node: NodeId,
        owners: Vec<NodeId>,
    },
    Atomic(NodeId, Vec<NodeId>),
    /// The start or end of an inline box that takes room in its line.
    Edge {
        owners: Vec<NodeId>,
        margin: f32,
        size: f32,
        start: bool,
    },
    Block(NodeId),
    Oof(NodeId, Vec<NodeId>),
    /// A built out-of-flow box and the inline element that holds it, if one does.
    Anchor {
        built: usize,
        owners: Vec<NodeId>,
        holder: Option<NodeId>,
    },
    Marker(NodeId),
}

pub(crate) struct Builder<'a> {
    pub doc: &'a Document,
    pub styles: &'a StyleMap,
    pub taffy: TaffyTree<Ctx>,
    pub built: Vec<Built>,
    pub env: &'a mut Env,
    /// Taffy failures; `layout` returns them as an error.
    pub errors: Vec<String>,
    /// How many atomic inlines enclose the box being built.
    pub atomic_depth: u32,
    /// Out-of-flow boxes taken out of the atomic inlines of the element being built, see `lift_out_of_flow`.
    pub lifted: Vec<TNode>,
}

pub(crate) fn keep<T, E: std::fmt::Debug>(errors: &mut Vec<String>, r: Result<T, E>, what: &str) -> Option<T> {
    match r {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(format!("{what}: {e:?}"));
            None
        }
    }
}

const REPLACED: [&str; 6] = ["img", "canvas", "video", "svg", "iframe", "picture"];

fn is_replaced(doc: &Document, n: NodeId) -> bool {
    doc.tag(n).is_some_and(|t| REPLACED.contains(&t))
}

/// The size of a replaced box: what the attributes and css give, else the natural size; the other side follows the aspect ratio.
fn natural_size(
    cs: &ComputedStyle,
    w: Option<f32>,
    h: Option<f32>,
    natural: Option<(f32, f32)>,
    missing: (f32, f32),
    auto_height: bool,
) -> (Size<Option<f32>>, Option<f32>) {
    let Some((iw, ih)) = natural.filter(|(iw, ih)| *iw > 0.0 && *ih > 0.0) else {
        return (Size { width: Some(w.unwrap_or(missing.0)), height: Some(h.unwrap_or(missing.1)) }, None);
    };
    let ratio = Some(iw / ih);
    let (css_w, css_h) = (matches!(cs.width(), css::Size::Lp(_)), !auto_height && matches!(cs.height(), css::Size::Lp(_)));
    if w.is_none() && h.is_none() && !css_w && !css_h {
        let px = |s: css::Size| match s {
            css::Size::Lp(l) if l.percent == 0.0 => Some(l.px),
            _ => None,
        };
        let (w, h) = fit_max((iw, ih), px(cs.max_width()), px(cs.max_height()));
        return (Size { width: Some(w), height: Some(h) }, None);
    }
    let (has_w, has_h) = (w.is_some() || css_w, h.is_some() || css_h);
    (Size { width: w, height: h }, ratio.filter(|_| has_w != has_h))
}

/// `natural` shrunk into the `max-*` limits with its ratio kept, which Taffy does not do: it clamps each side alone.
fn fit_max((w, h): (f32, f32), max_w: Option<f32>, max_h: Option<f32>) -> (f32, f32) {
    let scale = [max_w.map(|m| m / w), max_h.map(|m| m / h)].into_iter().flatten().fold(1.0, f32::min);
    (w * scale, h * scale)
}

/// A replaced box whose natural size a percentage `max-*` can shrink.
fn auto_sized_under_pct_max(cs: &ComputedStyle) -> bool {
    !matches!(cs.width(), css::Size::Lp(_)) && !matches!(cs.height(), css::Size::Lp(_)) && uses_pct_size(cs)
}

fn collapse_ws(s: &str, keep_newlines: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut pending_space = false;
    for ch in s.chars() {
        if ch == '\n' && keep_newlines {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push('\n');
            pending_space = false;
        } else if ch.is_ascii_whitespace() {
            pending_space = true;
        } else {
            if pending_space && !out.ends_with('\n') {
                out.push(' ');
            }
            pending_space = false;
            out.push(ch);
        }
    }
    if pending_space {
        out.push(' ');
    }
    out
}

fn transform_text(s: &str, mode: css::TextTransform) -> String {
    match mode {
        css::TextTransform::Uppercase => s.to_uppercase(),
        css::TextTransform::Lowercase => s.to_lowercase(),
        css::TextTransform::Capitalize => {
            let mut prev_alpha = false;
            s.chars()
                .map(|c| {
                    let up = !prev_alpha && c.is_alphabetic();
                    prev_alpha = c.is_alphanumeric();
                    if up { c.to_uppercase().next().unwrap_or(c) } else { c }
                })
                .collect()
        }
        css::TextTransform::None => s.to_string(),
    }
}

impl<'a> Builder<'a> {
    fn style_of(&self, n: NodeId) -> Option<&'a ComputedStyle> {
        self.styles.get(n)
    }

    /// The data of a text node; under a pseudo-element, its `content`.
    #[allow(clippy::disallowed_methods, reason = "a pseudo-element with no content has no text")]
    fn text_of(&self, node: NodeId) -> String {
        match self.doc.parent(node).filter(|&p| self.doc.is_pseudo(p)) {
            Some(p) => self.style_of(p).and_then(|s| s.content().text()).unwrap_or_default(),
            None => self.doc.text_content(node),
        }
    }

    /// The `vertical-align` of a text run: the nearest inline ancestor that shifts it.
    fn inline_vertical_align(&self, owners: &[NodeId]) -> VerticalAlign {
        owners
            .iter()
            .rev()
            .filter_map(|o| self.style_of(*o))
            .map(parley_vertical_align)
            .find(|a| *a != VerticalAlign::BASELINE)
            .unwrap_or(VerticalAlign::BASELINE)
    }

    fn push_built(&mut self, mut b: Built) -> usize {
        b.in_atomic = self.atomic_depth > 0;
        self.built.push(b);
        self.built.len() - 1
    }

    /// The viewport box above `html`.
    pub fn build_root(&mut self, root: NodeId, width: f32, height: f32) -> Option<usize> {
        let html = self.build_element(root)?;
        let style = taffy::Style { display: taffy::Display::Block, size: Size { width: length(width), height: length(height) }, ..Default::default() };
        let t = keep(&mut self.errors, self.taffy.new_with_children(style, &[self.built[html].t]), "viewport box")?;
        Some(self.push_built(Built { dom: None, kind: BoxKind::Block, t, children: vec![html], ifc: false, in_atomic: false, anchored: false }))
    }

    /// An element box and everything below it.
    pub fn build_element(&mut self, node: NodeId) -> Option<usize> {
        let cs = self.style_of(node)?;
        let (inner, _) = display_of(cs)?;
        let replaced = is_replaced(self.doc, node);
        if replaced {
            let (size, ratio) = self.replaced_size(node, cs, false);
            let mut style = taffy_style(cs, Inner::Block, Some(size));
            style.aspect_ratio = style.aspect_ratio.or(ratio);
            if self.fills_width(node, cs) {
                let width = filled_width(cs);
                style.box_sizing = taffy::BoxSizing::ContentBox;
                style.size.width = lp(width).into();
            }
            let t = keep(&mut self.errors, self.taffy.new_leaf(style), "replaced box")?;
            let kind = if self.doc.tag(node) == Some("svg") { BoxKind::Svg } else { BoxKind::Replaced };
            return Some(self.push_built(Built { dom: Some(node), kind, t, children: vec![], ifc: false, in_atomic: false, anchored: false }));
        }
        let mut flow = self.flatten(node, cs, inner);
        if cs.display() == css::Display::ListItem && cs.list_style_position() == css::ListStylePosition::Inside {
            flow.insert(0, Flow::Marker(node));
        }
        let outer = std::mem::take(&mut self.lifted);
        let children = self.build_children(node, cs, inner, flow);
        let lifted = std::mem::replace(&mut self.lifted, outer);
        let style = taffy_style(cs, inner, None);
        let tids: Vec<TNode> = children.iter().map(|&c| self.built[c].t).chain(lifted).collect();
        let t = keep(&mut self.errors, self.taffy.new_with_children(style, &tids), "element box")?;
        self.fit_intrinsic_width(t, cs);
        let kind = match inner {
            Inner::Block => BoxKind::Block,
            Inner::Flex => BoxKind::Flex,
            Inner::Grid => BoxKind::Grid,
        };
        Some(self.push_built(Built { dom: Some(node), kind, t, children, ifc: false, in_atomic: false, anchored: false }))
    }

    /// `auto_height`: the css height is a percentage of an indefinite height, so the natural ratio gives it.
    fn replaced_size(&self, node: NodeId, cs: &ComputedStyle, auto_height: bool) -> (Size<Option<f32>>, Option<f32>) {
        let attr = |name: &str| self.doc.get_attribute(node, name).and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok());
        let (w, h) = (attr("width"), attr("height"));
        let tag = self.doc.tag(node).unwrap_or("");
        if tag == "svg" {
            let natural = match (w, h, self.view_box_size(node)) {
                (Some(w), Some(h), _) => Some((w, h)),
                (Some(w), None, Some((vw, vh))) => Some((w, w * vh / vw)),
                (None, Some(h), Some((vw, vh))) => Some((h * vw / vh, h)),
                (None, None, view_box) => view_box,
                (_, _, None) => None,
            };
            if self.fills_width(node, cs) {
                return (Size::NONE, natural.map(|(w, h)| w / h));
            }
            return natural_size(cs, None, None, natural, (w.unwrap_or(300.0), h.unwrap_or(150.0)), auto_height);
        }
        if tag == "img" {
            let intrinsic = self.env.images.as_ref().zip(self.doc.get_attribute(node, "src")).and_then(|(cache, src)| cache.load(src)).map(|i| i.size());
            return natural_size(cs, None, None, intrinsic, (0.0, 0.0), auto_height);
        }
        if tag == "video" {
            return natural_size(cs, None, None, self.doc.intrinsic_size(node), (300.0, 150.0), auto_height);
        }
        (Size { width: Some(w.unwrap_or(300.0)), height: Some(h.unwrap_or(150.0)) }, None)
    }

    /// The size in the `viewBox` of an svg.
    fn view_box_size(&self, node: NodeId) -> Option<(f32, f32)> {
        let numbers: Vec<f32> = self.doc.get_attribute(node, "viewBox")?.split([' ', ',']).filter_map(|p| p.parse().ok()).collect();
        match numbers[..] {
            [_, _, w, h] if w > 0.0 && h > 0.0 => Some((w, h)),
            _ => None,
        }
    }

    /// An svg with a `viewBox` and no size has only a ratio: it is as wide as its containing block, as in Chrome.
    fn fills_width(&self, node: NodeId, cs: &ComputedStyle) -> bool {
        let sized = |s: css::Size| matches!(s, css::Size::Lp(_));
        let attr = |name: &str| self.doc.get_attribute(node, name).is_some();
        self.doc.tag(node) == Some("svg")
            && !sized(cs.width())
            && !sized(cs.height())
            && !attr("width")
            && !attr("height")
            && self.view_box_size(node).is_some()
    }

    /// The children of `node` in flow order, looking through plain inline elements.
    fn flatten(&self, node: NodeId, cs: &ComputedStyle, inner: Inner) -> Vec<Flow> {
        let _ = cs;
        let mut out = Vec::new();
        self.flatten_into(node, inner, &mut Vec::new(), &mut out);
        if inner != Inner::Block {
            out.sort_by_key(|f| match f {
                Flow::Block(c) | Flow::Oof(c, _) | Flow::Atomic(c, _) => self.style_of(*c).map_or(0, |s| s.order()),
                Flow::Text { .. } | Flow::Br { .. } | Flow::Edge { .. } | Flow::Marker(_) | Flow::Anchor { .. } => 0,
            });
        }
        out
    }

    fn flatten_into(&self, node: NodeId, container_inner: Inner, owners: &mut Vec<NodeId>, out: &mut Vec<Flow>) {
        for c in self.doc.flat_children(node) {
            match &self.doc.node(c).kind {
                NodeKind::Text(_) => out.push(Flow::Text { node: c, owners: owners.clone() }),
                NodeKind::Element(e) => {
                    let Some(cs) = self.style_of(c) else { continue };
                    if cs.display() == css::Display::Contents && !is_replaced(self.doc, c) {
                        self.flatten_into(c, container_inner, owners, out);
                        continue;
                    }
                    let Some((_, inline_level)) = display_of(cs) else { continue };
                    if self.doc.is_pseudo(c) && cs.content().text().is_none() {
                        continue;
                    }
                    if e.tag == "q" && cs.quotes() == css::Quotes::Auto && self.doc.pseudos(c).is_none() {
                        // Chrome puts quote marks around a `<q>`; there is no generated content here.
                        ve_dom::diag::unsupported("quotes", "auto", "the quote marks of a <q> are not drawn: set `quotes: none` and write them in the text");
                    }
                    if matches!(cs.position(), css::Position::Absolute | css::Position::Fixed) {
                        out.push(Flow::Oof(c, owners.clone()));
                        continue;
                    }
                    if e.tag == "br" {
                        out.push(Flow::Br { node: c, owners: owners.clone() });
                        continue;
                    }
                    if container_inner != Inner::Block {
                        out.push(Flow::Block(c));
                        continue;
                    }
                    let plain_inline = inline_level && cs.display() == css::Display::Inline && !is_replaced(self.doc, c);
                    if plain_inline {
                        owners.push(c);
                        let [start, end] = inline_edges(cs);
                        let edge = |(margin, size): (f32, f32), start| {
                            (margin != 0.0 || size != 0.0).then(|| Flow::Edge { owners: owners.clone(), margin, size, start })
                        };
                        let close = edge(end, false);
                        out.extend(edge(start, true));
                        self.flatten_into(c, container_inner, owners, out);
                        out.extend(close);
                        owners.pop();
                    } else if inline_level {
                        out.push(Flow::Atomic(c, owners.clone()));
                    } else {
                        out.push(Flow::Block(c));
                    }
                }
                _ => {}
            }
        }
    }

    fn build_children(&mut self, node: NodeId, cs: &ComputedStyle, inner: Inner, flow: Vec<Flow>) -> Vec<usize> {
        let mut children = Vec::new();
        let mut run: Vec<Flow> = Vec::new();
        let anonymous = inner != Inner::Block;
        for f in flow {
            match f {
                Flow::Marker(_) => run.push(f),
                Flow::Text { .. } | Flow::Br { .. } | Flow::Atomic(..) | Flow::Edge { .. } if !anonymous => run.push(f),
                Flow::Text { node: tn, owners } => {
                    let ws = self.text_of(tn);
                    if ws.trim().is_empty() {
                        continue;
                    }
                    let leaf = self.build_ifc(node, cs, vec![Flow::Text { node: tn, owners }]);
                    children.extend(leaf);
                }
                Flow::Br { .. } | Flow::Edge { .. } | Flow::Anchor { .. } => {}
                Flow::Atomic(c, _) | Flow::Block(c) => {
                    self.flush_run(node, cs, &mut run, &mut children);
                    if let Some(b) = self.build_element(c) {
                        children.push(b);
                    }
                }
                Flow::Oof(c, owners) => {
                    let Some(built) = self.build_element(c) else { continue };
                    if anonymous {
                        children.push(built);
                    } else {
                        let holder = self.style_of(c).and_then(|cs| self.holder_among(&owners, cs.position() == css::Position::Fixed));
                        run.push(Flow::Anchor { built, owners, holder });
                    }
                }
            }
        }
        self.flush_run(node, cs, &mut run, &mut children);
        children
    }

    fn flush_run(&mut self, node: NodeId, cs: &ComputedStyle, run: &mut Vec<Flow>, children: &mut Vec<usize>) {
        if run.is_empty() {
            return;
        }
        let items = std::mem::take(run);
        let out_of_flow: Vec<(usize, bool)> =
            items.iter().filter_map(|f| if let Flow::Anchor { built, holder, .. } = f { Some((*built, holder.is_some())) } else { None }).collect();
        let ifc = self.build_ifc(node, cs, items);
        if ifc.is_none() && out_of_flow.iter().any(|(_, held)| *held) {
            ve_dom::diag::unsupported("position", "absolute", "a box placed against an inline element in a line with no text");
        }
        children.extend(out_of_flow.iter().filter(|(_, held)| !held || ifc.is_none()).map(|(built, _)| *built));
        children.extend(ifc);
    }

    /// The innermost of `owners`, plain inline elements, that is the containing block of an absolute or fixed box among them.
    fn holder_among(&self, owners: &[NodeId], fixed: bool) -> Option<NodeId> {
        let holds = |cs: &ComputedStyle| {
            let claims = inline_claims(cs);
            if fixed { claims.fixed } else { claims.absolute }
        };
        owners.iter().rev().copied().find(|o| self.style_of(*o).is_some_and(holds))
    }

    /// Takes the boxes an atomic inline does not hold: those an inline element around it holds, by that element. The rest go up.
    fn split_lifted(&mut self, from: usize, owners: &[NodeId]) -> Vec<(NodeId, TNode)> {
        let mut held = Vec::new();
        for t in self.lifted.split_off(from) {
            let fixed = self.taffy.style(t).is_ok_and(|s| s.position == taffy::Position::Fixed);
            match self.holder_among(owners, fixed) {
                Some(o) => held.push((o, t)),
                None => self.lifted.push(t),
            }
        }
        held
    }

    /// One detached Taffy box per inline element that holds out-of-flow boxes.
    fn holders(&mut self, held: Vec<(NodeId, TNode)>) -> Vec<Holder> {
        let mut groups: Vec<(NodeId, Vec<TNode>)> = Vec::new();
        for (owner, t) in held {
            match groups.iter_mut().find(|(o, _)| *o == owner) {
                Some((_, ts)) => ts.push(t),
                None => groups.push((owner, vec![t])),
            }
        }
        let made = groups.into_iter().filter_map(|(owner, ts)| {
            let t = keep(&mut self.errors, self.taffy.new_with_children(taffy::Style::default(), &ts), "inline containing block")?;
            Some(Holder { owner, t })
        });
        made.collect()
    }

    /// One text leaf for a run of text and atomic inlines under `block`.
    fn build_ifc(&mut self, block: NodeId, bcs: &ComputedStyle, flow: Vec<Flow>) -> Option<usize> {
        let mut items: Vec<Item> = Vec::new();
        let mut anchors: Vec<Anchor> = Vec::new();
        let mut held: Vec<(NodeId, TNode)> = Vec::new();
        for f in flow {
            match f {
                Flow::Anchor { built, owners, holder } => {
                    held.extend(holder.map(|h| (h, self.built[built].t)));
                    anchors.push(Anchor { built, owners, item: items.len() });
                }
                Flow::Text { node, owners } => {
                    let parent = self.doc.parent(node)?;
                    let pcs = self.style_of(parent).unwrap_or(bcs);
                    let ws = pcs.white_space_collapse();
                    let preserve = matches!(ws, css::WhiteSpaceCollapse::Preserve | css::WhiteSpaceCollapse::BreakSpaces);
                    let raw = transform_text(&self.text_of(node), pcs.text_transform());
                    let collapse_keep_nl = ws == css::WhiteSpaceCollapse::PreserveBreaks;
                    let raw = if preserve { raw } else { collapse_ws(&raw, collapse_keep_nl) };
                    let align = self.inline_vertical_align(&owners);
                    items.push(Item::Text { node, owners, raw, style: TextStyle::of(pcs), collapse: !preserve, range: 0..0, align, marker: false });
                }
                Flow::Br { node, owners } => {
                    let parent = self.doc.parent(node)?;
                    let pcs = self.style_of(parent).unwrap_or(bcs);
                    items.push(Item::Text {
                        node,
                        owners,
                        raw: "\n".to_string(),
                        style: TextStyle::of(pcs),
                        collapse: false,
                        range: 0..0,
                        align: VerticalAlign::BASELINE,
                        marker: false,
                    });
                }
                Flow::Marker(node) => items.extend(self.inside_marker(node)),
                Flow::Edge { owners, margin, size, start } => {
                    let owner = *owners.last()?;
                    let style = TextStyle::of(self.style_of(owner).unwrap_or(bcs));
                    let align = self.inline_vertical_align(&owners);
                    let (ascent, descent) = crate::engine::content_area(self.env, owner, style);
                    if margin + size < 0.0 {
                        ve_dom::diag::unsupported("margin", "negative", "a negative margin on an inline box is not drawn");
                    }
                    items.push(Item::Edge { owners, margin, size, start, ascent, descent, align });
                }
                Flow::Atomic(c, owners) => {
                    self.atomic_depth += 1;
                    let b = self.build_element(c);
                    self.atomic_depth -= 1;
                    let Some(b) = b else { continue };
                    let t = self.built[b].t;
                    let above = self.lifted.len();
                    self.lift_out_of_flow(t, ContainingBlockClaims::NONE);
                    held.extend(self.split_lifted(above, &owners));
                    self.compute_subtree(t);
                    let lay = *keep(&mut self.errors, self.taffy.layout(t), "atomic inline layout")?;
                    let baseline = self.atomic_baseline(b);
                    let align = self.style_of(c).map_or(VerticalAlign::BASELINE, parley_vertical_align);
                    items.push(Item::Atomic {
                        built: b,
                        owners,
                        width: lay.size.width + lay.margin.left + lay.margin.right,
                        height: lay.size.height + lay.margin.top + lay.margin.bottom,
                        baseline: baseline.map(|bl| bl + lay.margin.top),
                        margin_left: lay.margin.left,
                        margin_top: lay.margin.top,
                        align,
                    });
                }
                _ => {}
            }
        }
        finish_collapse(&mut items);
        let has_content = items.iter().any(|i| match i {
            Item::Text { raw, .. } => !raw.is_empty(),
            Item::Atomic { .. } | Item::Edge { .. } | Item::Symbol { .. } => true,
        });
        if !has_content {
            return None;
        }
        let align = match bcs.text_align() {
            css::TextAlign::Center => parley::Alignment::Center,
            css::TextAlign::Right | css::TextAlign::End => parley::Alignment::Right,
            css::TextAlign::Justify => parley::Alignment::Justify,
            css::TextAlign::Start | css::TextAlign::Left | css::TextAlign::MatchParent => parley::Alignment::Left,
        };
        // A flex or grid container's text sits in an anonymous item, which does not inherit `text-overflow`.
        let flex_or_grid = matches!(bcs.display(), css::Display::Flex | css::Display::InlineFlex | css::Display::Grid | css::Display::InlineGrid);
        let ellipsis = bcs.text_overflow() == css::TextOverflow::Ellipsis && bcs.overflow_x() != css::Overflow::Visible && !flex_or_grid;
        anchors.iter().for_each(|a| self.built[a.built].anchored = true);
        let ifc = Ifc {
            anchors,
            holders: self.holders(held),
            owner: block,
            items,
            text: String::new(),
            block: TextStyle::of(bcs),
            nowrap: bcs.text_wrap_mode() == css::TextWrapMode::NoWrap,
            wrap: bcs.text_wrap_style(),
            ellipsis,
            align,
            layout: None,
        };
        let t = keep(&mut self.errors, self.taffy.new_leaf_with_context(taffy::Style::default(), Ctx::Ifc(Box::new(ifc))), "text box")?;
        Some(self.push_built(Built { dom: None, kind: BoxKind::Block, t, children: vec![], ifc: true, in_atomic: false, anchored: false }))
    }

    fn inside_marker(&mut self, node: NodeId) -> Option<Item> {
        let cs = self.style_of(node)?;
        let style = TextStyle::marker(cs);
        Some(match list::marker(self.doc, self.styles, node)? {
            Marker::Text(raw) => Item::Text { node, owners: vec![], raw, style, collapse: false, range: 0..0, align: VerticalAlign::BASELINE, marker: true },
            Marker::Symbol(shape) => {
                let ascent = crate::engine::content_area(self.env, node, style).0;
                // `InlineMarginsForInside`: 1px before the line's start, 1em after the symbol.
                Item::Symbol { node, shape, advance: list::symbol_width(ascent) + cs.font_size() - 1.0, ascent }
            }
        })
    }

    /// Taffy has no `min-content` or `max-content` width, so the box is laid out alone under that available space and the
    /// keyword becomes the measured length, in the box's own `box-sizing`.
    fn fit_intrinsic_width(&mut self, t: TNode, cs: &ComputedStyle) {
        let wanted = intrinsic_widths(cs);
        if wanted.iter().all(Option::is_none) {
            return;
        }
        let Ok(style) = self.taffy.style(t).cloned() else { return };
        let mut fitted = style.clone();
        let content_box = style.box_sizing == taffy::BoxSizing::ContentBox;
        for (i, space) in wanted.into_iter().enumerate() {
            let Some(space) = space else { continue };
            let mut alone = style.clone();
            alone.size.width = TaffyAuto::AUTO;
            alone.min_size.width = TaffyAuto::AUTO;
            alone.max_size.width = TaffyAuto::AUTO;
            keep(&mut self.errors, self.taffy.set_style(t, alone), "intrinsic width");
            let env = &mut *self.env;
            let r = self.taffy.compute_layout_with_measure(t, Size { width: space, height: AvailableSpace::MaxContent }, |inputs, _id, ctx, style| {
                measure(env, inputs, ctx, style)
            });
            keep(&mut self.errors, r, "intrinsic width");
            let Some(lay) = keep(&mut self.errors, self.taffy.layout(t), "intrinsic width").copied() else { return };
            let edges = if content_box { lay.padding.left + lay.padding.right + lay.border.left + lay.border.right } else { 0.0 };
            let w = lay.size.width - edges;
            match i {
                0 => fitted.size.width = length(w),
                1 => fitted.min_size.width = length(w),
                _ => fitted.max_size.width = length(w),
            }
        }
        keep(&mut self.errors, self.taffy.set_style(t, fitted), "intrinsic width");
    }

    /// Lays out the whole tree at the viewport size.
    pub fn compute_root(&mut self, t: TNode, width: f32, height: f32) {
        let env = &mut *self.env;
        let r = self.taffy.compute_layout_with_measure(
            t,
            Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(height) },
            |inputs, _id, ctx, style| measure(env, inputs, ctx, style),
        );
        keep(&mut self.errors, r, "layout");
    }

    /// Taffy cannot resolve a percentage of an atomic inline, which is laid out alone, nor keep the ratio of an image under a
    /// percentage `max-*`. Those boxes are laid out once without it, then restyled with the value resolved against the
    /// containing block, until no box changes. True when a box has one.
    pub fn resolve_percentages(&mut self, top: usize, width: f32, height: f32) -> bool {
        let mut atomics: HashMap<usize, usize> = HashMap::new();
        for (i, b) in self.built.iter().enumerate().filter(|(_, b)| b.ifc) {
            let Some(Ctx::Ifc(ifc)) = self.taffy.get_node_context(b.t) else { continue };
            atomics.extend(ifc.items.iter().filter_map(|it| match it {
                Item::Atomic { built, .. } => Some((*built, i)),
                Item::Text { .. } | Item::Edge { .. } | Item::Symbol { .. } => None,
            }));
        }
        let pending: Vec<usize> = (0..self.built.len())
            .filter(|&i| {
                let replaced = matches!(self.built[i].kind, BoxKind::Replaced);
                let atomic = atomics.contains_key(&i);
                let needs = |n: NodeId, cs: &ComputedStyle| (atomic && (uses_pct(cs) || self.fills_width(n, cs))) || (replaced && auto_sized_under_pct_max(cs));
                self.built[i].dom.and_then(|n| Some((n, self.style_of(n)?))).is_some_and(|(n, cs)| needs(n, cs))
            })
            .collect();
        if pending.is_empty() {
            return false;
        }
        let mut parent: Vec<Option<usize>> = vec![None; self.built.len()];
        for (i, b) in self.built.iter().enumerate() {
            for &c in &b.children {
                parent[c] = Some(i);
            }
        }
        // True for a box inside one that an inline element holds: that one is laid out only once the lines are known.
        let in_held = |mut i: usize| {
            while let Some(up) = parent[i].or_else(|| atomics.get(&i).copied()) {
                i = up;
            }
            i != top
        };
        if pending.iter().any(|&i| in_held(i)) {
            ve_dom::diag::unsupported("width", "%", "a percentage on an inline-block inside a box placed against an inline element");
        }
        let t = self.built[top].t;
        let mut atomic_restyles: HashMap<usize, u32> = HashMap::new();
        for _ in 0..8 {
            let mut changed = false;
            for &i in &pending {
                let Some(node) = self.built[i].dom else { continue };
                let Some(cs) = self.style_of(node) else { continue };
                let line = atomics.get(&i).copied();
                // An atomic inline in a shrink-to-fit block takes its percentage of the width it first gave that block, as in Chrome.
                if line.is_some() && atomic_restyles.get(&i).is_some_and(|n| *n >= 2) {
                    continue;
                }
                let fills = self.fills_width(node, cs);
                let Some(p) = line.map_or(parent[i], |l| parent[l]) else {
                    if fills && !uses_pct(cs) {
                        continue;
                    }
                    ve_dom::diag::problem("a percentage on an inline-block inside another inline-block is not supported");
                    continue;
                };
                let out_of_flow = matches!(cs.position(), css::Position::Absolute | css::Position::Fixed);
                let Some(basis) = self.basis_of(p, out_of_flow) else { continue };
                let inner = match self.built[i].kind {
                    BoxKind::Flex => Inner::Flex,
                    BoxKind::Grid => Inner::Grid,
                    _ => Inner::Block,
                };
                let auto_height = line.is_some() && basis.height.is_none() && matches!(cs.height(), css::Size::Lp(l) if l.percent != 0.0);
                let replaced = matches!(self.built[i].kind, BoxKind::Replaced | BoxKind::Svg).then(|| self.replaced_size(node, cs, auto_height));
                let mut style = taffy_style(cs, inner, replaced.map(|r| r.0));
                style.aspect_ratio = style.aspect_ratio.or(replaced.and_then(|r| r.1));
                if line.is_some() {
                    resolve_pct(&mut style, cs, basis);
                }
                if fills {
                    style.size.width = length(filled_width(cs).resolve(basis.width).max(0.0));
                    style.box_sizing = taffy::BoxSizing::ContentBox;
                }
                if let Some((Size { width: Some(w), height: Some(h) }, _)) = replaced.filter(|_| auto_sized_under_pct_max(cs)) {
                    let max = |s: css::Size, basis: Option<f32>| match s {
                        css::Size::Lp(l) => basis.map(|b| l.resolve(b)),
                        _ => None,
                    };
                    let (w, h) = fit_max((w, h), max(cs.max_width(), Some(basis.width)), max(cs.max_height(), basis.height));
                    style.size = Size { width: length(w), height: length(h) };
                }
                let tn = self.built[i].t;
                if self.taffy.style(tn).is_ok_and(|old| *old != style) {
                    let r = self.taffy.set_style(tn, style);
                    keep(&mut self.errors, r, "percentage restyle");
                    self.fit_intrinsic_width(tn, cs);
                    if let Some(l) = line {
                        *atomic_restyles.entry(i).or_default() += 1;
                        self.resize_atomic(l, i);
                    }
                    changed = true;
                }
            }
            if !changed {
                return true;
            }
            self.compute_root(t, width, height);
        }
        ve_dom::diag::problem("a percentage does not settle after 8 layout passes");
        true
    }

    /// Takes the out-of-flow boxes that no box from the atomic inline down to `t` holds out of it. Taffy lays an atomic
    /// inline out alone, so it would place them against the inline and not against their containing block further up.
    fn lift_out_of_flow(&mut self, t: TNode, held: ContainingBlockClaims) {
        let Some(claims) = keep(&mut self.errors, self.taffy.style(t), "atomic inline style").map(CoreStyle::is_containing_block) else { return };
        let held = ContainingBlockClaims { absolute: held.absolute || claims.absolute, fixed: held.fixed || claims.fixed };
        for c in keep(&mut self.errors, self.taffy.children(t), "atomic inline children").into_iter().flatten() {
            let Some((position, inset)) = keep(&mut self.errors, self.taffy.style(c), "atomic inline style").map(|s| (s.position, s.inset)) else { continue };
            let free = match position {
                taffy::Position::Absolute => !held.absolute,
                taffy::Position::Fixed => !held.fixed,
                _ => false,
            };
            let set = (!inset.left.is_auto() || !inset.right.is_auto(), !inset.top.is_auto() || !inset.bottom.is_auto());
            match set {
                (true, true) if free => {
                    let r = self.taffy.remove_child(t, c);
                    self.lifted.extend(keep(&mut self.errors, r, "lift an out-of-flow box"));
                }
                (true, false) | (false, true) if free => {
                    let fix = "an absolutely positioned box in an inline-block or inline-flex needs left or right and top or bottom, or a positioned parent";
                    ve_dom::diag::unsupported("position", "absolute", fix);
                }
                _ => self.lift_out_of_flow(c, held),
            }
        }
    }

    /// Lays atomic box `b` out again and gives its new size to the text box `line` that holds it.
    fn resize_atomic(&mut self, line: usize, b: usize) {
        let t = self.built[b].t;
        self.compute_subtree(t);
        let Some(lay) = keep(&mut self.errors, self.taffy.layout(t), "atomic inline layout").copied() else { return };
        let new_baseline = self.atomic_baseline(b).map(|bl| bl + lay.margin.top);
        let line_t = self.built[line].t;
        if let Some(Ctx::Ifc(ifc)) = self.taffy.get_node_context_mut(line_t) {
            for it in &mut ifc.items {
                if let Item::Atomic { built, width, height, baseline, margin_left, margin_top, .. } = it
                    && *built == b
                {
                    *width = lay.size.width + lay.margin.left + lay.margin.right;
                    *height = lay.size.height + lay.margin.top + lay.margin.bottom;
                    *baseline = new_baseline;
                    (*margin_left, *margin_top) = (lay.margin.left, lay.margin.top);
                }
            }
            ifc.layout = None;
        }
        self.dirty_up(line_t);
    }

    /// What a percentage on a child of built box `p` resolves against: the padding box for an absolutely positioned child,
    /// else the content box, whose height counts only when the css or the insets give it.
    fn basis_of(&mut self, p: usize, out_of_flow: bool) -> Option<Basis> {
        let tn = self.built[p].t;
        let lay = *keep(&mut self.errors, self.taffy.layout(tn), "containing block layout")?;
        let inner_width = lay.size.width - lay.border.left - lay.border.right;
        let inner_height = lay.size.height - lay.border.top - lay.border.bottom;
        if out_of_flow {
            return Some(Basis { width: inner_width, height: Some(inner_height) });
        }
        let definite_height = self.built[p].dom.is_none()
            || self.taffy.style(tn).is_ok_and(|s| {
                let inset = s.position == taffy::Position::Absolute && !s.inset.top.is_auto() && !s.inset.bottom.is_auto();
                s.size.height != taffy::Dimension::AUTO || inset
            });
        let width = inner_width - lay.padding.left - lay.padding.right;
        let height = definite_height.then_some(inner_height - lay.padding.top - lay.padding.bottom);
        Some(Basis { width, height })
    }

    /// Gives the boxes and text of `nodes` their style in `self.styles`, in a tree built from other styles that differ only
    /// in properties `restyles_in_place` names. False when a box of `nodes` needs the tree built again.
    pub fn restyle(&mut self, boxes: &HashMap<NodeId, usize>, nodes: &HashSet<NodeId>) -> bool {
        let (doc, styles) = (self.doc, self.styles);
        let edged: HashSet<NodeId> = self
            .built
            .iter()
            .filter_map(|b| self.taffy.get_node_context(b.t))
            .flat_map(|Ctx::Ifc(ifc)| &ifc.items)
            .filter_map(|it| if let Item::Edge { owners, .. } = it { owners.last().copied() } else { None })
            .collect();
        for n in nodes {
            let Some(&bi) = boxes.get(n) else {
                // The sides of a plain inline element are items of its line, made with the tree.
                let sides = |cs: &ComputedStyle| cs.display() == css::Display::Inline && inline_edges(cs).iter().any(|(margin, size)| margin + size != 0.0);
                if edged.contains(n) || styles.get(*n).is_some_and(sides) {
                    return false;
                }
                continue;
            };
            let (t, kind, in_atomic) = (self.built[bi].t, self.built[bi].kind, self.built[bi].in_atomic);
            let inner = match kind {
                BoxKind::Block => Inner::Block,
                BoxKind::Flex => Inner::Flex,
                BoxKind::Grid => Inner::Grid,
                _ => return false,
            };
            let Some(cs) = styles.get(*n) else { return false };
            if in_atomic || intrinsic_widths(cs).iter().any(Option::is_some) {
                return false;
            }
            let style = taffy_style(cs, inner, None);
            if self.taffy.style(t).is_ok_and(|old| *old != style) {
                let r = self.taffy.set_style(t, style);
                keep(&mut self.errors, r, "restyle");
                self.dirty_up(t);
            }
        }
        for bi in 0..self.built.len() {
            let Built { t, ifc: true, in_atomic, .. } = self.built[bi] else { continue };
            let Some(Ctx::Ifc(ifc)) = self.taffy.get_node_context_mut(t) else { continue };
            let text_parent = |it: &Item| match it {
                Item::Text { node, marker: true, .. } => Some(*node),
                Item::Text { node, .. } => doc.parent(*node),
                Item::Atomic { .. } | Item::Edge { .. } => None,
                // Its room follows the font size, which never restyles in place.
                Item::Symbol { .. } => None,
            };
            if !nodes.contains(&ifc.owner) && !ifc.items.iter().any(|it| text_parent(it).is_some_and(|p| nodes.contains(&p))) {
                continue;
            }
            let Some(bcs) = styles.get(ifc.owner) else { return false };
            if in_atomic {
                return false;
            }
            ifc.block = TextStyle::of(bcs);
            for it in &mut ifc.items {
                let parent = text_parent(it);
                if let Item::Text { style, marker, .. } = it {
                    let cs = parent.and_then(|p| styles.get(p)).unwrap_or(bcs);
                    *style = if *marker { TextStyle::marker(cs) } else { TextStyle::of(cs) };
                }
            }
            ifc.layout = None;
            self.dirty_up(t);
        }
        true
    }

    /// Clears the layout cache of `t` and of every box above it.
    fn dirty_up(&mut self, mut t: TNode) {
        loop {
            let _ = self.taffy.mark_dirty(t);
            match self.taffy.parent(t) {
                Some(p) => t = p,
                None => return,
            }
        }
    }

    pub fn compute_subtree(&mut self, t: TNode) {
        let env = &mut *self.env;
        let r = self.taffy.compute_layout_with_measure(
            t,
            Size { width: AvailableSpace::MaxContent, height: AvailableSpace::MaxContent },
            |inputs, _id, ctx, style| measure(env, inputs, ctx, style),
        );
        keep(&mut self.errors, r, "inline box layout");
    }

    /// The baseline of inline box `b`, from the top of its border box. `None`: it sits on its bottom margin edge.
    fn atomic_baseline(&mut self, b: usize) -> Option<f32> {
        let clips = self.scrolls(b);
        if clips && self.built[b].kind == BoxKind::Block { None } else { self.last_baseline(b) }
    }

    fn scrolls(&mut self, b: usize) -> bool {
        let style = keep(&mut self.errors, self.taffy.style(self.built[b].t), "baseline style");
        style.is_some_and(|s| s.overflow.x.is_scroll_container() || s.overflow.y.is_scroll_container())
    }

    fn last_baseline(&mut self, b: usize) -> Option<f32> {
        let (t, kind, ifc) = (self.built[b].t, self.built[b].kind, self.built[b].ifc);
        let size = keep(&mut self.errors, self.taffy.layout(t), "baseline layout")?.size;
        if ifc {
            let Some(Ctx::Ifc(ifc)) = self.taffy.get_node_context_mut(t) else { return None };
            break_lines(ifc, Some(size.width));
            return ifc.layout.as_ref()?.last_baseline();
        }
        let baseline = match kind {
            BoxKind::Flex | BoxKind::Grid => self.taffy.first_baseline(t),
            BoxKind::Block => {
                let children = self.built[b].children.clone();
                children.into_iter().rev().find_map(|c| {
                    let top = self.flow_top(c, size.height)?;
                    self.last_baseline(c).map(|baseline| top + baseline)
                })
            }
            _ => None,
        }?;
        Some(if self.scrolls(b) { baseline.clamp(0.0, size.height) } else { baseline })
    }

    /// The top of box `b` in its parent, `height` high, before `position: relative` moves it. `None`: `b` is out of flow.
    fn flow_top(&mut self, b: usize, height: f32) -> Option<f32> {
        let y = keep(&mut self.errors, self.taffy.layout(self.built[b].t), "baseline layout")?.location.y;
        let Some(cs) = self.built[b].dom.and_then(|n| self.style_of(n)) else { return Some(y) };
        let inset = |edge: css::LengthPercentageAuto| if let css::LengthPercentageAuto::Lp(l) = edge { Some(l.resolve(height)) } else { None };
        match cs.position() {
            css::Position::Absolute | css::Position::Fixed => None,
            css::Position::Relative => Some(y - inset(cs.top()).or(inset(cs.bottom()).map(|b| -b)).unwrap_or(0.0)),
            _ => Some(y),
        }
    }
}

/// `(margin, border plus padding)` at the left and at the right of an inline box.
fn inline_edges(cs: &ComputedStyle) -> [(f32, f32); 2] {
    let fixed = |l: css::LengthPercentage| {
        if l.percent != 0.0 {
            ve_dom::diag::unsupported("padding", "%", "a percentage padding or margin on an inline box is not drawn");
        }
        l.px
    };
    let margin = |m: css::LengthPercentageAuto| if let css::LengthPercentageAuto::Lp(l) = m { fixed(l) } else { 0.0 };
    [
        (margin(cs.margin_left()), cs.border_left_width() + fixed(cs.padding_left())),
        (margin(cs.margin_right()), cs.border_right_width() + fixed(cs.padding_right())),
    ]
}

/// What a plain inline box is the containing block of: transforms, perspective and containment do not apply to it.
fn inline_claims(cs: &ComputedStyle) -> ContainingBlockClaims {
    let fixed = !cs.filter().is_empty() || !cs.backdrop_filter().is_empty() || cs.will_change_any(&["filter", "backdrop-filter"]);
    ContainingBlockClaims { absolute: fixed || cs.position() != css::Position::Static || cs.will_change_any(&["position"]), fixed }
}

/// Drops a collapsible space at the start of the run, after another space and at the end.
fn finish_collapse(items: &mut [Item]) {
    let mut at_line_start = true;
    let mut last_text: Option<usize> = None;
    for (i, it) in items.iter_mut().enumerate() {
        match it {
            // A space after the marker goes, as one at the start of a line does.
            Item::Text { marker: true, .. } | Item::Symbol { .. } => {}
            Item::Text { raw, collapse, .. } => {
                if *collapse && at_line_start && raw.starts_with(' ') {
                    raw.remove(0);
                }
                if !raw.is_empty() {
                    at_line_start = raw.ends_with('\n') || (*collapse && raw.ends_with(' '));
                    last_text = Some(i);
                }
            }
            Item::Atomic { .. } => {
                at_line_start = false;
                last_text = None;
            }
            // Spaces collapse through the edge of an inline box.
            Item::Edge { .. } => {}
        }
    }
    if let Some(i) = last_text
        && let Item::Text { raw, collapse: true, .. } = &mut items[i]
        && raw.ends_with(' ')
    {
        raw.pop();
    }
}

/// Builds the parley layout of `ifc` once.
pub(crate) fn ensure_layout(env: &mut Env, ifc: &mut Ifc) {
    if ifc.layout.is_some() {
        return;
    }
    let mut text = String::new();
    let mut atomics: Vec<(usize, f32, f32, Option<f32>, u64, VerticalAlign)> = Vec::new();
    for (idx, it) in ifc.items.iter_mut().enumerate() {
        match it {
            Item::Text { raw, range, .. } => {
                let start = text.len();
                text.push_str(raw);
                *range = start..text.len();
            }
            Item::Atomic { width, height, baseline, align, .. } => {
                atomics.push((text.len(), *width, *height, *baseline, idx as u64, *align));
                text.push('\u{FFFC}');
            }
            Item::Edge { margin, size, align, .. } => {
                atomics.push((text.len(), (*margin + *size).max(0.0), 0.0, None, idx as u64, *align));
                text.push('\u{FFFC}');
            }
            Item::Symbol { advance, .. } => {
                atomics.push((text.len(), *advance, 0.0, None, idx as u64, VerticalAlign::BASELINE));
                text.push('\u{FFFC}');
            }
        }
    }
    for it in &ifc.items {
        if let Item::Text { style, range, .. } = it
            && !range.is_empty()
            && !env.measuring
        {
            env.note_family(&style.family);
        }
    }
    let key = (atomics.is_empty() && !env.no_shape_cache && !env.measuring).then(|| shape_key(ifc, &text));
    if let Some(hit) = key.as_ref().and_then(|k| env.shaped.get(k)) {
        ifc.layout = Some(hit.clone());
        ifc.text = text;
        return;
    }
    let b = &ifc.block;
    let default_stack = env.stack(&b.family).into_owned();
    let stacks: Vec<String> =
        ifc.items.iter().map(|it| if let Item::Text { style, .. } = it { env.stack(&style.family).into_owned() } else { String::new() }).collect();
    let mut builder = env.layout_cx.ranged_builder(&mut env.font_cx, &text, 1.0, true);
    builder.set_line_break_override(Some(parley::CHROMIUM_LINE_BREAK_OVERRIDE));
    builder.push_default(StyleProperty::FontFamily(default_stack.as_str().into()));
    builder.push_default(StyleProperty::FontSize(b.size));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(b.weight)));
    builder.push_default(StyleProperty::FontWidth(FontWidth::from_percentage(b.font_stretch)));
    builder.push_default(StyleProperty::FontStyle(if b.italic { FontStyle::Italic } else { FontStyle::Normal }));
    builder.push_default(StyleProperty::FontVariations(parley::FontVariations::Source(b.variations.clone().into())));
    builder.push_default(StyleProperty::LineHeight(b.line_height()));
    builder.push_default(StyleProperty::WhiteSpaceCollapse(WhiteSpaceCollapse::Preserve));
    builder.push_default(StyleProperty::TextWrapMode(if ifc.nowrap { TextWrapMode::NoWrap } else { TextWrapMode::Wrap }));
    for (idx, it) in ifc.items.iter().enumerate() {
        if let Item::Text { style, range, align, .. } = it
            && !range.is_empty()
        {
            builder.push(StyleProperty::VerticalAlign(*align), range.clone());
            builder.push(StyleProperty::WordSpacing(style.word_spacing), range.clone());
            builder.push(StyleProperty::FontWidth(FontWidth::from_percentage(style.font_stretch)), range.clone());
            builder.push(StyleProperty::FontFamily(stacks[idx].as_str().into()), range.clone());
            builder.push(StyleProperty::FontSize(style.size), range.clone());
            builder.push(StyleProperty::FontWeight(FontWeight::new(style.weight)), range.clone());
            builder.push(StyleProperty::FontVariations(parley::FontVariations::Source(style.variations.clone().into())), range.clone());
            builder.push(StyleProperty::FontStyle(if style.italic { FontStyle::Italic } else { FontStyle::Normal }), range.clone());
            builder.push(StyleProperty::LetterSpacing(style.letter_spacing), range.clone());
            builder.push(StyleProperty::LineHeight(style.line_height()), range.clone());
            builder.push(StyleProperty::Brush(idx as u32), range.clone());
            if style.word_break != parley::WordBreak::Normal {
                builder.push(StyleProperty::WordBreak(style.word_break), range.clone());
            }
            if !style.features.is_empty() {
                builder.push(StyleProperty::FontFeatures(style.features.as_str().into()), range.clone());
            }
            if style.overflow_anywhere {
                builder.push(StyleProperty::OverflowWrap(parley::OverflowWrap::Anywhere), range.clone());
            }
        }
    }
    for (index, width, height, baseline, id, vertical_align) in atomics {
        builder.push_inline_box(InlineBox { id, index, width, height, baseline, vertical_align });
    }
    let layout = builder.build(&text);
    if let Some(k) = key {
        env.shaped.insert(k, layout.clone());
    }
    ifc.layout = Some(layout);
    ifc.text = text;
}

/// Everything that changes the shaped glyphs: the text, the block style, the nowrap flag and each item's range and style.
fn shape_key(ifc: &Ifc, text: &str) -> String {
    use std::fmt::Write;
    let mut k = String::with_capacity(64 + text.len());
    ifc.block.write_key(&mut k);
    let _ = write!(k, "|{}|{:?}|", ifc.nowrap as u8, ifc.align);
    for it in &ifc.items {
        if let Item::Text { style, range, align, .. } = it {
            let _ = write!(k, "{}-{}", range.start, range.end);
            style.write_key(&mut k);
            let _ = write!(k, "{align:?};");
        }
    }
    k.push('|');
    k.push_str(text);
    k
}

/// Chrome balances a paragraph of at most this many lines.
const MAX_BALANCED_LINES: usize = 6;
/// Under this part of the width Chrome's `pretty` rewraps a paragraph to lengthen its last line.
const SHORT_LAST_LINE: f32 = 1.0 / 3.0;

/// Breaks the lines as `text-wrap-style` asks and returns the width they were broken at.
pub(crate) fn break_lines(ifc: &mut Ifc, width: Option<f32>) -> Option<f32> {
    let forced = ifc.text.contains('\n');
    let layout = ifc.layout.as_mut()?;
    layout.break_all_lines(width);
    let lines = layout.len();
    let full = width?;
    if ifc.nowrap || lines < 2 {
        return width;
    }
    match ifc.wrap {
        css::TextWrapStyle::Auto | css::TextWrapStyle::Stable => width,
        css::TextWrapStyle::Pretty => {
            let last = layout.get(lines - 1).map_or(0.0, |l| l.metrics().advance);
            if last < full * SHORT_LAST_LINE {
                ve_dom::diag::unsupported("text-wrap", "pretty", "a paragraph whose last line is under a third of its width is not rewrapped");
            }
            width
        }
        css::TextWrapStyle::Balance if forced || lines > MAX_BALANCED_LINES => width,
        css::TextWrapStyle::Balance => {
            let (mut low, mut high) = (0.0, full);
            while high - low > 0.5 {
                let mid = (low + high) / 2.0;
                layout.break_all_lines(Some(mid));
                if layout.len() > lines || layout.width() > mid { low = mid } else { high = mid }
            }
            layout.break_all_lines(Some(high));
            Some(high)
        }
    }
}

/// Taffy measure callback: text leaves size themselves with parley, other leaves are empty boxes.
pub(crate) fn measure(env: &mut Env, inputs: taffy::LayoutInput, ctx: Option<&mut Ctx>, style: &taffy::Style) -> taffy::LayoutOutput {
    match ctx {
        Some(Ctx::Ifc(ifc)) => {
            let mut out = compute_leaf_layout(inputs, style, taffy::px_plus_percent_value, |known, avail| measure_ifc(env, ifc, known, avail));
            out.baselines.first = ifc.layout.as_ref().and_then(|l| l.lines().next()).map(|line| line.metrics().baseline);
            out
        }
        None => compute_leaf_layout(inputs, style, taffy::px_plus_percent_value, |_, _| Size::ZERO),
    }
}

fn measure_ifc(env: &mut Env, ifc: &mut Ifc, known: Size<Option<f32>>, avail: Size<AvailableSpace>) -> Size<f32> {
    ensure_layout(env, ifc);
    let layout = ifc.layout.as_mut().expect("layout built");
    let constraint = match known.width {
        Some(w) => Some(w),
        None => match avail.width {
            AvailableSpace::MinContent => Some(layout.calculate_content_widths().min),
            AvailableSpace::MaxContent => None,
            AvailableSpace::Definite(w) => Some(w),
        },
    };
    break_lines(ifc, constraint);
    let layout = ifc.layout.as_ref().expect("layout built");
    // Shrink-to-fit text that wraps takes all the room it was offered, not the width of its longest line.
    let wraps = matches!(avail.width, AvailableSpace::Definite(w) if layout.calculate_content_widths().max > w);
    let used = match avail.width {
        AvailableSpace::Definite(w) if wraps => layout.width().max(w),
        _ => layout.width(),
    };
    Size { width: known.width.unwrap_or_else(|| used.ceil_to_64th()), height: known.height.unwrap_or_else(|| layout.height()) }
}

trait Ceil64 {
    fn ceil_to_64th(self) -> f32;
}

impl Ceil64 for f32 {
    /// A line that exactly fills its box must not wrap again from float noise.
    fn ceil_to_64th(self) -> f32 {
        (self * 64.0).ceil() / 64.0
    }
}
