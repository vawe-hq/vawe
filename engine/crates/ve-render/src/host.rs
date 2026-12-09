//! The page host the JS side calls: computed styles and boxes from the real style and layout engines.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ve_anim::{AnimatedValue, KeyframeInput};
use ve_dom::{Document, NodeId};
use ve_js::{BasicHost, FontFaceDecl, PageHost, Rect};
use ve_layout::{FontFace, FontRegistry, LayoutEngine, LayoutTree, LineShaper, TaffyLayout, Viewport, to_sfnt};
use ve_paint::{DisplayList, ImageCache, RasterImage, build_display_list_with_files};
use ve_style::{Length, StyleEngine, StyleMap, Value, typed};

#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    pub js: Duration,
    pub style: Duration,
    pub layout: Duration,
    pub paint: Duration,
    pub gpu: Duration,
    pub readback: Duration,
}

/// Properties whose animated value moves no box: a frame that animates only these reuses the layout of the document.
fn paint_only(name: &str) -> bool {
    matches!(
        name,
        "opacity" | "transform" | "translate" | "rotate" | "scale" | "transform-origin" | "filter" | "color" | "background-color" | "background" | "background-image" | "box-shadow" | "clip-path" | "mix-blend-mode" | "border-radius" | "visibility" | "fill" | "stroke" | "stroke-width" | "isolation"
    )
}

/// The document layout that script rect reads ask for and the animated layout of the frame live side by side.
const LAYOUT_SLOTS: usize = 2;

const INHERITED: [&str; 7] = ["visibility", "color", "letter-spacing", "line-height", "fill", "stroke", "stroke-width"];

/// State of one page that the host and the renderer both read. One per worker thread.
pub struct Shared {
    style: StyleEngine,
    typed: typed::StyleEngine,
    fonts: FontRegistry,
    layout: TaffyLayout,
    lines: LineShaper,
    viewport: (u32, u32),
    files: Arc<ImageCache>,
    styles: Option<(u64, Rc<StyleMap>)>,
    typed_styles: Option<(u64, Rc<typed::StyleMap>)>,
    trees: Vec<(String, Rc<LayoutTree>)>,
    pub timings: Timings,
}

pub type SharedRef = Rc<RefCell<Shared>>;

impl Shared {
    pub fn new(style: StyleEngine, typed: typed::StyleEngine, fonts: FontRegistry, viewport: (u32, u32), files: Arc<ImageCache>) -> SharedRef {
        let mut layout = TaffyLayout::new();
        layout.set_images(files.clone());
        Rc::new(RefCell::new(Shared { style, typed, fonts, layout, lines: LineShaper::new(), viewport, files, styles: None, typed_styles: None, trees: Vec::new(), timings: Timings::default() }))
    }

    fn base_styles(&mut self, doc: &Document) -> Rc<StyleMap> {
        if let Some((v, s)) = &self.styles
            && *v == doc.version()
        {
            return s.clone();
        }
        let t = Instant::now();
        let s = Rc::new(self.style.resolve(doc));
        self.timings.style += t.elapsed();
        self.styles = Some((doc.version(), s.clone()));
        s
    }

    fn base_typed(&mut self, doc: &Document) -> Rc<typed::StyleMap> {
        if let Some((v, s)) = &self.typed_styles
            && *v == doc.version()
        {
            return s.clone();
        }
        let s = Rc::new(self.typed.resolve(doc));
        self.typed_styles = Some((doc.version(), s.clone()));
        s
    }

    /// Lays an animated value over a typed style. A value the typed style cannot hold is recorded as a warning: the animation
    /// layer still hands over text that its own var() substitution may have emptied.
    fn override_typed(&self, style: &mut typed::ComputedStyle, property: &str, text: &str) {
        if let Err(reason) = self.typed.override_property(style, property, text) {
            ve_dom::diag::warn(property, text, &reason);
        }
    }

