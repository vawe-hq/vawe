//! What the JS side asks of the rest of the engine: selectors, computed style, boxes and fonts.
//! `BasicHost` answers from the document alone (a small cascade, no layout); the cli plugs in the style and layout crates by
//! implementing `PageHost`.

use crate::selector::{self, SelectorList};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use ve_anim::{KeyframeInput, expand_animation_shorthand, parse_declarations, parse_keyframes_body, substitute_vars};
use ve_dom::{Document, NodeId};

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
    fn query_selector_all(&mut self, doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, String>;
    fn matches(&mut self, doc: &Document, node: NodeId, selector: &str) -> Result<bool, String>;
    /// Computed (not animated) values by property name; custom properties included.
    fn computed_style(&mut self, doc: &Document, node: NodeId) -> Rc<BTreeMap<String, String>>;
    /// One computed value; hosts override it to skip building the whole map.
    fn computed_property(&mut self, doc: &Document, node: NodeId, name: &str) -> Option<String> {
        self.computed_style(doc, node).get(name).cloned()
    }
    /// Every `@keyframes` rule of the document's style sheets.
    fn keyframes(&mut self, doc: &Document) -> Vec<(String, Vec<KeyframeInput>)>;
    fn font_faces(&mut self, doc: &Document) -> Vec<FontFaceDecl>;
    fn bounding_rect(&mut self, doc: &Document, node: NodeId) -> Rect;
    /// Called when a face loads. Err names why it failed.
    fn load_font(&mut self, face: &FontFaceDecl) -> Result<(), String>;
    /// One line of canvas text shaped with the page fonts; `None` when the host has no text engine.
    fn shape_text(&mut self, _text: &str, _font: &ve_canvas::FontSpec) -> Option<ve_canvas::ShapedText> {
        None
    }
    /// Elements that may carry an `animation-name`; the default is every element.
    fn css_animation_nodes(&mut self, doc: &Document) -> Vec<NodeId> {
        doc.descendants(doc.root()).into_iter().filter(|&n| doc.element(n).is_some()).collect()
    }
}

/// Sheet rules: one selector list, its declarations.
struct Rule {
    selectors: SelectorList,
    decls: Vec<(String, String, bool)>,
}

#[derive(Default)]
struct Sheets {
    rules: Vec<Rule>,
    keyframes: Vec<(String, Vec<KeyframeInput>)>,
    fonts: Vec<FontFaceDecl>,
}

pub struct BasicHost {
    base_dir: PathBuf,
    viewport: (f64, f64),
    sheets_key: String,
    sheets: Sheets,
    cache_version: u64,
    cache: HashMap<NodeId, Rc<BTreeMap<String, String>>>,
}

const INHERITED: &[&str] = &[
    "color",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "font-variant-numeric",
    "letter-spacing",
    "line-height",
    "text-align",
    "text-transform",
    "visibility",
    "white-space",
    "cursor",
    "fill",
    "stroke",
    "stroke-width",
    "stroke-linecap",
    "stroke-linejoin",
    "pointer-events",
];

impl BasicHost {
    pub fn new(base_dir: &Path, viewport: (f64, f64)) -> BasicHost {
        BasicHost { base_dir: base_dir.to_path_buf(), viewport, sheets_key: String::from("\u{0}"), sheets: Sheets::default(), cache_version: u64::MAX, cache: HashMap::new() }
    }

    fn refresh(&mut self, doc: &Document) {
        let mut texts = String::new();
        let mut inputs: Vec<String> = Vec::new();
        for n in doc.descendants(doc.root()) {
            match doc.tag(n) {
                Some("style") => {
                    let t = doc.text_content(n);
                    texts.push_str(&t);
                    texts.push('\u{1}');
                    inputs.push(t);
                }
                Some("link") if doc.get_attribute(n, "rel").is_some_and(|r| r.eq_ignore_ascii_case("stylesheet")) => {
                    if let Some(href) = doc.get_attribute(n, "href") {
                        let path = ve_dom::contain::resolve_contained(&self.base_dir, &self.base_dir, href).unwrap_or_default();
                        let t = std::fs::read_to_string(&path).unwrap_or_default();
                        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
                        texts.push_str(&format!("{}\u{2}{}\u{1}", dir.display(), t));
                        inputs.push(format!("\u{2}{}\u{2}{}", dir.display(), t));
                    }
                }
                _ => {}
            }
        }
        if texts != self.sheets_key {
            let mut sheets = Sheets::default();
            for t in &inputs {
                match t.strip_prefix('\u{2}').and_then(|r| r.split_once('\u{2}')) {
                    Some((dir, css)) => parse_sheet(css, Path::new(dir), &mut sheets),
                    None => parse_sheet(t, &self.base_dir, &mut sheets),
                }
            }
            sheets.fonts.retain(|f| ve_dom::contain::resolve_contained(&self.base_dir, &self.base_dir, &f.path).is_ok() || !Path::new(&f.path).exists());
            self.sheets = sheets;
            self.sheets_key = texts;
            self.cache.clear();
        }
        if self.cache_version != doc.version() {
            self.cache.clear();
            self.cache_version = doc.version();
        }
    }

