//! The page host the JS side calls: computed styles and boxes from the real style and layout engines.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ve_anim::{AnimValue, CssAnimationSpec, KeyframeInput, specs_from_style};
use ve_dom::{Document, NodeId};
use ve_js::{FontFaceDecl, PageHost, Rect, animation_nodes, font_decls, keyframe_inputs, style_base, style_property};
use ve_layout::{FontFace, FontRegistry, LayoutTree, LineShaper, TaffyLayout, Viewport, load_font_registry, to_sfnt};
use ve_paint::{DisplayList, ImageCache, RasterImage, build_display_list_with_files};
use ve_style::registered::RegisteredProperty;
use ve_style::typed::{self, Consumer, Longhand};

#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    pub js: Duration,
    pub style: Duration,
    pub layout: Duration,
    pub paint: Duration,
    pub gpu: Duration,
    /// The part of `gpu` that svg filters took on the CPU.
    pub filter: Duration,
    /// The part of `js` that one worker does at a time (WebGL).
    pub webgl: Duration,
    pub readback: Duration,
}

/// Properties whose animated value moves no box: a frame that animates only these reuses the layout of the document.
fn paint_only(name: &str) -> bool {
    matches!(
        name,
        "opacity"
            | "transform"
            | "translate"
            | "rotate"
            | "scale"
            | "transform-origin"
            | "filter"
            | "color"
            | "background-color"
            | "background"
            | "background-image"
            | "box-shadow"
            | "clip-path"
            | "mix-blend-mode"
            | "border-radius"
            | "visibility"
            | "fill"
            | "stroke"
            | "stroke-width"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "isolation"
            | "fill-opacity"
            | "fill-rule"
            | "stroke-opacity"
            | "stroke-miterlimit"
            | "stop-color"
            | "stop-opacity"
    )
}

fn record_unsupported(found: impl Iterator<Item = typed::Unsupported>) {
    for u in found {
        let unread_rule = u.property.is_empty();
        if unread_rule
            || u.property == "transform"
            || Longhand::from_name(&u.property).is_some_and(|l| matches!(l.consumer(), Consumer::Layout | Consumer::Text))
        {
            ve_dom::diag::record(u);
        }
    }
}

/// The document layout that script rect reads ask for and the animated layout of the frame live side by side.
const LAYOUT_SLOTS: usize = 2;

/// The styles of the document with animated values in force.
struct AnimatedStyles {
    /// The styles of the document these were made from.
    base: Rc<typed::StyleMap>,
    now: Rc<typed::StyleMap>,
    /// The nodes whose style is not the one in `base`.
    touched: Vec<NodeId>,
    /// The values that move a box, as `layout_for` takes them.
    signature: String,
    changed: Vec<(NodeId, String)>,
}

/// State of one page that the host and the renderer both read. One per worker thread.
pub struct Shared {
    style: typed::StyleEngine,
    fonts: FontRegistry,
    layout: TaffyLayout,
    lines: LineShaper,
    viewport: (u32, u32),
    /// Frame pixels per page pixel: text baselines snap to this grid, as Chrome's do at its device scale factor.
    device_scale: f32,
    files: Arc<ImageCache>,
    styles: Option<(u64, Rc<typed::StyleMap>)>,
    /// The values animations set now, the styles made with all of them, and those made with the custom properties only.
    values: typed::Animated,
    animated: Option<Rc<AnimatedStyles>>,
    custom: Option<Rc<AnimatedStyles>>,
    /// The styles of the last seek. The next one copies back only the nodes that seek changed.
    spare: Option<Rc<AnimatedStyles>>,
    /// The sheets `style` was built from, and the document version they were last compared at.
    sheets: Option<(u64, Vec<String>)>,
    trees: Vec<(String, Rc<LayoutTree>)>,
    svg_shapes: ve_paint::SvgShapes,
    /// The page folder and the root: where an iframe document's files and fonts load from.
    dirs: (PathBuf, PathBuf),
    /// The last drawn iframe documents, by the hash of their HTML and size.
    frames: Vec<(u64, Arc<RasterImage>)>,
    /// Each `@font-face` family (lowercase) and how far Chrome would have loaded its file.
    web_fonts: std::collections::BTreeMap<String, WebFont>,
    /// While the page loads, text measured before its web font is in measures the fallback.
    loading_lazily: bool,
    pub timings: Timings,
}