    fn layout_for(&mut self, doc: &Document, styles: &StyleMap, signature: &str) -> Option<Rc<LayoutTree>> {
        let key = format!("{}|{}|{}", doc.version(), self.fonts.faces().len(), signature);
        if let Some((_, t)) = self.trees.iter().find(|(k, _)| *k == key) {
            return Some(t.clone());
        }
        let t = Instant::now();
        let viewport = Viewport { width: self.viewport.0 as f32, height: self.viewport.1 as f32, scale: 1.0 };
        let laid = self.layout.layout(doc, styles, &self.fonts, viewport);
        let tree = Rc::new(laid.map_err(|e| ve_dom::diag::problem(e.to_string())).ok()?);
        self.timings.layout += t.elapsed();
        if self.trees.len() == LAYOUT_SLOTS {
            self.trees.remove(0);
        }
        self.trees.push((key, tree.clone()));
        Some(tree)
    }

    /// Hands an animated inherited value to the descendants that still inherit it (the animated node's own base value equals theirs).
    fn inherit_down(&self, doc: &Document, base: &StyleMap, out: &mut StyleMap, typed_out: &mut typed::StyleMap, node: NodeId, property: &str, text: &str) {
        let Some(prop) = ve_style::Property::from_name(property) else { return };
        let from = base.get(node).and_then(|s| s.get(prop)).cloned();
        for d in doc.descendants(node) {
            if d == node || base.get(d).and_then(|s| s.get(prop)).cloned() != from {
                continue;
            }
            if let Some(cs) = out.get_mut(d) {
                self.style.override_property(cs, property, text);
            }
            if let Some(cs) = typed_out.get_mut(d) {
                self.override_typed(cs, property, text);
            }
        }
    }

    /// The display list of the document with `samples` laid over its computed styles, and the layout it came from.
    pub fn list(&mut self, doc: &Document, samples: &[AnimatedValue], images: &std::collections::HashMap<NodeId, Arc<RasterImage>>) -> Option<(DisplayList, Rc<LayoutTree>)> {
        let base = self.base_styles(doc);
        let typed_base = self.base_typed(doc);
        let mut animated;
        let mut typed_animated;
        let mut styles: &StyleMap = &base;
        let mut typed_styles: &typed::StyleMap = &typed_base;
        let mut signature = String::new();
        if !samples.is_empty() {
            animated = (*base).clone();
            typed_animated = (*typed_base).clone();
            for s in samples {
                let text = s.value.css();
                if let Some(cs) = animated.get_mut(s.node) {
                    self.style.override_property(cs, &s.property, &text);
                }
                if let Some(cs) = typed_animated.get_mut(s.node) {
                    self.override_typed(cs, &s.property, &text);
                }
                if INHERITED.contains(&s.property.as_str()) {
                    self.inherit_down(doc, &base, &mut animated, &mut typed_animated, s.node, &s.property, &text);
                }
                if !paint_only(&s.property) {
                    signature.push_str(&format!("{:?}:{}:{};", s.node, s.property, text));
                }
            }
            styles = &animated;
            typed_styles = &typed_animated;
        }
        let tree = self.layout_for(doc, styles, &signature)?;
        let t = Instant::now();
        let list = build_display_list_with_files(doc, &tree, typed_styles, self.viewport.0, self.viewport.1, images, self.files.clone());
        self.timings.paint += t.elapsed();
        Some((list, tree))
    }
}

pub struct EngineHost {
    basic: BasicHost,
    shared: SharedRef,
    base_dir: PathBuf,
}

impl EngineHost {
    pub fn new(base_dir: PathBuf, viewport: (u32, u32), shared: SharedRef) -> EngineHost {
        EngineHost { basic: BasicHost::new(&base_dir, (viewport.0 as f64, viewport.1 as f64)), shared, base_dir }
    }
}