    fn cascade(&mut self, doc: &Document, node: NodeId) -> Rc<BTreeMap<String, String>> {
        if let Some(c) = self.cache.get(&node) {
            return c.clone();
        }
        let parent_style = doc.parent(node).filter(|&p| doc.element(p).is_some()).map(|p| self.cascade(doc, p));
        let mut declared: Vec<(u32, bool, usize, String, String, bool)> = Vec::new();
        let mut order = 0usize;
        for rule in &self.sheets.rules {
            if let Some(spec) = rule.selectors.matching_specificity(doc, node) {
                for (n, v, imp) in &rule.decls {
                    declared.push((spec, *imp, order, n.clone(), v.clone(), *imp));
                    order += 1;
                }
            }
        }
        if let Some(inline) = doc.get_attribute(node, "style") {
            for (n, v, imp) in parse_declarations(inline) {
                declared.push((u32::MAX, imp, order, n, v, imp));
                order += 1;
            }
        }
        declared.sort_by_key(|d| (d.1, d.0, d.2));
        let mut out: BTreeMap<String, String> = BTreeMap::new();
        if let Some(p) = &parent_style {
            for (k, v) in p.iter() {
                if k.starts_with("--") || INHERITED.contains(&k.as_str()) {
                    out.insert(k.clone(), v.clone());
                }
            }
        }
        for (_, _, _, name, value, _) in declared {
            if name == "animation" {
                for (n, v) in expand_animation_shorthand(&value) {
                    out.insert(n, v);
                }
            } else {
                out.insert(name, value);
            }
        }
        let customs: BTreeMap<String, String> = out.iter().filter(|(k, _)| k.starts_with("--")).map(|(k, v)| (k.clone(), v.clone())).collect();
        let lookup = |name: &str| customs.get(name).cloned();
        for (k, v) in out.iter_mut() {
            if v.contains("var(") {
                *v = substitute_vars(v, &lookup);
            }
            let _ = k;
        }
        let rc = Rc::new(out);
        self.cache.insert(node, rc.clone());
        rc
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        match rest[i + 2..].find("*/") {
            Some(j) => rest = &rest[i + 2 + j + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn block_end(css: &str, open: usize) -> usize {
    let mut depth = 0;
    let mut quote: Option<char> = None;
    for (i, c) in css[open..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '{') => depth += 1,
            (None, '}') => {
                depth -= 1;
                if depth == 0 {
                    return open + i;
                }
            }
            _ => {}
        }
    }
    css.len()
}

fn parse_sheet(css: &str, dir: &Path, out: &mut Sheets) {
    let css = strip_comments(css);
    parse_rules(&css, dir, out);
}

fn parse_rules(css: &str, dir: &Path, out: &mut Sheets) {
    let mut rest = css;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            return;
        }
        let brace = rest.find('{');
        let semi = rest.find(';');
        if rest.starts_with('@') && semi.is_some_and(|s| brace.is_none_or(|b| s < b)) {
            rest = &rest[semi.unwrap() + 1..];
            continue;
        }
        let Some(open) = brace else { return };
        let prelude = rest[..open].trim();
        let end = block_end(rest, open);
        let body = &rest[open + 1..end.min(rest.len())];
        rest = if end < rest.len() { &rest[end + 1..] } else { "" };
        if let Some(at) = prelude.strip_prefix('@') {
            let (kind, arg) = at.split_once(char::is_whitespace).unwrap_or((at, ""));
            match kind.to_ascii_lowercase().as_str() {
                "keyframes" | "-webkit-keyframes" => out.keyframes.push((arg.trim().trim_matches(['"', '\'']).to_string(), parse_keyframes_body(body))),
                "font-face" => {
                    let d = parse_declarations(body);
                    let get = |n: &str| d.iter().find(|x| x.0 == n).map(|x| x.1.clone());
                    let family = get("font-family").unwrap_or_default().trim_matches(['"', '\'']).to_string();
                    let path = get("src").and_then(|s| first_url(&s)).map(|u| dir.join(u).display().to_string()).unwrap_or_default();
                    out.fonts.push(FontFaceDecl { family, weight: get("font-weight").unwrap_or_else(|| "normal".into()), style: get("font-style").unwrap_or_else(|| "normal".into()), path });
                }
                "media" | "supports" | "layer" | "container" | "scope" => {
                    let skip = arg.contains("print") || arg.contains("prefers-reduced-motion: reduce") || arg.contains("prefers-color-scheme: light");
                    if !skip {
                        parse_rules(body, dir, out);
                    }
                }
                _ => {}
            }
            continue;
        }
        let Ok(selectors) = SelectorList::parse(prelude) else { continue };
        out.rules.push(Rule { selectors, decls: parse_declarations(body) });
    }
}

pub fn first_url(src: &str) -> Option<String> {
    let i = src.find("url(")?;
    let rest = &src[i + 4..];
    let j = rest.find(')')?;
    let u = rest[..j].trim().trim_matches(['"', '\'']);
    Some(u.to_string())
}