pub type SharedRef = Rc<RefCell<Shared>>;

/// Chrome reads an `@font-face` file only once laid out text asks for its family, and lays that text out with the
/// next family of the list until the file is in: a script that measures text before then measures the fallback.
#[derive(Clone, Copy, PartialEq, Debug)]
enum WebFont {
    Unrequested,
    Loading,
    Loaded,
}

impl Shared {
    pub fn new(style: typed::StyleEngine, fonts: FontRegistry, viewport: (u32, u32), files: Arc<ImageCache>) -> SharedRef {
        let mut layout = TaffyLayout::new();
        layout.set_images(files.clone());
        let web_fonts = style.font_faces().iter().map(|f| (f.family.to_ascii_lowercase(), WebFont::Unrequested)).collect();
        Rc::new(RefCell::new(Shared {
            web_fonts,
            loading_lazily: true,
            style,
            fonts,
            layout,
            lines: LineShaper::new(),
            viewport,
            device_scale: 1.0,
            files,
            styles: None,
            values: Default::default(),
            animated: None,
            custom: None,
            spare: None,
            sheets: None,
            trees: Vec::new(),
            svg_shapes: Default::default(),
            dirs: Default::default(),
            frames: Vec::new(),
            timings: Timings::default(),
        }))
    }

    pub fn set_device_scale(&mut self, scale: f32) {
        self.device_scale = scale;
        self.trees.clear();
    }

    /// Rebuilds the cascade when a script added, removed or rewrote a style sheet, and loads the faces it added.
    fn follow_sheets(&mut self, doc: &Document) {
        if self.sheets.as_ref().is_some_and(|(v, _)| *v == doc.version()) {
            return;
        }
        let signature = ve_style::sheet_signature(doc);
        let Some((_, last)) = self.sheets.replace((doc.version(), signature.clone())) else { return };
        if last == signature {
            return;
        }
        let (base, root) = self.dirs.clone();
        let mut style = typed::StyleEngine::new(ve_style::collect_style_sources(doc, &base));
        style.set_viewport(self.viewport.0 as f32, self.viewport.1 as f32);
        if let Some(added) = style.font_faces().strip_prefix(self.style.font_faces()) {
            let (faces, missing) = load_font_registry(added, &base, &root);
            faces.faces().iter().for_each(|f| self.fonts.register(f.clone()));
            missing.into_iter().for_each(ve_dom::diag::problem);
            for f in added {
                self.web_fonts.entry(f.family.to_ascii_lowercase()).or_insert(WebFont::Unrequested);
            }
        } else {
            let reason = "a script removed or changed an @font-face rule".to_string();
            ve_dom::diag::record(typed::Unsupported { element: "style".into(), property: "@font-face".into(), value: String::new(), reason, warning: false });
        }
        self.style = style;
        self.styles = None;
        self.trees.clear();
    }

    /// The typed cascade of the document. What layout and text cannot hold, and a transform paint cannot draw, is recorded as unsupported.
    fn base_styles(&mut self, doc: &Document) -> Rc<typed::StyleMap> {
        self.follow_sheets(doc);
        // `ch` and `ex` are read from the fonts in hand, so those are settled before the styles are handed out.
        if self.layout.hold_families(self.held_families()) {
            self.styles = None;
        }
        if let Some((v, s)) = &self.styles
            && *v == doc.version()
        {
            return s.clone();
        }
        let t = Instant::now();
        let (layout, fonts) = (&mut self.layout, &self.fonts);
        let mut map = self.style.resolve_with(doc, &mut |s| layout.font_units(fonts, s));
        for (iframe, document) in doc.frame_documents() {
            if crate::connected(doc, iframe) {
                let framed = typed::StyleEngine::new(ve_style::collect_style_sources_in(doc, document, &self.dirs.0));
                framed.resolve_document(doc, &mut map, document, &mut |s| ve_style::FontUnits::fallback(s.font_size()));
                record_unsupported(framed.unsupported().iter().cloned());
            }
        }
        record_unsupported(self.style.unsupported().iter().cloned().chain(map.unsupported()));
        self.timings.style += t.elapsed();
        self.request_web_fonts(doc, &map);
        if self.layout.hold_families(self.held_families()) {
            return self.base_styles(doc);
        }
        let s = Rc::new(map);
        self.styles = Some((doc.version(), s.clone()));
        s
    }

