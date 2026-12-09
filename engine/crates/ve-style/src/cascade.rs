use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use lightningcss::declaration::DeclarationBlock;
use lightningcss::rules::CssRule;
use lightningcss::rules::style::StyleRule;
use lightningcss::stylesheet::StyleSheet;
use lightningcss::properties::Property as LProp;
use ve_dom::{Document, NodeId};

use crate::compute::{Cx, compute, expand, is_css_wide, is_inherited};
use crate::property::{PropertyClass, classify_property};
use crate::sheet::{FontFaceRule, Rule, parse_opts, parse_sheet, prop_name};
use crate::text::{RawDecl, parse_declarations};
use crate::value::LengthCtx;
use crate::{ComputedStyle, Length, Property, Rgba, StyleMap, Value};

/// The css text of a page, in document order: `<style>` blocks and linked stylesheets that exist on disk.
#[derive(Clone, Debug, Default)]
pub struct StyleSources {
    pub sheets: Vec<String>,
}

pub fn collect_style_sources(doc: &Document, base_dir: &Path) -> StyleSources {
    let mut sheets = Vec::new();
    for n in doc.descendants(doc.root()) {
        match doc.tag(n) {
            Some("style") => sheets.push(doc.text_content(n)),
            Some("link") if doc.get_attribute(n, "rel") == Some("stylesheet") => {
                let Some(href) = doc.get_attribute(n, "href") else { continue };
                if href.contains("://") {
                    continue;
                }
                if let Ok(text) = ve_dom::contain::resolve_contained(base_dir, base_dir, href).map_err(|_| ()).and_then(|p| std::fs::read_to_string(p).map_err(|_| ())) {
                    sheets.push(text);
                }
            }
            _ => {}
        }
    }
    StyleSources { sheets }
}