fn default_for(doc: &Document, node: NodeId, prop: &str) -> Option<&'static str> {
    Some(match prop {
        "opacity" => "1",
        "visibility" => "visible",
        "transform" | "filter" | "clip-path" | "translate" | "rotate" | "scale" | "backdrop-filter" => "none",
        "position" => "static",
        "z-index" => "auto",
        "display" => match doc.tag(node)? {
            "span" | "b" | "i" | "em" | "strong" | "a" | "code" | "small" | "label" | "img" | "svg" => "inline",
            "head" | "meta" | "link" | "style" | "script" | "title" => "none",
            _ => "block",
        },
        "color" => "rgb(0, 0, 0)",
        "font-size" => "16px",
        "font-weight" => "400",
        "font-style" => "normal",
        "letter-spacing" => "normal",
        "line-height" => "normal",
        "background-clip" | "-webkit-background-clip" => "border-box",
        "background-image" => "none",
        "animation-name" => "none",
        _ => return None,
    })
}

impl PageHost for BasicHost {
    fn query_selector_all(&mut self, doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, String> {
        selector::query_all(doc, scope, selector)
    }

    fn matches(&mut self, doc: &Document, node: NodeId, selector: &str) -> Result<bool, String> {
        Ok(SelectorList::parse(selector)?.matches(doc, node))
    }

    fn computed_style(&mut self, doc: &Document, node: NodeId) -> Rc<BTreeMap<String, String>> {
        self.refresh(doc);
        if doc.element(node).is_none() {
            return Rc::new(BTreeMap::new());
        }
        let declared = self.cascade(doc, node);
        let mut full: BTreeMap<String, String> = (*declared).clone();
        for p in ["opacity", "visibility", "transform", "position", "display", "color", "font-size", "font-weight", "translate", "rotate", "scale", "filter", "clip-path", "z-index", "background-clip", "animation-name"] {
            if !full.contains_key(p)
                && let Some(d) = default_for(doc, node, p) {
                    full.insert(p.to_string(), d.to_string());
                }
        }
        if let Some(v) = full.get("-webkit-background-clip").cloned() {
            full.entry("background-clip".into()).or_insert(v);
        }
        Rc::new(full)
    }

    fn keyframes(&mut self, doc: &Document) -> Vec<(String, Vec<KeyframeInput>)> {
        self.refresh(doc);
        self.sheets.keyframes.clone()
    }

    fn font_faces(&mut self, doc: &Document) -> Vec<FontFaceDecl> {
        self.refresh(doc);
        self.sheets.fonts.clone()
    }

    fn bounding_rect(&mut self, doc: &Document, node: NodeId) -> Rect {
        match doc.tag(node) {
            Some("html" | "body") => Rect { x: 0.0, y: 0.0, width: self.viewport.0, height: self.viewport.1 },
            _ => Rect::default(),
        }
    }

    fn css_animation_nodes(&mut self, doc: &Document) -> Vec<NodeId> {
        self.refresh(doc);
        let animating: Vec<&Rule> = self.sheets.rules.iter().filter(|r| r.decls.iter().any(|d| d.0.starts_with("animation"))).collect();
        doc.descendants(doc.root())
            .into_iter()
            .filter(|&n| {
                doc.element(n).is_some()
                    && (doc.get_attribute(n, "style").is_some_and(|s| s.contains("animation")) || animating.iter().any(|r| r.selectors.matches(doc, n)))
            })
            .collect()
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

    #[test]
    fn cascade_specificity_inheritance_and_vars() {
        let (mut h, d) = host_and_doc(
            "<style>:root{--beat-2:1.5s;--vw:1920px} div{color:red} #a{color:blue} .b{color:green!important;opacity:.5} @media print{div{color:pink}}\
             .c{width:calc(var(--vw) * 0.5)} @keyframes in{from{opacity:0}to{opacity:1}} @font-face{font-family:\"Hanken\";src:url(\"x/h.woff2\") format(\"woff2\");font-weight:100 900}</style>\
             <div id=a class=b style='color:black'><span class=c>x</span></div>",
        );
        let a = d.get_element_by_id("a").unwrap();
        let s = h.computed_style(&d, a);
        assert_eq!(s["color"], "green");
        assert_eq!(s["opacity"], ".5");
        let span = d.children(a)[0];
        let ss = h.computed_style(&d, span);
        assert_eq!(ss["color"], "green");
        assert_eq!(ss["width"], "calc(1920px * 0.5)");
        assert_eq!(h.computed_style(&d, d.document_element().unwrap())["--beat-2"], "1.5s");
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
        let s = h.computed_style(&d, p);
        assert_eq!(s["animation-name"], "in");
        assert_eq!(s["animation-duration"], ".8s");
        assert_eq!(s["animation-fill-mode"], "both");
    }

    #[test]
    fn style_changes_invalidate_the_cache() {
        let (mut h, mut d) = host_and_doc("<p style='opacity:.2'>x</p>");
        let p = d.query_first("p");
        assert_eq!(h.computed_style(&d, p)["opacity"], ".2");
        d.set_attribute(p, "style", "opacity:.7");
        assert_eq!(h.computed_style(&d, p)["opacity"], ".7");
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