impl PageHost for EngineHost {
    fn query_selector_all(&mut self, doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, String> {
        self.basic.query_selector_all(doc, scope, selector)
    }

    fn matches(&mut self, doc: &Document, node: NodeId, selector: &str) -> Result<bool, String> {
        self.basic.matches(doc, node, selector)
    }

    fn computed_style(&mut self, doc: &Document, node: NodeId) -> Rc<BTreeMap<String, String>> {
        let mut map = (*self.basic.computed_style(doc, node)).clone();
        let styles = self.shared.borrow_mut().base_styles(doc);
        if let Some(cs) = styles.get(node) {
            for (p, v) in cs.iter() {
                map.insert(p.name().to_string(), value_text(v));
            }
            crate::computed::chrome_style(&mut map, cs.font_size());
        }
        Rc::new(map)
    }

    fn computed_property(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        let styles = self.shared.borrow_mut().base_styles(doc);
        if let Some(p) = ve_style::Property::from_name(name)
            && let Some(v) = styles.get(node).and_then(|cs| cs.get(p))
        {
            return Some(value_text(v));
        }
        self.basic.computed_style(doc, node).get(name).cloned()
    }

    fn keyframes(&mut self, doc: &Document) -> Vec<(String, Vec<KeyframeInput>)> {
        self.basic.keyframes(doc)
    }

    fn font_faces(&mut self, doc: &Document) -> Vec<FontFaceDecl> {
        self.basic.font_faces(doc)
    }

    fn bounding_rect(&mut self, doc: &Document, node: NodeId) -> Rect {
        let mut shared = self.shared.borrow_mut();
        let styles = shared.base_styles(doc);
        let r = shared.layout_for(doc, &styles, "").and_then(|t| t.bounding_rect(node)).unwrap_or_default();
        Rect { x: r.x as f64, y: r.y as f64, width: r.w as f64, height: r.h as f64 }
    }

    fn load_font(&mut self, face: &FontFaceDecl) -> Result<(), String> {
        self.basic.load_font(face)?;
        let bytes = std::fs::read(&face.path).map_err(|e| format!("{}: {e}", face.path))?;
        let data = to_sfnt(bytes).ok_or_else(|| format!("{}: not a font", face.path))?;
        let mut weights = face.weight.split_whitespace().filter_map(|w| w.parse::<u16>().ok());
        let (lo, hi) = (weights.next().unwrap_or(400), weights.next());
        let italic = face.style.starts_with("italic") || face.style.starts_with("oblique");
        let _ = &self.base_dir;
        self.shared.borrow_mut().fonts.register(FontFace { family: face.family.clone(), weight_min: lo, weight_max: hi.unwrap_or(lo), italic, data: Arc::new(data) });
        Ok(())
    }

    fn shape_text(&mut self, text: &str, font: &ve_canvas::FontSpec) -> Option<ve_canvas::ShapedText> {
        let mut shared = self.shared.borrow_mut();
        let Shared { lines, fonts, .. } = &mut *shared;
        let line = lines.shape(fonts, text, &font.family, font.size, font.weight, font.italic, font.letter_spacing)?;
        let runs = line
            .runs
            .into_iter()
            .map(|(run, bytes)| ve_canvas::ShapedRun {
                font: bytes,
                index: run.font.index,
                size: run.font_size,
                coords: run.normalized_coords,
                glyphs: run.glyphs.iter().map(|g| (g.id, g.x, g.y)).collect(),
            })
            .collect();
        Some(ve_canvas::ShapedText { runs, width: line.width, ascent: line.ascent, descent: line.descent })
    }

    fn css_animation_nodes(&mut self, doc: &Document) -> Vec<NodeId> {
        self.basic.css_animation_nodes(doc)
    }
}

fn value_text(v: &Value) -> String {
    match v {
        Value::Keyword(s) | Value::Raw(s) => s.clone(),
        Value::Number(n) => format!("{n}"),
        Value::Length(l) => length_text(*l),
        Value::Color(c) => format!("rgba({},{},{},{})", c.r, c.g, c.b, c.a as f32 / 255.0),
        Value::List(items) => {
            let nested = items.iter().any(|i| matches!(i, Value::List(_)));
            let parts: Vec<String> = items.iter().map(value_text).collect();
            parts.join(if nested { ", " } else { " " })
        }
    }
}

fn length_text(l: Length) -> String {
    match l {
        Length::Px(v) => format!("{v}px"),
        Length::Percent(v) => format!("{v}%"),
        Length::Em(v) => format!("{v}em"),
        Length::Rem(v) => format!("{v}rem"),
        Length::Vw(v) => format!("{v}vw"),
        Length::Vh(v) => format!("{v}vh"),
        Length::Auto => "auto".into(),
        Length::Calc { px, pct } => format!("calc({px}px + {pct}%)"),
    }
}