    /// `base_styles` with every animated value in force; `None` when nothing animates.
    fn animated_styles(&mut self, doc: &Document) -> Option<Rc<AnimatedStyles>> {
        if self.values.values.is_empty() && self.values.targets.is_empty() {
            return self.custom_styles(doc);
        }
        let base = self.base_styles(doc);
        if self.animated.as_ref().is_none_or(|a| !Rc::ptr_eq(&a.base, &base)) {
            let map = self.recycled(&base);
            let values = std::mem::take(&mut self.values);
            self.animated = Some(Rc::new(self.animate(doc, base, map, &values)));
            self.values = values;
        }
        self.animated.clone()
    }

    /// `base_styles` with the animated custom properties in force; `None` when nothing animates one.
    fn custom_styles(&mut self, doc: &Document) -> Option<Rc<AnimatedStyles>> {
        if self.values.custom.is_empty() {
            return None;
        }
        let base = self.base_styles(doc);
        if self.custom.as_ref().is_none_or(|a| !Rc::ptr_eq(&a.base, &base)) {
            let values = typed::Animated { custom: self.values.custom.clone(), ..Default::default() };
            let map = (*base).clone();
            self.custom = Some(Rc::new(self.animate(doc, base, map, &values)));
        }
        self.custom.clone()
    }

    /// A copy of `base`: the map of the last seek with its changes undone when it came from the same styles.
    fn recycled(&mut self, base: &Rc<typed::StyleMap>) -> typed::StyleMap {
        let last = self.spare.take().filter(|s| Rc::ptr_eq(&s.base, base)).and_then(|s| Rc::try_unwrap(s).ok());
        let Some((mut map, touched)) = last.and_then(|l| Rc::try_unwrap(l.now).ok().map(|m| (m, l.touched))) else { return (**base).clone() };
        for n in touched {
            map.copy_from(base, n);
        }
        map
    }

    fn animate(&mut self, doc: &Document, base: Rc<typed::StyleMap>, mut map: typed::StyleMap, animated: &typed::Animated) -> AnimatedStyles {
        for &n in animated.custom.keys().chain(animated.values.keys()).filter(|&&n| in_frame(doc, n)) {
            ve_dom::diag::unsupported("animate", doc.tag(n).unwrap_or(""), "an animation of an element inside an iframe");
        }
        let t = Instant::now();
        let (layout, fonts) = (&mut self.layout, &self.fonts);
        let mut touched = self.style.resolve_animated(doc, &mut map, animated, &mut |s| layout.font_units(fonts, s));
        if !touched.is_empty() {
            record_unsupported(map.unsupported().into_iter());
        }
        let (mut signature, mut changed) = (String::new(), Vec::new());
        for &n in &touched {
            let (Some(was), Some(now)) = (base.get(n), map.get(n)) else { continue };
            for l in now.differing(was).into_iter().filter(|l| !paint_only(l.name())) {
                signature.push_str(&format!("{n:?}:{}:{};", l.name(), now.longhand_text(l)));
                changed.push((n, l.name().to_string()));
            }
        }
        for (&n, values) in &animated.values {
            for v in values {
                let id = v.property_id();
                if !paint_only(id.name()) {
                    signature.push_str(&format!("{n:?}:{}:{};", id.name(), AnimValue::new(v.clone()).css()));
                    changed.push((n, id.name().to_string()));
                }
            }
            touched.push(n);
        }
        for (&n, properties) in &animated.targets {
            if let Some(cs) = map.get_mut(n) {
                cs.animated.clone_from(properties);
            }
            let holds = |m: &typed::StyleMap| m.get(n).map(|s| s.contexts()).map(|c| (c.holds_absolute, c.holds_fixed));
            if holds(&map) != holds(&base) {
                signature.push_str(&format!("{n:?}:holds;"));
                changed.push((n, "contain".to_string()));
            }
            touched.push(n);
        }
        self.timings.style += t.elapsed();
        AnimatedStyles { base, now: Rc::new(map), touched, signature, changed }
    }

