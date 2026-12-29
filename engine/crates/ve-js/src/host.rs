//! What the JS side asks of the rest of the engine: selectors, computed style, boxes and fonts.
//! `BasicHost` answers from the document alone (the typed cascade of ve-style, no layout); the render crate plugs in the
//! style and layout engines by implementing `PageHost`.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use ve_anim::{AnimatedCustomValue, AnimatedValue, CssAnimationSpec, KeyframeInput, specs_from_style};
use ve_dom::{Document, NodeId};
use ve_style::registered::RegisteredProperty;
use ve_style::typed::{Animated, ComputedStyle, INERT, Longhand, StyleEngine, StyleMap, css::Property};
use ve_style::{FontFaceRule, FontUnits, KeyframesRule, SelectorList, StyleSources, collect_style_sources};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FontFaceDecl {
    pub family: String,
    pub weight: String,
    pub style: String,
    /// The first `url(...)` of `src`, resolved against the page folder; empty when the face has none.
    pub path: String,
}

pub trait PageHost {
    fn query_selector_all(&mut self, doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, String> {
        ve_style::query_selector_all(doc, scope, selector).map_err(|e| e.to_string())
    }

    fn matches(&mut self, doc: &Document, node: NodeId, selector: &str) -> Result<bool, String> {
        SelectorList::parse(selector).and_then(|l| l.matches(doc, node)).map_err(|e| e.to_string())
    }

    /// One computed value as `getComputedStyle` prints it: a longhand, a shorthand or a custom property.
    fn computed_property(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String>;
    /// The names `getComputedStyle` lists for `node`.
    fn computed_names(&mut self, doc: &Document, node: NodeId) -> Vec<String>;
    /// The CSS animations `node`'s computed style asks for.
    fn css_animations(&mut self, doc: &Document, node: NodeId) -> Vec<CssAnimationSpec>;
    /// The value an animation starts from when a keyframe omits it, and the custom properties its `var()` reads: as
    /// `computed_property`, except a transform keeps its function list.
    fn animation_base(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        self.computed_property(doc, node, name)
    }
    /// The computed text of `value` on `node`; `None` when the host has no styles to compute it with.
    fn computed_value(&mut self, _doc: &Document, _node: NodeId, _value: &Property<'static>) -> Option<String> {
        None
    }
    /// The values animations set now: `computed_property` and the rects answer with all of them in force, `animation_base`
    /// with the custom properties only.
    fn animate(&mut self, animated: Animated);
    /// The `@property` rule of a custom property.
    fn registered(&mut self, doc: &Document, name: &str) -> Option<Arc<RegisteredProperty>>;
    /// Every `@keyframes` rule of the document's style sheets.
    fn keyframes(&mut self, doc: &Document) -> Vec<(String, Vec<KeyframeInput>)>;
    fn font_faces(&mut self, doc: &Document) -> Vec<FontFaceDecl>;
    /// Called once with the parsed page, before any script runs.
    fn prepare(&mut self, _doc: &mut Document) {}
    fn bounding_rect(&mut self, doc: &Document, node: NodeId) -> Rect;
    /// `getBoundingClientRect()`: `bounding_rect` through the transforms of the node and its ancestors.
    fn client_rect(&mut self, doc: &Document, node: NodeId) -> Rect {
        self.bounding_rect(doc, node)
    }
    /// The corners of `client_rect` in order around the box, before their bounds are taken; empty for a node with no box.
    fn client_quad(&mut self, doc: &Document, node: NodeId) -> Vec<f64> {
        let r = self.bounding_rect(doc, node);
        vec![r.x, r.y, r.x + r.width, r.y, r.x + r.width, r.y + r.height, r.x, r.y + r.height]
    }
    /// `scrollWidth` and `scrollHeight`, before rounding.
    fn scroll_size(&mut self, doc: &Document, node: NodeId) -> (f64, f64) {
        let r = self.bounding_rect(doc, node);
        (r.width, r.height)
    }
    /// The box on each line of the UTF-16 units `part` of a text node, as `client_rect` places boxes.
    fn text_rects(&mut self, doc: &Document, node: NodeId, _part: (usize, usize)) -> Vec<Rect> {
        vec![self.client_rect(doc, node)]
    }
    /// Called when a face loads. Err names why it failed.
    fn load_font(&mut self, face: &FontFaceDecl) -> Result<(), String>;
    /// `document.fonts.ready` (`family` `None`) or `FontFace.load()` of an `@font-face` face: the loads the page's text
    /// started finish, and the answer is the loaded families in lowercase. `None`: the host lays nothing out.
    fn settle_fonts(&mut self, _doc: &Document, _family: Option<&str>) -> Option<Vec<String>> {
        None
    }
    /// An SVG image whose drawing is HTML in `<foreignObject>`, drawn at its own size. Err names what cannot be drawn.
    fn svg_html_image(&mut self, _svg: &str) -> Result<ve_canvas::Bitmap, String> {
        Err("HTML inside an SVG image (<foreignObject>) needs the engine host".into())
    }
    /// One line of canvas text shaped with the page fonts; `None` when the host has no text engine.
    fn shape_text(&mut self, _text: &str, _font: &ve_canvas::FontSpec) -> Option<ve_canvas::ShapedText> {
        None
    }
    /// Elements that may carry an `animation-name`; the default is every element.
    fn css_animation_nodes(&mut self, doc: &Document) -> Vec<NodeId> {
        doc.descendants(doc.root()).into_iter().filter(|&n| doc.element(n).is_some()).collect()
    }
}

/// The `@keyframes` rules as the animation timeline takes them.
pub fn keyframe_inputs(rules: &[KeyframesRule]) -> Vec<(String, Vec<KeyframeInput>)> {
    rules
        .iter()
        .map(|rule| {
            let mut frames: Vec<KeyframeInput> = Vec::new();
            for block in &rule.frames {
                let mut input = KeyframeInput { offset: Some(f64::from(block.offset)), ..KeyframeInput::default() };
                for d in &block.decls {
                    match d.name.as_str() {
                        "animation-timing-function" => input.easing = Some(d.value.clone()),
                        "animation-composition" => input.composite = Some(d.value.clone()),
                        _ => input.props.push((d.name.clone(), d.value.clone())),
                    }
                }
                frames.push(input);
            }
            frames.sort_by(|a, b| a.offset.partial_cmp(&b.offset).unwrap_or(std::cmp::Ordering::Equal));
            (rule.name.clone(), frames)
        })
        .collect()
}

/// The `@font-face` rules with the file of the first source, resolved against the page folder; a file outside both `root` and the page folder is left out.
pub fn font_decls(faces: &[FontFaceRule], base_dir: &Path, root: &Path) -> Vec<FontFaceDecl> {
    faces
        .iter()
        .map(|f| FontFaceDecl {
            family: f.family.clone(),
            weight: if f.weight_min == f.weight_max { f.weight_min.to_string() } else { format!("{} {}", f.weight_min, f.weight_max) },
            style: if f.italic { "italic" } else { "normal" }.to_string(),
            path: f.sources.first().map(|s| base_dir.join(&s.url).display().to_string()).unwrap_or_else(String::new),
        })
        .filter(|f| [root, base_dir].iter().any(|r| ve_dom::contain::resolve_contained(r, base_dir, &f.path).is_ok()) || !Path::new(&f.path).exists())
        .collect()
}

/// The elements whose computed style names an animation.
pub fn animation_nodes(doc: &Document, styles: &StyleMap) -> Vec<NodeId> {
    doc.flat_descendants(doc.root()).into_iter().filter(|&n| styles.get(n).is_some_and(|s| !s.animation_name().is_empty())).collect()
}

/// `getComputedStyle` text of one property of an element's style.
pub fn style_property(style: &ComputedStyle, name: &str) -> Option<String> {
    let text = style.computed_text(name);
    if text.is_none() && INERT.contains(&name) {
        ve_dom::diag::unsupported(name, "", "a script reads it, and the engine does not keep its value");
    }
    text
}

/// The text an animation reads as the underlying value of `name`.
pub fn style_base(style: &ComputedStyle, name: &str) -> Option<String> {
    match Longhand::from_name(name) {
        Some(l) => Some(style.longhand_text(l)),
        None => style.computed_text(name),
    }
}

pub struct BasicHost {
    base_dir: PathBuf,
    viewport: (f64, f64),
    sources: Vec<String>,
    engine: StyleEngine,
    cache: Option<(u64, Rc<StyleMap>)>,
    animated: Animated,
}

/// The sampled values as the cascade takes them.
pub fn animated_by_node(custom: Vec<AnimatedCustomValue>, values: &[AnimatedValue]) -> Animated {
    let mut out = Animated::default();
    for v in custom {
        out.custom.entry(v.node).or_default().push((v.name, v.value));
    }
    for v in values {
        out.values.entry(v.node).or_default().push(v.value.property().clone());
    }
    out
}

impl BasicHost {
    pub fn new(base_dir: &Path, viewport: (f64, f64)) -> BasicHost {
        BasicHost {
            base_dir: base_dir.to_path_buf(),
            viewport,
            sources: Vec::new(),
            engine: StyleEngine::default(),
            cache: None,
            animated: Animated::default(),
        }
    }

    /// The typed cascade of the document, rebuilt when the style sheets or the document changed.
    fn styles(&mut self, doc: &Document) -> Rc<StyleMap> {
        if let Some((v, map)) = &self.cache
            && *v == doc.version()
        {
            return map.clone();
        }
        let sources = collect_style_sources(doc, &self.base_dir);
        if sources.sheets != self.sources || self.cache.is_none() {
            self.engine = StyleEngine::new(StyleSources { sheets: sources.sheets.clone() });
            self.engine.set_viewport(self.viewport.0 as f32, self.viewport.1 as f32);
            self.sources = sources.sheets;
        }
        let map = Rc::new(self.engine.resolve(doc));
        self.cache = Some((doc.version(), map.clone()));
        map
    }

    fn styles_with(&mut self, doc: &Document, animated: &Animated) -> Rc<StyleMap> {
        let base = self.styles(doc);
        if animated.is_empty() {
            return base;
        }
        let mut map = (*base).clone();
        self.engine.resolve_animated(doc, &mut map, animated, &mut |s| FontUnits::fallback(s.font_size()));
        Rc::new(map)
    }
}

impl PageHost for BasicHost {
    fn prepare(&mut self, doc: &mut Document) {
        StyleEngine::new(collect_style_sources(doc, &self.base_dir)).prepare(doc);
    }

    fn computed_property(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        let animated = self.animated.clone();
        let styles = self.styles_with(doc, &animated);
        style_property(styles.get(node).filter(|_| doc.element(node).is_some())?, name)
    }

    fn computed_names(&mut self, doc: &Document, node: NodeId) -> Vec<String> {
        let styles = self.styles(doc);
        styles.get(node).filter(|_| doc.element(node).is_some()).map_or_else(Vec::new, ComputedStyle::computed_names)
    }

    fn css_animations(&mut self, doc: &Document, node: NodeId) -> Vec<CssAnimationSpec> {
        let styles = self.styles(doc);
        styles.get(node).filter(|_| doc.element(node).is_some()).map_or_else(Vec::new, specs_from_style)
    }

    fn animation_base(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        let custom = Animated { custom: self.animated.custom.clone(), ..Animated::default() };
        let styles = self.styles_with(doc, &custom);
        style_base(styles.get(node).filter(|_| doc.element(node).is_some())?, name)
    }

    fn animate(&mut self, animated: Animated) {
        self.animated = animated;
    }

    fn registered(&mut self, doc: &Document, name: &str) -> Option<Arc<RegisteredProperty>> {
        self.styles(doc);
        self.engine.registered(name)
    }

    fn keyframes(&mut self, doc: &Document) -> Vec<(String, Vec<KeyframeInput>)> {
        self.styles(doc);
        keyframe_inputs(self.engine.keyframes())
    }

    fn font_faces(&mut self, doc: &Document) -> Vec<FontFaceDecl> {
        self.styles(doc);
        font_decls(self.engine.font_faces(), &self.base_dir, &self.base_dir)
    }

    fn bounding_rect(&mut self, doc: &Document, node: NodeId) -> Rect {
        match doc.tag(node) {
            Some("html" | "body") => Rect { x: 0.0, y: 0.0, width: self.viewport.0, height: self.viewport.1 },
            _ => Rect::default(),
        }
    }

    fn css_animation_nodes(&mut self, doc: &Document) -> Vec<NodeId> {
        let styles = self.styles(doc);
        animation_nodes(doc, &styles)
    }

    fn load_font(&mut self, face: &FontFaceDecl) -> Result<(), String> {
        if face.path.is_empty() || Path::new(&face.path).is_file() { Ok(()) } else { Err(format!("font file not found: {}", face.path)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host_and_doc(html: &str) -> (BasicHost, Document) {
        (BasicHost::new(Path::new("."), (1920.0, 1080.0)), Document::parse(html))
    }

    fn computed(h: &mut BasicHost, d: &Document, n: NodeId, name: &str) -> String {
        h.computed_property(d, n, name).unwrap()
    }

    #[test]
    fn cascade_specificity_inheritance_and_vars() {
        let (mut h, d) = host_and_doc(
            "<style>:root{--beat-2:1.5s;--vw:1920px} div{color:red} #a{color:blue} .b{color:green!important;opacity:.5} @media print{div{color:pink}}\
             .c{width:calc(var(--vw) * 0.5)} @keyframes in{from{opacity:0}to{opacity:1}} @font-face{font-family:\"Hanken\";src:url(\"x/h.woff2\") format(\"woff2\");font-weight:100 900}</style>\
             <div id=a class=b style='color:black'><span class=c>x</span></div>",
        );
        let a = d.get_element_by_id("a").unwrap();
        assert_eq!(computed(&mut h, &d, a, "color"), "rgb(0, 128, 0)");
        assert_eq!(computed(&mut h, &d, a, "opacity"), "0.5");
        let span = d.children(a)[0];
        assert_eq!(computed(&mut h, &d, span, "color"), "rgb(0, 128, 0)");
        assert_eq!(computed(&mut h, &d, span, "width"), "960px");
        assert_eq!(computed(&mut h, &d, d.document_element().unwrap(), "--beat-2"), "1.5s");
        let kf = h.keyframes(&d);
        assert_eq!(kf[0].0, "in");
        assert_eq!(kf[0].1.len(), 2);
        let f = h.font_faces(&d);
        assert_eq!(f[0].family, "Hanken");
        assert!(f[0].path.ends_with("x/h.woff2"));
        assert_eq!(f[0].weight, "100 900");
    }

    #[test]
    fn animation_shorthand_becomes_longhands() {
        let (mut h, d) = host_and_doc("<style>.m{animation: in .8s linear both}</style><p class=m>x</p>");
        let p = d.query_first("p");
        assert_eq!(computed(&mut h, &d, p, "animation-name"), "in");
        assert_eq!(computed(&mut h, &d, p, "animation-duration"), "0.8s");
        assert_eq!(computed(&mut h, &d, p, "animation-fill-mode"), "both");
        assert_eq!(h.css_animation_nodes(&d), vec![p]);
    }

    #[test]
    fn style_changes_invalidate_the_cache() {
        let (mut h, mut d) = host_and_doc("<p style='opacity:.2'>x</p>");
        let p = d.query_first("p");
        assert_eq!(computed(&mut h, &d, p, "opacity"), "0.2");
        d.set_attribute(p, "style", "opacity:.7");
        assert_eq!(computed(&mut h, &d, p, "opacity"), "0.7");
    }

    #[test]
    fn selectors_come_from_the_style_crate() {
        let (mut h, d) = host_and_doc("<div id=a class='x y'><p>1</p><p>2</p></div>");
        assert_eq!(h.query_selector_all(&d, d.root(), ".x > p:nth-child(2)").unwrap().len(), 1);
        let a = d.get_element_by_id("a").unwrap();
        assert!(h.matches(&d, a, "div.y").unwrap());
        assert!(h.query_selector_all(&d, d.root(), "a[").is_err());
    }

    trait QueryFirst {
        fn query_first(&self, tag: &str) -> NodeId;
    }
    impl QueryFirst for Document {
        fn query_first(&self, tag: &str) -> NodeId {
            self.descendants(self.root()).into_iter().find(|&n| self.tag(n) == Some(tag)).unwrap()
        }
    }
}