fn visit<'i>(rules: &[CssRule<'i>], f: &mut dyn FnMut(Option<&StyleRule<'i>>, &LProp<'i>)) {
    for rule in rules {
        match rule {
            CssRule::Style(s) => {
                for p in s.declarations.declarations.iter().chain(s.declarations.important_declarations.iter()) {
                    f(Some(s), p);
                }
                visit(&s.rules.0, f);
            }
            CssRule::Media(m) => visit(&m.rules.0, f),
            CssRule::Supports(m) => visit(&m.rules.0, f),
            CssRule::LayerBlock(m) => visit(&m.rules.0, f),
            CssRule::Container(m) => visit(&m.rules.0, f),
            CssRule::Keyframes(k) => {
                for kf in &k.keyframes {
                    for p in kf.declarations.declarations.iter().chain(kf.declarations.important_declarations.iter()) {
                        f(None, p);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Every property name declared in `css` (any rule, keyframe or at-rule block), lowercase, in first-seen order.
pub fn scan_property_names(css: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(sheet) = StyleSheet::parse(css, parse_opts()) {
        visit(&sheet.rules.0, &mut |_, p| {
            let name = prop_name(p);
            if !out.contains(&name) {
                out.push(name);
            }
        });
    }
    out
}

/// Names declared in a `style="..."` attribute.
pub fn scan_inline_style_names(css: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Ok(block) = DeclarationBlock::parse_string(css, parse_opts()) {
        for p in block.declarations.iter().chain(block.important_declarations.iter()) {
            let name = prop_name(p);
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

pub(crate) const UA_CSS: &str = "
html, body, div, section, article, aside, header, footer, nav, main, p, h1, h2, h3, h4, h5, h6, ul, ol, li, dl, dt, dd,
pre, blockquote, figure, figcaption, form, fieldset, hr, address, details, summary, table { display: block }
head, script, style, meta, link, title, template, noscript, base, area, datalist, audio, source, track { display: none }
[hidden] { display: none }
button, input, select, textarea { display: inline-block }
body { margin: 8px }
p, ul, ol, dl, blockquote, figure, pre { margin-top: 1em; margin-bottom: 1em }
blockquote, figure { margin-left: 40px; margin-right: 40px }
ul, ol { padding-left: 40px }
h1 { font-size: 2em; margin-top: .67em; margin-bottom: .67em; font-weight: bold }
h2 { font-size: 1.5em; margin-top: .83em; margin-bottom: .83em; font-weight: bold }
h3 { font-size: 1.17em; margin-top: 1em; margin-bottom: 1em; font-weight: bold }
h4 { margin-top: 1.33em; margin-bottom: 1.33em; font-weight: bold }
h5 { font-size: .83em; margin-top: 1.67em; margin-bottom: 1.67em; font-weight: bold }
h6 { font-size: .67em; margin-top: 2.33em; margin-bottom: 2.33em; font-weight: bold }
b, strong, th { font-weight: bold }
i, em, cite, var, dfn, address { font-style: italic }
pre, code, kbd, samp, tt { font-family: monospace }
pre { white-space: pre }
small { font-size: smaller }
";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Origin {
    UserAgent,
    Author,
}

#[derive(Clone)]
pub(crate) struct RankedRule {
    pub(crate) origin: Origin,
    pub(crate) rule: Rule,
}

/// Cascade: UA rules, then the page's sheets, then `style=""`. Sheets are parsed once in `new`.
#[derive(Clone)]
pub struct StyleEngine {
    sources: StyleSources,
    rules: Arc<Vec<RankedRule>>,
    font_faces: Arc<Vec<FontFaceRule>>,
    unsupported: Arc<Vec<String>>,
    viewport: (f32, f32),
}

impl Default for StyleEngine {
    fn default() -> Self {
        StyleEngine::new(StyleSources::default())
    }
}

impl std::fmt::Debug for StyleEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StyleEngine").field("rules", &self.rules.len()).field("viewport", &self.viewport).finish()
    }
}

pub(crate) struct Candidate<'a> {
    pub(crate) key: (u8, u32, u32, u32),
    pub(crate) decl: &'a RawDecl,
}

pub(crate) fn rank(origin: Origin, important: bool) -> u8 {
    match (origin, important) {
        (Origin::UserAgent, false) => 1,
        (Origin::Author, false) => 2,
        (Origin::Author, true) => 3,
        (Origin::UserAgent, true) => 4,
    }
}

pub(crate) const PRESENTATION: [&str; 5] = ["fill", "stroke", "stroke-width", "stroke-linecap", "stroke-linejoin"];

impl StyleEngine {
    pub fn new(sources: StyleSources) -> Self {
        let mut rules: Vec<RankedRule> = parse_sheet(UA_CSS).rules.into_iter().map(|rule| RankedRule { origin: Origin::UserAgent, rule }).collect();
        let mut font_faces = Vec::new();
        let mut unsupported: Vec<String> = Vec::new();
        for css in &sources.sheets {
            let sheet = parse_sheet(css);
            for r in &sheet.rules {
                for d in &r.decls {
                    if let PropertyClass::Unsupported(n) = classify_property(&d.name)
                        && !unsupported.contains(&n)
                    {
                        unsupported.push(n);
                    }
                }
            }
            rules.extend(sheet.rules.into_iter().map(|rule| RankedRule { origin: Origin::Author, rule }));
            font_faces.extend(sheet.font_faces);
        }
        StyleEngine { sources, rules: Arc::new(rules), font_faces: Arc::new(font_faces), unsupported: Arc::new(unsupported), viewport: (1920.0, 1080.0) }
    }

    pub fn sources(&self) -> &StyleSources {
        &self.sources
    }

    /// The viewport that `vw`, `vh`, `vmin` and `vmax` resolve against. Default 1920x1080.
    pub fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport = (width, height);
    }

    /// Every `@font-face` rule of the page sheets, in source order.
    pub fn font_faces(&self) -> &[FontFaceRule] {
        &self.font_faces
    }

    /// The cascade for the whole document.
    pub fn resolve(&self, doc: &Document) -> StyleMap {
        let mut map = StyleMap::with_len(doc.len());
        if let Some(root) = doc.document_element() {
            self.resolve_into(doc, &mut map, root, 16.0);
            if let Some(s) = map.get_mut(root) {
                for n in self.unsupported.iter() {
                    s.record_unsupported(n);
                }
            }
        }
        map
    }

    /// Lays one declared value over a computed style, as the cascade would: an animated value, which has no cascade of its own.
    pub fn override_property(&self, style: &mut ComputedStyle, name: &str, text: &str) {
        let PropertyClass::Supported(prop) = classify_property(name) else { return };
        let len = LengthCtx { font_size: style.font_size(), root_font_size: 16.0, vw: self.viewport.0, vh: self.viewport.1 };
        let cx = Cx { len, color: style.color(Property::Color).unwrap_or(Rgba::BLACK), parent: None };
        for (p, v) in expand(prop, text) {
            if let Some(value) = compute(p, &v, &cx) {
                style.set(p, value);
            }
        }
    }

    /// `override_property` for a typed lightningcss value, as an animation samples it.
    pub fn override_typed(&self, style: &mut ComputedStyle, prop: &LProp<'static>) {
        use lightningcss::stylesheet::PrinterOptions;
        if let Ok(text) = prop.value_to_css_string(PrinterOptions::default()) {
            self.override_property(style, prop.property_id().name(), &text);
        }
    }

    /// Re-resolves `node` and everything under it after a style or attribute change there. `map` must come from `resolve`
    /// of the same document; nodes created since then are grown into it.
    pub fn resolve_subtree(&self, doc: &Document, map: &mut StyleMap, node: NodeId) {
        map.grow_to(doc.len());
        let root_fs = doc.document_element().and_then(|r| map.get(r)).map_or(16.0, ComputedStyle::font_size);
        self.resolve_into(doc, map, node, root_fs);
    }

    fn resolve_into(&self, doc: &Document, map: &mut StyleMap, start: NodeId, root_fs: f32) {
        let mut root_fs = root_fs;
        let mut stack = vec![start];
        while let Some(n) = stack.pop() {
            if doc.element(n).is_none() {
                continue;
            }
            let parent_style = doc.parent(n).and_then(|p| map.get(p)).filter(|_| doc.parent(n).is_some_and(|p| doc.element(p).is_some())).cloned();
            let style = self.compute_element(doc, n, parent_style.as_ref(), root_fs);
            if doc.document_element() == Some(n) {
                root_fs = style.font_size();
            }
            if let Some(slot) = map.get_mut(n) {
                *slot = style;
            }
            stack.extend(doc.children(n).iter().rev());
        }
    }

    fn compute_element(&self, doc: &Document, node: NodeId, parent: Option<&ComputedStyle>, root_fs: f32) -> ComputedStyle {
        let inline: Vec<RawDecl> = doc.get_attribute(node, "style").map(parse_declarations).unwrap_or_default();
        let presentation: Vec<RawDecl> = PRESENTATION
            .iter()
            .filter_map(|n| doc.get_attribute(node, n).map(|v| RawDecl { name: (*n).to_string(), value: v.trim().to_string(), important: false }))
            .collect();

        let mut cands: Vec<Candidate> = Vec::new();
        for (i, d) in presentation.iter().enumerate() {
            cands.push(Candidate { key: (0, 0, 0, i as u32), decl: d });
        }
        for (ri, rr) in self.rules.iter().enumerate() {
            let Some(spec) = rr.rule.selectors.match_specificity(doc, node, None) else { continue };
            for (di, d) in rr.rule.decls.iter().enumerate() {
                cands.push(Candidate { key: (rank(rr.origin, d.important), spec, ri as u32, di as u32), decl: d });
            }
        }
        for (i, d) in inline.iter().enumerate() {
            cands.push(Candidate { key: (rank(Origin::Author, d.important), u32::MAX, u32::MAX, i as u32), decl: d });
        }
        cands.sort_by_key(|c| c.key);

        let mut style = ComputedStyle::default();
        let custom = resolve_custom(parent.map(ComputedStyle::custom_map).as_ref(), &cands);
        let len_base = LengthCtx { font_size: 16.0, root_font_size: root_fs, vw: self.viewport.0, vh: self.viewport.1 };

        let mut decided: BTreeMap<Property, String> = BTreeMap::new();
        for c in &cands {
            if c.decl.name.starts_with("--") {
                continue;
            }
            match classify_property(&c.decl.name) {
                PropertyClass::Supported(prop) => {
                    let Some(text) = substitute_vars(&c.decl.value, &custom) else { continue };
                    for (p, v) in expand(prop, &text) {
                        decided.insert(p, v);
                    }
                }
                PropertyClass::Unsupported(n) => style.record_unsupported(&n),
                PropertyClass::Custom(_) => {}
            }
        }
        style.set_custom_map(custom);

        for (p, v) in parent.map(|p| p.iter()).into_iter().flatten() {
            if is_inherited(*p) {
                style.set(*p, v.clone());
            }
        }
        if parent.is_none() {
            style.set(Property::FontSize, Value::Length(Length::Px(16.0)));
            style.set(Property::Color, Value::Color(Rgba::BLACK));
        }

        let parent_fs = parent.map_or(16.0, ComputedStyle::font_size);
        let parent_color = parent.and_then(|p| p.color(Property::Color)).unwrap_or(Rgba::BLACK);
        let apply = |style: &mut ComputedStyle, prop: Property, text: &str, cx: &Cx| {
            if is_css_wide(text) {
                match text.trim().to_ascii_lowercase().as_str() {
                    "inherit" => match parent.and_then(|p| p.get(prop)) {
                        Some(v) => style.set(prop, v.clone()),
                        None => style.remove(prop),
                    },
                    "unset" if is_inherited(prop) => {
                        if let Some(v) = parent.and_then(|p| p.get(prop)) {
                            style.set(prop, v.clone());
                        }
                    }
                    _ => style.remove(prop),
                }
                return;
            }
            if let Some(v) = compute(prop, text, cx) {
                style.set(prop, v);
            }
        };

        let cx = Cx { len: LengthCtx { font_size: parent_fs, ..len_base }, color: parent_color, parent };
        if let Some(t) = decided.remove(&Property::FontSize) {
            apply(&mut style, Property::FontSize, &t, &cx);
        }
        if let Some(t) = decided.remove(&Property::Color) {
            apply(&mut style, Property::Color, &t, &cx);
        }
        let cx = Cx { len: LengthCtx { font_size: style.font_size(), ..len_base }, color: style.color(Property::Color).unwrap_or(parent_color), parent };
        for (prop, text) in &decided {
            apply(&mut style, *prop, text, &cx);
        }
        zero_hidden_borders(&mut style);
        style
    }
}

fn zero_hidden_borders(style: &mut ComputedStyle) {
    use Property as P;
    for (w, s) in [
        (P::BorderTopWidth, P::BorderTopStyle),
        (P::BorderRightWidth, P::BorderRightStyle),
        (P::BorderBottomWidth, P::BorderBottomStyle),
        (P::BorderLeftWidth, P::BorderLeftStyle),
    ] {
        let visible = matches!(style.get(s), Some(Value::Keyword(k)) if k != "none" && k != "hidden");
        if !visible {
            style.set(w, Value::Length(Length::Px(0.0)));
        } else if style.get(w).is_none() {
            style.set(w, Value::Length(Length::Px(3.0)));
        }
    }
}

pub(crate) fn resolve_custom(parent: Option<&Arc<BTreeMap<String, String>>>, cands: &[Candidate]) -> Arc<BTreeMap<String, String>> {
    let own: Vec<&RawDecl> = cands.iter().map(|c| c.decl).filter(|d| d.name.starts_with("--")).collect();
    if own.is_empty() {
        return parent.cloned().unwrap_or_default();
    }
    let mut merged: BTreeMap<String, String> = parent.map(|p| (**p).clone()).unwrap_or_default();
    let mut names: Vec<String> = Vec::new();
    for d in own {
        merged.insert(d.name.clone(), d.value.trim().to_string());
        if !names.contains(&d.name) {
            names.push(d.name.clone());
        }
    }
    for _ in 0..4 {
        for n in &names {
            let text = merged[n].clone();
            if text.contains("var(")
                && let Some(r) = substitute_vars(&text, &merged)
            {
                merged.insert(n.clone(), r);
            }
        }
    }
    for n in &names {
        if merged[n].contains("var(") {
            merged.remove(n);
        }
    }
    Arc::new(merged)
}

/// Replaces each `var(--x, fallback)`. `None`: a name has no value and no fallback, so the declaration is invalid.
pub fn substitute_vars(text: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    let mut s = text.to_string();
    let mut guard = 0;
    while let Some(start) = find_var(&s) {
        guard += 1;
        if guard > 64 {
            return None;
        }
        let bytes = s.as_bytes();
        let mut depth = 0;
        let mut end = None;
        for (i, &b) in bytes.iter().enumerate().skip(start + 3) {
            match b {
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let end = end?;
        let inner = &s[start + 4..end];
        let (name, fallback) = match inner.split_once(',') {
            Some((n, f)) => (n.trim(), Some(f.trim())),
            None => (inner.trim(), None),
        };
        let value = match vars.get(name) {
            Some(v) => v.clone(),
            None => fallback?.to_string(),
        };
        if value.contains("var(") && guard > 32 {
            return None;
        }
        s.replace_range(start..=end, &value);
    }
    Some(s)
}

fn find_var(s: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(p) = s[from..].find("var(") {
        let at = from + p;
        let before = s[..at].chars().next_back();
        if !before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Some(at);
        }
        from = at + 4;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(html: &str) -> (Document, StyleMap) {
        let doc = Document::parse(html);
        let map = StyleEngine::new(collect_style_sources(&doc, Path::new("."))).resolve(&doc);
        (doc, map)
    }

    fn style_of<'a>(doc: &Document, map: &'a StyleMap, id: &str) -> &'a ComputedStyle {
        map.get(doc.get_element_by_id(id).unwrap()).unwrap()
    }

    #[test]
    fn body_background_hex() {
        let (doc, map) = resolve("<style>body{background:#102030}</style><body>");
        assert_eq!(map.get(doc.body().unwrap()).unwrap().color(Property::BackgroundColor), Some(Rgba::new(16, 32, 48, 255)));
    }

    #[test]
    fn var_and_calc_resolve_with_inline_root_vars() {
        let (doc, map) = resolve("<html style='--vh: 1000px'><style>.a{width:calc(var(--vh) * 0.12); background:var(--g)} :root{--g:#ff0000}</style><body><div id=a class=a>");
        let s = style_of(&doc, &map, "a");
        assert_eq!(s.get(Property::Width), Some(&Value::Length(Length::Px(120.0))));
        assert_eq!(s.color(Property::BackgroundColor), Some(Rgba::new(255, 0, 0, 255)));
    }

    #[test]
    fn specificity_order_important_and_inline() {
        let (doc, map) = resolve("<style>#a{color:#010101} .c{color:#020202 !important} div{color:#030303} p{color:#040404}</style><body><div id=a class=c style='color:#050505'>");
        assert_eq!(style_of(&doc, &map, "a").color(Property::Color), Some(Rgba::new(2, 2, 2, 255)));
        let (doc, map) = resolve("<style>#a{color:#010101} div{color:#030303}</style><body><div id=a>");
        assert_eq!(style_of(&doc, &map, "a").color(Property::Color), Some(Rgba::new(1, 1, 1, 255)));
        let (doc, map) = resolve("<style>#a{color:#010101}</style><body><div id=a style='color:#050505'>");
        assert_eq!(style_of(&doc, &map, "a").color(Property::Color), Some(Rgba::new(5, 5, 5, 255)));
    }

    #[test]
    fn inherits_and_relative_units() {
        let (doc, map) = resolve("<style>body{margin:0;font-size:20px;color:#112233;letter-spacing:-0.1em;font-family:X,sans-serif} #b{font-weight:inherit;padding:1em 2em} .p{font-size:2em}</style><body><div class=p><b id=b>x");
        let s = style_of(&doc, &map, "b");
        assert_eq!(s.color(Property::Color), Some(Rgba::new(17, 34, 51, 255)));
        assert_eq!(s.get(Property::FontSize), Some(&Value::Length(Length::Px(40.0))));
        assert_eq!(s.get(Property::PaddingTop), Some(&Value::Length(Length::Px(40.0))));
        assert_eq!(s.get(Property::PaddingLeft), Some(&Value::Length(Length::Px(80.0))));
        assert_eq!(s.get(Property::FontWeight), None);
        assert_eq!(s.get(Property::LetterSpacing), Some(&Value::Length(Length::Px(-2.0))));
        assert_eq!(s.get(Property::FontFamily), Some(&Value::Raw("X, sans-serif".into())));
    }

    #[test]
    fn ua_defaults() {
        let (doc, map) = resolve("<body id=b><span id=s>x</span><script id=sc></script>");
        assert_eq!(style_of(&doc, &map, "b").get(Property::MarginTop), Some(&Value::Length(Length::Px(8.0))));
        assert_eq!(style_of(&doc, &map, "sc").get(Property::Display), Some(&Value::Keyword("none".into())));
        assert_eq!(style_of(&doc, &map, "s").get(Property::Display), None);
    }

    #[test]
    fn gap_properties_are_recorded_and_supported_ones_are_not() {
        let doc = Document::parse("<style>div{translate:0 4px;zoom:2;pointer-events:none;font:800 12px/1.2 A;text-align:center;align-content:space-between;font-variant-numeric:tabular-nums}</style><body>");
        let map = StyleEngine::new(collect_style_sources(&doc, Path::new("."))).resolve(&doc);
        assert_eq!(map.unsupported(), vec!["zoom".to_string()]);
    }

    #[test]
    fn individual_transform_properties_and_font_shorthand() {
        let (doc, map) = resolve("<style>#a{translate:-50% 0.5em;rotate:10deg;scale:1.25;font:italic 700 20px/1.5 \"Hanken Grotesk\", sans-serif}</style><body><div id=a>");
        let s = style_of(&doc, &map, "a");
        assert_eq!(s.get(Property::Translate), Some(&Value::Raw("-50% 10px".into())));
        assert_eq!(s.get(Property::Rotate), Some(&Value::Raw("10deg".into())));
        assert_eq!(s.get(Property::Scale), Some(&Value::Raw("1.25".into())));
        assert_eq!(s.get(Property::FontWeight), Some(&Value::Number(700.0)));
        assert_eq!(s.get(Property::LineHeight), Some(&Value::Number(1.5)));
    }

    #[test]
    fn mutation_hook_changes_resolution() {
        let mut doc = Document::parse("<style>#a{width:10px}</style><body><div id=a>");
        let a = doc.get_element_by_id("a").unwrap();
        let eng = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
        let mut map = eng.resolve(&doc);
        crate::inline::set_property(&mut doc, a, "width", "calc(1em + 4px)");
        eng.resolve_subtree(&doc, &mut map, a);
        assert_eq!(map.get(a).unwrap().get(Property::Width), Some(&Value::Length(Length::Px(20.0))));
    }
}