    fn held_families(&self) -> std::collections::HashSet<String> {
        self.web_fonts.iter().filter(|(_, s)| **s != WebFont::Loaded).map(|(f, _)| f.clone()).collect()
    }

    /// `changed`: the properties whose value in `styles` differs from the computed style of the document, by node.
    fn layout_for(&mut self, doc: &Document, styles: &typed::StyleMap, signature: &str, changed: &[(NodeId, String)]) -> Option<Rc<LayoutTree>> {
        self.request_web_fonts(doc, styles);
        let held = self.held_families();
        let key = format!("{}|{}|{}|{}", doc.version(), self.fonts.faces().len(), held.len(), signature);
        if self.layout.hold_families(held) {
            self.styles = None;
        }
        if let Some((_, t)) = self.trees.iter().find(|(k, _)| *k == key) {
            return Some(t.clone());
        }
        let t = Instant::now();
        let viewport = Viewport { width: self.viewport.0 as f32, height: self.viewport.1 as f32, scale: self.device_scale };
        let laid = self.layout.layout_changed(doc, styles, &self.fonts, viewport, changed);
        let tree = Rc::new(laid.map_err(|e| ve_dom::diag::problem(e.to_string())).ok()?);
        self.timings.layout += t.elapsed();
        if self.trees.len() == LAYOUT_SLOTS {
            self.trees.remove(0);
        }
        self.trees.push((key, tree.clone()));
        Some(tree)
    }

    /// The display list of the document with the animated values in force, and the layout it came from.
    pub fn list(&mut self, doc: &Document, images: &std::collections::HashMap<NodeId, Arc<RasterImage>>) -> Option<(DisplayList, Rc<LayoutTree>)> {
        let base = self.base_styles(doc);
        self.settle_web_fonts(doc, &base, None);
        if let Some(a) = self.animated_styles(doc) {
            self.settle_web_fonts(doc, &a.now, None);
        }
        match self.animated_styles(doc) {
            Some(a) => self.list_with(doc, &a.now, &a.signature, &a.changed, images),
            None => {
                let base = self.base_styles(doc);
                self.list_with(doc, &base, "", &[], images)
            }
        }
    }

    /// The styles of the current time and the layout they make.
    fn now(&mut self, doc: &Document) -> (Rc<typed::StyleMap>, Option<Rc<LayoutTree>>) {
        match self.animated_styles(doc) {
            Some(a) => (a.now.clone(), self.layout_for(doc, &a.now, &a.signature, &a.changed)),
            None => {
                let base = self.base_styles(doc);
                let tree = self.layout_for(doc, &base, "", &[]);
                (base, tree)
            }
        }
    }

    /// The corners of a box, or of a shape inside an inline `<svg>`, on the page.
    fn client_quad(&mut self, doc: &Document, node: NodeId) -> Option<ve_paint::Quad> {
        let (styles, tree) = self.now(doc);
        let tree = tree?;
        ve_paint::client_quad(&tree, &styles, node).or_else(|| self.svg_shapes.client_quad(&tree, &styles, doc, &self.files, node))
    }

    fn list_with(
        &mut self,
        doc: &Document,
        styles: &typed::StyleMap,
        signature: &str,
        changed: &[(NodeId, String)],
        images: &std::collections::HashMap<NodeId, Arc<RasterImage>>,
    ) -> Option<(DisplayList, Rc<LayoutTree>)> {
        let tree = self.layout_for(doc, styles, signature, changed)?;
        let t = Instant::now();
        let frames = self.frame_images(doc, &tree);
        let with_frames;
        let images = if frames.is_empty() {
            images
        } else {
            with_frames = images.iter().map(|(k, v)| (*k, v.clone())).chain(frames).collect();
            &with_frames
        };
        let list = build_display_list_with_files(doc, &tree, styles, self.viewport.0, self.viewport.1, images, self.files.clone(), self.device_scale)
            .without_empty_layers();
        self.timings.paint += t.elapsed();
        Some((list, tree))
    }
}

impl Shared {
    /// Marks the `@font-face` families that text in the page asks for (first in its list, up to a family that is not a
    /// web font) as loading. Text in a `display: none` subtree asks for nothing.
    fn request_web_fonts(&mut self, doc: &Document, styles: &typed::StyleMap) {
        if !self.web_fonts.values().any(|s| *s == WebFont::Unrequested) {
            return;
        }
        let mut stack: Vec<NodeId> = doc.document_element().into_iter().collect();
        while let Some(n) = stack.pop() {
            let Some(cs) = styles.get(n) else { continue };
            if doc.element(n).is_none() || cs.display() == typed::Display::None {
                continue;
            }
            let generated = doc.is_pseudo(n) && cs.content().text().is_some_and(|t| !t.trim().is_empty());
            let has_text = generated || doc.children(n).iter().any(|&c| matches!(&doc.node(c).kind, ve_dom::NodeKind::Text(t) if !t.trim().is_empty()));
            if has_text {
                for family in cs.font_family() {
                    match self.web_fonts.get_mut(&family.to_ascii_lowercase()) {
                        Some(state) => {
                            if *state == WebFont::Unrequested {
                                *state = if self.loading_lazily { WebFont::Loading } else { WebFont::Loaded };
                            }
                        }
                        None => break,
                    }
                }
            }
            stack.extend(doc.flat_children(n));
        }
    }

    /// The loads started so far finish (or `family` loads now, as `FontFace.load()` asks); returns the loaded families.
    fn settle_web_fonts(&mut self, doc: &Document, styles: &typed::StyleMap, family: Option<&str>) -> Vec<String> {
        self.request_web_fonts(doc, styles);
        for (name, state) in self.web_fonts.iter_mut() {
            if family.map_or(*state == WebFont::Loading, |f| f.eq_ignore_ascii_case(name)) {
                *state = WebFont::Loaded;
            }
        }
        self.web_fonts.iter().filter(|(_, s)| **s == WebFont::Loaded).map(|(f, _)| f.clone()).collect()
    }

    /// The page has loaded: the font loads it started finish, as the capture waits for them before the first seek. From
    /// here a family loads the moment text asks for it, so a frame does not depend on the frames drawn before it.
    pub fn end_page_load(&mut self) {
        self.loading_lazily = false;
        for state in self.web_fonts.values_mut().filter(|s| **s == WebFont::Loading) {
            *state = WebFont::Loaded;
        }
    }

    pub fn set_dirs(&mut self, base_dir: PathBuf, root: PathBuf) {
        self.dirs = (base_dir, root);
    }

    /// Each laid out iframe's document drawn at its content box size in device pixels: a replaced element, as a canvas is.
    fn frame_images(&mut self, doc: &Document, tree: &LayoutTree) -> Vec<(NodeId, Arc<RasterImage>)> {
        let mut out = Vec::new();
        for (iframe, document) in doc.frame_documents() {
            let Some(b) = tree.box_of(iframe).map(|b| tree.get(b)) else { continue };
            let (bd, pd) = (b.border, b.padding);
            let size = (b.rect.w - bd.left - bd.right - pd.left - pd.right, b.rect.h - bd.top - bd.bottom - pd.top - pd.bottom);
            if size.0 <= 0.0 || size.1 <= 0.0 {
                continue;
            }
            let mut html = String::from("<!DOCTYPE html>");
            ve_js::serialize_html(doc, document, &mut html);
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&(&html, size.0.to_bits(), size.1.to_bits(), self.device_scale.to_bits()), &mut hasher);
            let key = std::hash::Hasher::finish(&hasher);
            if let Some((_, image)) = self.frames.iter().find(|(k, _)| *k == key) {
                out.push((iframe, image.clone()));
                continue;
            }
            match crate::snapshot::render_document(&Document::parse(&html), &self.dirs.0, &self.dirs.1, size, self.device_scale) {
                Ok(p) => {
                    let image = Arc::new(RasterImage { width: p.width, height: p.height, serial: key, rgba: p.rgba });
                    if self.frames.len() == FRAMES_KEPT {
                        self.frames.remove(0);
                    }
                    self.frames.push((key, image.clone()));
                    out.push((iframe, image));
                }
                Err(e) => ve_dom::diag::problem(format!("an <iframe> document cannot be drawn: {e}")),
            }
        }
        out
    }
}

const FRAMES_KEPT: usize = 4;

pub struct EngineHost {
    shared: SharedRef,
    base_dir: PathBuf,
    /// The folder fonts may load from (`--root`, else `$VAWE_ROOT`, else the page folder).
    root: PathBuf,
    viewport: (f64, f64),
}

impl EngineHost {
    pub fn new(base_dir: PathBuf, root: PathBuf, viewport: (u32, u32), shared: SharedRef) -> EngineHost {
        EngineHost { shared, base_dir, root, viewport: (viewport.0 as f64, viewport.1 as f64) }
    }

    fn with_style<R>(&self, doc: &Document, node: NodeId, f: impl FnOnce(&ve_style::typed::ComputedStyle) -> R) -> Option<R> {
        doc.element(node)?;
        let styles = self.shared.borrow_mut().base_styles(doc);
        styles.get(node).map(f)
    }
}

impl PageHost for EngineHost {
    fn prepare(&mut self, doc: &mut Document) {
        let mut shared = self.shared.borrow_mut();
        shared.follow_sheets(doc);
        shared.style.prepare(doc);
    }

    fn computed_property(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        doc.element(node)?;
        let mut shared = self.shared.borrow_mut();
        let styles = shared.animated_styles(doc).map_or_else(|| shared.base_styles(doc), |a| a.now.clone());
        let text = style_property(styles.get(node)?, name)?;
        let needs_box = match name {
            "transform" => !text.starts_with("matrix(") && text != "none",
            "transform-origin" | "perspective-origin" => text.contains('%'),
            _ => false,
        };
        let tree = needs_box.then(|| shared.now(doc).1).flatten();
        Some(tree.and_then(|t| ve_paint::resolved_text(&t, &styles, node, name)).unwrap_or(text))
    }

    #[allow(clippy::disallowed_methods, reason = "a node with no box has no style to list")]
    fn computed_names(&mut self, doc: &Document, node: NodeId) -> Vec<String> {
        self.with_style(doc, node, |s| s.computed_names()).unwrap_or_default()
    }

    #[allow(clippy::disallowed_methods, reason = "a node with no box has no style to list")]
    fn css_animations(&mut self, doc: &Document, node: NodeId) -> Vec<CssAnimationSpec> {
        self.with_style(doc, node, specs_from_style).unwrap_or_default()
    }

    fn animation_base(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        doc.element(node)?;
        let mut shared = self.shared.borrow_mut();
        let styles = shared.custom_styles(doc).map_or_else(|| shared.base_styles(doc), |a| a.now.clone());
        style_base(styles.get(node)?, name)
    }

    fn computed_value(&mut self, doc: &Document, node: NodeId, value: &typed::css::Property<'static>) -> Option<String> {
        doc.element(node)?;
        let mut shared = self.shared.borrow_mut();
        let styles = shared.custom_styles(doc).map_or_else(|| shared.base_styles(doc), |a| a.now.clone());
        let mut style = styles.get(node)?.clone();
        shared.style.apply_property(&mut style, value).ok()?;
        style_base(&style, value.property_id().name())
    }

    fn animate(&mut self, animated: typed::Animated) {
        let mut shared = self.shared.borrow_mut();
        if animated.custom != shared.values.custom {
            shared.custom = None;
        }
        shared.values = animated;
        shared.spare = shared.animated.take().or_else(|| shared.spare.take());
    }

    fn registered(&mut self, doc: &Document, name: &str) -> Option<Arc<RegisteredProperty>> {
        let mut shared = self.shared.borrow_mut();
        shared.follow_sheets(doc);
        shared.style.registered(name)
    }

    fn keyframes(&mut self, doc: &Document) -> Vec<(String, Vec<KeyframeInput>)> {
        self.shared.borrow_mut().follow_sheets(doc);
        keyframe_inputs(self.shared.borrow().style.keyframes())
    }

    fn font_faces(&mut self, _doc: &Document) -> Vec<FontFaceDecl> {
        font_decls(self.shared.borrow().style.font_faces(), &self.base_dir, &self.root)
    }

    fn bounding_rect(&mut self, doc: &Document, node: NodeId) -> Rect {
        let tree = self.shared.borrow_mut().now(doc).1;
        match tree.and_then(|t| t.bounding_rect(node)) {
            Some(r) => Rect { x: r.x as f64, y: r.y as f64, width: r.w as f64, height: r.h as f64 },
            None if matches!(doc.tag(node), Some("html" | "body")) => Rect { x: 0.0, y: 0.0, width: self.viewport.0, height: self.viewport.1 },
            None => Rect::default(),
        }
    }

    fn client_rect(&mut self, doc: &Document, node: NodeId) -> Rect {
        let quad = self.shared.borrow_mut().client_quad(doc, node);
        match quad.map(ve_paint::bounds) {
            Some(r) => Rect { x: r.x as f64, y: r.y as f64, width: r.w as f64, height: r.h as f64 },
            None => self.bounding_rect(doc, node),
        }
    }

    fn client_quad(&mut self, doc: &Document, node: NodeId) -> Vec<f64> {
        self.shared.borrow_mut().client_quad(doc, node).map_or_else(Vec::new, |q| q.iter().flat_map(|&(x, y)| [x, y]).collect())
    }

    fn scroll_size(&mut self, doc: &Document, node: NodeId) -> (f64, f64) {
        let (styles, tree) = self.shared.borrow_mut().now(doc);
        tree.and_then(|t| ve_paint::scroll_size(&t, &styles, node)).map_or((0.0, 0.0), |(w, h)| (w.into(), h.into()))
    }

    fn text_rects(&mut self, doc: &Document, node: NodeId, part: (usize, usize)) -> Vec<Rect> {
        let (styles, tree) = self.shared.borrow_mut().now(doc);
        let (Some(tree), ve_dom::NodeKind::Text(source)) = (tree, &doc.node(node).kind) else { return Vec::new() };
        let rects = ve_paint::client_text_rects(&tree, &styles, node, source, part);
        rects.iter().map(|r| Rect { x: r.x as f64, y: r.y as f64, width: r.w as f64, height: r.h as f64 }).collect()
    }

    fn settle_fonts(&mut self, doc: &Document, family: Option<&str>) -> Option<Vec<String>> {
        let mut shared = self.shared.borrow_mut();
        let styles = shared.base_styles(doc);
        Some(shared.settle_web_fonts(doc, &styles, family))
    }

    fn svg_html_image(&mut self, svg: &str) -> Result<ve_canvas::Bitmap, String> {
        let p = crate::snapshot::render_svg_with_html(svg, &self.base_dir, &self.root)?;
        ve_canvas::bitmap_from_premultiplied(p.width, p.height, p.rgba).ok_or_else(|| "the image is too large to draw".to_string())
    }

    fn load_font(&mut self, face: &FontFaceDecl) -> Result<(), String> {
        if !face.path.is_empty() && !std::path::Path::new(&face.path).is_file() {
            return Err(format!("font file not found: {}", face.path));
        }
        let bytes = std::fs::read(&face.path).map_err(|e| format!("{}: {e}", face.path))?;
        let data = to_sfnt(bytes).ok_or_else(|| format!("{}: not a font", face.path))?;
        let mut weights = face.weight.split_whitespace().filter_map(|w| w.parse::<u16>().ok());
        let (lo, hi) = (weights.next().unwrap_or(400), weights.next());
        let italic = face.style.starts_with("italic") || face.style.starts_with("oblique");
        self.shared.borrow_mut().fonts.register(FontFace {
            family: face.family.clone(),
            weight_min: lo,
            weight_max: hi.unwrap_or(lo),
            italic,
            stretch: None,
            data: Arc::new(data),
        });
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
        let styles = self.shared.borrow_mut().base_styles(doc);
        animation_nodes(doc, &styles)
    }
}

fn in_frame(doc: &Document, node: NodeId) -> bool {
    let top = std::iter::successors(Some(node), |&n| doc.parent(n)).last();
    doc.frame_documents().any(|(_, d)| Some(d) == top)
}
