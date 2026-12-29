//! The typed cascade: declarations are parsed by lightningcss into typed longhands, applied in cascade order onto a
//! `ComputedStyle`, and every declaration that does not map is recorded as `Unsupported`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use lightningcss::properties::{Property as P, PropertyId};
use static_self::IntoOwned;
use ve_dom::{Document, NodeId};

use super::convert::{Cx, Decl, apply, extra, top_level_words};
use super::registry::{ComputedStyle, Longhand};
use super::types::{BorderStyle, Content, ContentItem, Display, Overflow, Position, QuoteMark, Quotes, TimingFunction};
use super::unsupported::Unsupported;
use crate::cascade::{Candidate, Origin, RankedRule, UA_CSS, rank, resolve_custom};
use crate::registered::RegisteredProperty;
use crate::sheet::{FontFaceRule, KeyframesRule, Layers, PseudoElement, Rule, parse_opts, parse_sheet, printer};
use crate::text::{RawDecl, parse_declarations, split_top};
use crate::{FontUnits, LengthCtx, Rgba, StyleSources, substitute_vars};

/// The font-relative units of a computed style's font.
pub type Measure<'a> = &'a mut dyn FnMut(&ComputedStyle) -> FontUnits;

/// The values animations set now, by element: custom properties as name and text, any other property typed.
#[derive(Clone, Debug, Default)]
pub struct Animated {
    pub custom: BTreeMap<NodeId, Vec<(String, String)>>,
    pub values: BTreeMap<NodeId, Vec<P<'static>>>,
    /// Every property an animation targets, also one that has not started and sets no value yet.
    pub targets: BTreeMap<NodeId, Vec<String>>,
}

impl Animated {
    pub fn is_empty(&self) -> bool {
        self.custom.is_empty() && self.values.is_empty() && self.targets.is_empty()
    }
}

#[derive(Clone, Copy, Debug)]
enum Wide {
    Inherit,
    Initial,
    Unset,
}

#[derive(Clone, Debug)]
#[allow(clippy::large_enum_variant)]
enum Action {
    Set(Decl),
    Wide(Wide, Longhand),
}

#[derive(Clone, Debug)]
struct Item {
    longhand: Option<Longhand>,
    action: Action,
}

type Parsed = Result<Arc<Vec<Item>>, String>;

fn longhand_of(p: &P<'_>) -> Option<Longhand> {
    Longhand::from_name(p.property_id().name())
}

fn expand(p: P<'_>, out: &mut Vec<P<'static>>) {
    match p.property_id().longhands() {
        None => out.push(p.into_owned()),
        Some(ids) => {
            for id in ids {
                if let Some(l) = p.longhand(&id) {
                    expand(l, out);
                }
            }
        }
    }
}

fn longhand_names(id: &PropertyId<'_>, out: &mut Vec<String>) {
    match id.longhands() {
        None => out.push(id.name().to_string()),
        Some(ids) => ids.iter().for_each(|i| longhand_names(i, out)),
    }
}

/// The shorthand also resets these, which lightningcss does not list among its longhands.
const FONT_RESETS: [Longhand; 4] =
    [Longhand::FontVariantNumeric, Longhand::FontVariantLigatures, Longhand::FontFeatureSettings, Longhand::FontVariationSettings];

/// The longhands `inherit`, `initial` and `unset` on `name` write.
pub fn wide_longhands(name: &str) -> Vec<String> {
    if name.eq_ignore_ascii_case("all") {
        return Longhand::ALL.iter().map(|l| l.name().to_string()).collect();
    }
    let mut names = Vec::new();
    longhand_names(&PropertyId::from(name), &mut names);
    names
}

/// A property css knows that is not the logical twin of another one, which would share its value.
fn is_physical_property(name: &str) -> bool {
    !matches!(PropertyId::from(name), PropertyId::Custom(_)) && !name.split('-').any(|w| matches!(w, "inline" | "block"))
}

/// lightningcss has no parser for `-webkit-mask-composite`: its four values are `mask-composite` values under other names.
fn unprefix_mask_composite(name: &str, value: &str) -> Option<(&'static str, String)> {
    if !name.eq_ignore_ascii_case("-webkit-mask-composite") {
        return None;
    }
    let words: Vec<&str> = value.split(',').map(str::trim).collect();
    let mapped: Option<Vec<&str>> = words
        .iter()
        .map(|w| match w.to_ascii_lowercase().as_str() {
            "source-over" => Some("add"),
            "source-out" => Some("subtract"),
            "source-in" => Some("intersect"),
            "xor" => Some("exclude"),
            _ => None,
        })
        .collect();
    Some(("mask-composite", mapped.map_or_else(|| value.to_string(), |m| m.join(", "))))
}

fn parse_decl(name: &str, value: &str) -> Parsed {
    if let Some(parts) = super::alias::unalias(name, value) {
        let mut items = Vec::new();
        for (n, v) in parts? {
            items.extend(parse_decl(&n, &v)?.iter().cloned());
        }
        return Ok(Arc::new(items));
    }
    if let Some((name, value)) = unprefix_mask_composite(name, value) {
        return parse_decl(name, &value);
    }
    if super::noop::changes_nothing(name, value) {
        return Ok(Arc::new(vec![Item { longhand: None, action: Action::Set(Decl::Inert) }]));
    }
    if name == "-webkit-text-stroke" {
        let parts = if is_css_wide(value) {
            ["-webkit-text-stroke-width", "-webkit-text-stroke-color"].map(|n| (n, value.to_string()))
        } else {
            super::convert::text_stroke(value)?
        };
        let mut items = Vec::new();
        for (n, v) in parts {
            items.extend(parse_decl(n, &v)?.iter().cloned());
        }
        return Ok(Arc::new(items));
    }
    if let Some((plain, curves)) = without_linear(name, value) {
        return with_linear(&parse_decl(name, &plain)?, &curves);
    }
    if let Some(p) = no_shadow(name, value) {
        return Ok(Arc::new(vec![Item { longhand: longhand_of(&p), action: Action::Set(Decl::Css(p)) }]));
    }
    if is_css_wide(value) {
        let kind = match value.trim().to_ascii_lowercase().as_str() {
            "inherit" => Wide::Inherit,
            "initial" => Wide::Initial,
            "unset" => Wide::Unset,
            other => return Err(format!("{other} is not supported")),
        };
        let names = wide_longhands(name);
        let mut items = Vec::new();
        for n in names {
            match Longhand::from_name(&n) {
                Some(l) => items.push(Item { longhand: Some(l), action: Action::Wide(kind, l) }),
                // A property the engine cannot set holds its initial value everywhere, so there is nothing to carry over.
                None if super::noop::NAMES.contains(&n.as_str()) || is_physical_property(&n) => {
                    items.push(Item { longhand: None, action: Action::Set(Decl::Inert) })
                }
                None => return Err(format!("{n} is not supported")),
            }
        }
        if name == "font" {
            items.extend(FONT_RESETS.map(|l| Item { longhand: Some(l), action: Action::Wide(kind, l) }));
        }
        return Ok(Arc::new(items));
    }
    if let Some(d) = extra(name, value) {
        let decl = d?;
        return Ok(Arc::new(vec![Item { longhand: Longhand::from_name(name), action: Action::Set(decl) }]));
    }
    let mut prop = P::parse_string(PropertyId::from(name), value, parse_opts()).map_err(|e| format!("invalid value: {}", e.kind))?.into_owned();
    if matches!(prop, P::Unparsed(_))
        && let Some(fixed) = fix_conic_zero(value)
        && let Ok(p) = P::parse_string(PropertyId::from(name), &fixed, parse_opts())
    {
        prop = p.into_owned();
    }
    match prop {
        P::Unparsed(_) => Err("the value cannot be parsed".to_string()),
        P::Custom(_) => Err("the property is not supported".to_string()),
        other => {
            let mut props = Vec::new();
            expand(other, &mut props);
            let mut items: Vec<Item> = props.into_iter().map(|p| Item { longhand: longhand_of(&p), action: Action::Set(Decl::Css(p)) }).collect();
            if name == "font" {
                // The shorthand also resets these, which lightningcss does not list among its longhands.
                items.extend(FONT_RESETS.map(|l| Item { longhand: Some(l), action: Action::Wide(Wide::Initial, l) }));
            }
            Ok(Arc::new(items))
        }
    }
}

/// lightningcss cannot parse `linear()` with stops. Returns the value with the keyword `linear` in its place, and the
/// function of each comma-separated entry.
fn without_linear(name: &str, value: &str) -> Option<(String, Vec<Option<String>>)> {
    if !matches!(name, "animation" | "-webkit-animation" | "animation-timing-function" | "-webkit-animation-timing-function") {
        return None;
    }
    let is_curve = |w: &&str| w.get(..7).is_some_and(|start| start.eq_ignore_ascii_case("linear("));
    let mut curves = Vec::new();
    let mut plain = Vec::new();
    for entry in split_top(value, ',') {
        let words = top_level_words(entry);
        curves.push(words.iter().copied().find(is_curve).map(str::to_string));
        plain.push(words.into_iter().map(|w| if is_curve(&w) { "linear" } else { w }).collect::<Vec<_>>().join(" "));
    }
    curves.iter().any(Option::is_some).then(|| (plain.join(", "), curves))
}

fn with_linear(items: &[Item], curves: &[Option<String>]) -> Parsed {
    let timing = |item: &Item| match &item.action {
        Action::Set(Decl::Css(P::AnimationTimingFunction(v, _))) => {
            Some(v.iter().zip(curves).map(|(f, curve)| curve.clone().map_or_else(|| TimingFunction::Css(f.clone()), TimingFunction::Linear)).collect())
        }
        _ => None,
    };
    Ok(Arc::new(items.iter().map(|i| timing(i).map_or_else(|| i.clone(), |v| Item { longhand: i.longhand, action: Action::Set(Decl::Timing(v)) })).collect()))
}

/// lightningcss rejects unitless `0` as an angle stop inside `conic-gradient(...)`; rewrite top-level `0` stop tokens to `0deg`.
fn fix_conic_zero(value: &str) -> Option<String> {
    if !value.to_ascii_lowercase().contains("conic-gradient(") {
        return None;
    }
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len() + 16);
    let mut i = 0;
    let mut changed = false;
    while i < bytes.len() {
        let rest = &value[i..];
        let lower = rest.to_ascii_lowercase();
        let prefix = if lower.starts_with("repeating-conic-gradient(") {
            Some("repeating-conic-gradient(".len())
        } else if lower.starts_with("conic-gradient(") {
            Some("conic-gradient(".len())
        } else {
            None
        };
        if let Some(plen) = prefix {
            out.push_str(&value[i..i + plen]);
            i += plen;
            let start = i;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                match bytes[i] {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                i += 1;
            }
            let body = if depth == 0 { &value[start..i - 1] } else { &value[start..i] };
            let trimmed = body.trim_start();
            let has_prelude = trimmed.to_ascii_lowercase().starts_with("from ") || trimmed.to_ascii_lowercase().starts_with("at ");
            let mut in_stops = !has_prelude;
            let mut d = 0usize;
            let b = body.as_bytes();
            let mut j = 0;
            while j < b.len() {
                match b[j] {
                    b'(' => {
                        d += 1;
                        out.push('(');
                        j += 1;
                    }
                    b')' => {
                        d = d.saturating_sub(1);
                        out.push(')');
                        j += 1;
                    }
                    b',' if d == 0 => {
                        in_stops = true;
                        out.push(',');
                        j += 1;
                    }
                    b'0' if d == 0 && in_stops => {
                        let prev_ok = j == 0 || b[j - 1].is_ascii_whitespace() || b[j - 1] == b',';
                        let next_ok = j + 1 == b.len() || b[j + 1].is_ascii_whitespace() || b[j + 1] == b',';
                        if prev_ok && next_ok {
                            out.push_str("0deg");
                            changed = true;
                        } else {
                            out.push('0');
                        }
                        j += 1;
                    }
                    _ => {
                        let ch = body[j..].chars().next().unwrap();
                        out.push(ch);
                        j += ch.len_utf8();
                    }
                }
            }
            if depth == 0 {
                out.push(')');
            }
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    changed.then_some(out)
}

/// lightningcss rejects `box-shadow: none` and `text-shadow: none`, so each is the empty shadow list here.
fn no_shadow(name: &str, value: &str) -> Option<P<'static>> {
    if !value.trim().eq_ignore_ascii_case("none") {
        return None;
    }
    match name {
        "box-shadow" => Some(P::BoxShadow(Default::default(), lightningcss::vendor_prefix::VendorPrefix::None)),
        "text-shadow" => Some(P::TextShadow(Default::default())),
        _ => None,
    }
}

/// One declaration as typed longhands, shorthands expanded: what `apply_property` takes. Keyword properties lightningcss has
/// no type for, `inherit`-style values and custom properties are an `Err`.
pub fn parse_declaration(name: &str, value: &str) -> Result<Vec<P<'static>>, String> {
    if let Some(p) = no_shadow(name, value) {
        return Ok(vec![p]);
    }
    if name == "font-variation-settings" && !is_css_wide(value) {
        super::convert::font_variations(value)?;
        // lightningcss has no type for it: an animation carries it as a custom property and blends its list.
        return Ok(vec![P::parse_string(PropertyId::from(name), value, parse_opts()).map_err(|e| format!("invalid value: {}", e.kind))?.into_owned()]);
    }
    // As above: an animation carries the stop properties as custom ones and blends them.
    if matches!(name, "stop-color" | "stop-opacity")
        && let Some(checked) = extra(name, value)
    {
        checked?;
        return Ok(vec![P::parse_string(PropertyId::from(name), value, parse_opts()).map_err(|e| format!("invalid value: {}", e.kind))?.into_owned()]);
    }
    if extra(name, value).is_some() {
        return Err(format!("{name} has no typed value"));
    }
    if is_css_wide(value) {
        return Err(format!("`{}` is not a value", value.trim()));
    }
    let mut prop = P::parse_string(PropertyId::from(name), value, parse_opts()).map_err(|e| format!("invalid value: {}", e.kind))?.into_owned();
    if matches!(prop, P::Unparsed(_))
        && let Some(fixed) = fix_conic_zero(value)
        && let Ok(p) = P::parse_string(PropertyId::from(name), &fixed, parse_opts())
    {
        prop = p.into_owned();
    }
    match prop {
        P::Unparsed(_) => Err("the value cannot be parsed".to_string()),
        P::Custom(_) => Err("the property is not supported".to_string()),
        other => {
            let mut props = Vec::new();
            expand(other, &mut props);
            Ok(props)
        }
    }
}

pub(crate) fn is_css_wide(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "inherit" | "initial" | "unset" | "revert" | "revert-layer")
}

const CACHE_LIMIT: usize = 20_000;

/// Cascade: UA rules, then the page's sheets, then `style=""`, onto typed styles.
#[derive(Clone)]
pub struct StyleEngine {
    rules: Arc<Vec<RankedRule>>,
    font_faces: Arc<Vec<FontFaceRule>>,
    keyframes: Arc<Vec<KeyframesRule>>,
    registered: Arc<BTreeMap<String, Arc<RegisteredProperty>>>,
    unsupported: Arc<Vec<Unsupported>>,
    sources: Arc<StyleSources>,
    cache: Arc<Mutex<HashMap<(String, String), Parsed>>>,

    viewport: (f32, f32),
}

/// A layer's rules sort after those of the layers inside it, and rules outside a layer sort last.
fn layer_key(rule: &Rule) -> Vec<u32> {
    [rule.layer.as_slice(), &[u32::MAX]].concat()
}

fn layer_order(rules: &[Rule]) -> Vec<Vec<u32>> {
    rules.iter().map(layer_key).collect::<BTreeSet<_>>().into_iter().collect()
}

fn layer_place(order: &[Vec<u32>], rule: &Rule) -> u32 {
    order.binary_search(&layer_key(rule)).unwrap_or(order.len()) as u32
}

impl Default for StyleEngine {
    fn default() -> Self {
        StyleEngine::new(StyleSources::default())
    }
}

impl std::fmt::Debug for StyleEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("typed::StyleEngine").field("rules", &self.rules.len()).field("viewport", &self.viewport).finish()
    }
}

impl StyleEngine {
    pub fn new(sources: StyleSources) -> Self {
        StyleEngine::build(Arc::new(sources), (1920.0, 1080.0))
    }

    fn build(sources: Arc<StyleSources>, viewport: (f32, f32)) -> Self {
        let mut layers = Layers::default();
        let ua = parse_sheet(UA_CSS, viewport, &mut layers).rules;
        let mut author = Vec::new();
        let mut font_faces = Vec::new();
        let mut keyframes = Vec::new();
        let mut registered = BTreeMap::new();
        let mut warnings = Vec::new();
        for css in &sources.sheets {
            let sheet = parse_sheet(css, viewport, &mut layers);
            warnings.extend(sheet.warnings.iter().map(|w| Unsupported {
                element: "<stylesheet>".into(),
                property: String::new(),
                value: String::new(),
                reason: w.clone(),
                warning: false,
            }));
            author.extend(sheet.rules);
            font_faces.extend(sheet.font_faces);
            keyframes.extend(sheet.keyframes);
            registered.extend(sheet.registered.into_iter().map(|r| (r.name.clone(), Arc::new(r))));
        }
        let order = layer_order(&author);
        let ranked = |origin, rule: Rule| RankedRule { origin, layer: layer_place(&order, &rule), rule };
        let rules = ua.into_iter().map(|r| ranked(Origin::UserAgent, r)).chain(author.into_iter().map(|r| ranked(Origin::Author, r))).collect();
        let engine = StyleEngine {
            rules: Arc::new(rules),
            font_faces: Arc::new(font_faces),
            keyframes: Arc::new(keyframes),
            registered: Arc::new(registered),
            unsupported: Arc::new(Vec::new()),
            sources,
            cache: Arc::default(),
            viewport,
        };
        let mut found = warnings;
        found.extend(engine.scan_rules());
        StyleEngine { unsupported: Arc::new(found), ..engine }
    }

    /// Dry-runs every author declaration that has no `var()` against a default style.
    fn scan_rules(&self) -> Vec<Unsupported> {
        let mut out: Vec<Unsupported> = Vec::new();
        let cx = self.cx_for(&ComputedStyle::default(), None, 16.0);
        for rr in self.rules.iter().filter(|r| r.origin == Origin::Author && !matches!(r.rule.pseudo, Some(PseudoElement::Undrawn(_)))) {
            for d in rr.rule.decls.iter().filter(|d| !d.name.starts_with("--") && !d.value.contains("var(")) {
                let mut scratch = ComputedStyle::default();
                if let Err(reason) = self.apply_text(&mut scratch, &d.name, &d.value, &cx) {
                    let u = Unsupported { element: rr.rule.selectors.text.clone(), property: d.name.clone(), value: d.value.clone(), reason, warning: false };
                    if !out.contains(&u) {
                        out.push(u);
                    }
                }
            }
        }
        out
    }

    /// Whether a sheet of the page has a `::before` or `::after` rule.
    pub fn uses_pseudo_elements(&self) -> bool {
        self.rules.iter().any(|r| r.origin == Origin::Author && matches!(r.rule.pseudo, Some(PseudoElement::Before | PseudoElement::After)))
    }

    /// Gives `doc` its pseudo-element nodes when its sheets or a `<q>` call for them: before the first `resolve`.
    pub fn prepare(&self, doc: &mut Document) {
        if self.uses_pseudo_elements() || doc.descendants(doc.root()).into_iter().any(|n| doc.tag(n) == Some("q")) {
            doc.generate_pseudo_elements();
        }
    }

    /// The viewport that `vw`, `vh`, `vmin`, `vmax` and media queries resolve against. Default 1920x1080.
    pub fn set_viewport(&mut self, width: f32, height: f32) {
        let same = self.viewport == (width, height);
        self.viewport = (width, height);
        if !same && self.sources.sheets.iter().any(|css| css.contains("@media")) {
            *self = StyleEngine::build(self.sources.clone(), self.viewport);
        }
    }

    /// Whether the engine can draw a declaration.
    pub(crate) fn draws(&self, name: &str, value: &str) -> bool {
        self.apply_text(&mut ComputedStyle::default(), name, value, &self.cx_for(&ComputedStyle::default(), None, 16.0)).is_ok()
    }

    /// Every `@font-face` rule of the page sheets, in source order.
    pub fn font_faces(&self) -> &[FontFaceRule] {
        &self.font_faces
    }

    /// Every `@keyframes` rule of the page sheets, in source order.
    pub fn keyframes(&self) -> &[KeyframesRule] {
        &self.keyframes
    }

    /// The `@property` rule of a custom property.
    pub fn registered(&self, name: &str) -> Option<Arc<RegisteredProperty>> {
        self.registered.get(name).cloned()
    }

    /// Stylesheet-level findings: parse warnings and declarations (without `var()`) that do not map. Element-level
    /// findings (declarations with `var()`, `style=""`) are on each `ComputedStyle`.
    pub fn unsupported(&self) -> &[Unsupported] {
        &self.unsupported
    }

    fn parsed(&self, name: &str, value: &str) -> Parsed {
        let key = (name.to_string(), value.to_string());
        if let Some(hit) = self.cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
            return hit;
        }
        let parsed = parse_decl(name, value);
        if let Ok(mut c) = self.cache.lock() {
            if c.len() > CACHE_LIMIT {
                c.clear();
            }
            c.insert(key, parsed.clone());
        }
        parsed
    }

    fn cx_for(&self, style: &ComputedStyle, parent: Option<&ComputedStyle>, root_fs: f32) -> Cx {
        Cx {
            len: LengthCtx {
                font_size: style.font_size,
                root_font_size: root_fs,
                vw: self.viewport.0,
                vh: self.viewport.1,
                font: FontUnits::fallback(style.font_size),
            },
            parent_color: parent.map_or(Rgba::BLACK, |p| p.color),
            parent_weight: parent.map_or(400.0, |p| p.font_weight),
        }
    }

    fn apply_text(&self, style: &mut ComputedStyle, name: &str, value: &str, cx: &Cx) -> Result<(), String> {
        for item in self.parsed(&name.to_ascii_lowercase(), value)?.iter() {
            if let Action::Set(d) = &item.action {
                apply(style, d, cx)?;
            }
        }
        Ok(())
    }

    /// Lays one typed lightningcss property (a shorthand is expanded) over a computed style.
    pub fn apply_property(&self, style: &mut ComputedStyle, prop: &P<'static>) -> Result<(), String> {
        let cx = Cx { len: style.ctx, parent_color: style.color, parent_weight: style.font_weight };
        let mut longhands = Vec::new();
        expand(prop.clone(), &mut longhands);
        for l in longhands {
            apply(style, &Decl::Css(l), &cx)?;
        }
        Ok(())
    }

    /// The cascade for the whole document, with the css fallbacks for `ch`, `ex` and `cap`.
    pub fn resolve(&self, doc: &Document) -> StyleMap {
        self.resolve_with(doc, &mut |s| FontUnits::fallback(s.font_size))
    }

    /// `resolve`, with `measure` giving the units of a style's font.
    pub fn resolve_with(&self, doc: &Document, measure: Measure) -> StyleMap {
        let mut map = StyleMap::with_len(doc.len());
        if let Some(root) = doc.document_element() {
            self.resolve_into(doc, &mut map, root, 16.0, measure);
            resolve_quotes(doc, &mut map, root);
        }
        map
    }

    /// The cascade for an iframe's document (its document node is `document`) into `map`, with this engine's sheets.
    pub fn resolve_document(&self, doc: &Document, map: &mut StyleMap, document: NodeId, measure: Measure) {
        map.grow_to(doc.len());
        if let Some(root) = doc.document_element_of(document) {
            self.resolve_into(doc, map, root, 16.0, measure);
            resolve_quotes(doc, map, root);
        }
    }

    /// Re-resolves `node` and everything under it after a style or attribute change there.
    pub fn resolve_subtree(&self, doc: &Document, map: &mut StyleMap, node: NodeId) {
        map.grow_to(doc.len());
        let root_fs = doc.document_element().and_then(|r| map.get(r)).map_or(16.0, ComputedStyle::font_size);
        self.resolve_into(doc, map, node, root_fs, &mut |s| FontUnits::fallback(s.font_size));
    }

    /// Puts the animated values in force: above the normal declarations and below the `!important` ones. An element is
    /// cascaded again with everything under it when something can depend on the value; any other value is laid over the
    /// element's own style. Returns the elements cascaded again; the others that changed are the keys of `animated`.
    pub fn resolve_animated(&self, doc: &Document, map: &mut StyleMap, animated: &Animated, measure: Measure) -> Vec<NodeId> {
        let Some(root) = doc.document_element() else { return Vec::new() };
        let root_fs = map.get(root).map_or(16.0, ComputedStyle::font_size);
        let depended_on =
            |p: &P<'static>| longhand_of(p).is_none_or(|l| l.inherited() || matches!(l, Longhand::Display | Longhand::Position) || map.pinned.contains(&l));
        let starts: BTreeSet<NodeId> =
            animated.custom.keys().copied().chain(animated.values.iter().filter(|(_, v)| v.iter().any(depended_on)).map(|(&n, _)| n)).collect();
        let quotes = !starts.is_empty() && doc.flat_descendants(root).into_iter().any(|n| doc.is_pseudo(n) && self.has_quotes(doc, n));
        let mut cascaded = Vec::new();
        if quotes {
            self.resolve_over(doc, map, root, root_fs, animated, measure);
            resolve_quotes(doc, map, root);
            cascaded = doc.flat_descendants(root);
        } else {
            let inside = |n: NodeId| std::iter::successors(doc.parent(n), |&p| doc.parent(p)).any(|p| starts.contains(&p));
            for &node in starts.iter().filter(|&&n| !inside(n)) {
                self.resolve_over(doc, map, node, root_fs, animated, measure);
                cascaded.extend(doc.flat_descendants(node));
            }
        }
        cascaded.sort_unstable();
        cascaded.dedup();
        for (&node, values) in animated.values.iter().filter(|(n, _)| cascaded.binary_search(n).is_err()) {
            let Some(style) = map.get_mut(node) else { continue };
            for v in values {
                if let Err(why) = self.apply_property(style, v) {
                    ve_dom::diag::unsupported(v.property_id().name(), &v.value_to_css_string(printer()).unwrap_or_default(), &why);
                }
            }
        }
        cascaded
    }

    fn has_quotes(&self, doc: &Document, pseudo: NodeId) -> bool {
        let Some(of) = doc.parent(pseudo) else { return false };
        self.rules.iter().any(|r| {
            r.rule.decls.iter().any(|d| d.name == "content" && d.value.contains("quote")) && r.rule.selectors.match_specificity(doc, of, None).is_some()
        })
    }

    fn resolve_into(&self, doc: &Document, map: &mut StyleMap, start: NodeId, root_fs: f32, measure: Measure) {
        self.resolve_over(doc, map, start, root_fs, &Animated::default(), measure);
    }

    fn resolve_over(&self, doc: &Document, map: &mut StyleMap, start: NodeId, root_fs: f32, animated: &Animated, measure: Measure) {
        let mut root_fs = root_fs;
        let mut stack = vec![start];
        while let Some(n) = stack.pop() {
            if doc.element(n).is_none() {
                continue;
            }
            let parent_style = doc.parent(n).filter(|p| doc.element(*p).is_some()).and_then(|p| map.get(p)).cloned();
            let style = self.compute_element(doc, n, parent_style.as_ref(), root_fs, animated, &mut map.pinned, measure);
            if n == start && doc.parent(n).is_some_and(|p| matches!(doc.node(p).kind, ve_dom::NodeKind::Document)) {
                root_fs = style.font_size;
            }
            if let Some(slot) = map.get_mut(n) {
                *slot = style;
            }
            stack.extend(doc.flat_children(n).rev());
        }
    }

    #[allow(clippy::too_many_arguments, reason = "one element of the walk; every argument is the state of the walk")]
    fn compute_element(
        &self,
        doc: &Document,
        node: NodeId,
        parent: Option<&ComputedStyle>,
        root_fs: f32,
        animated: &Animated,
        pinned: &mut Vec<Longhand>,
        measure: Measure,
    ) -> ComputedStyle {
        // A pseudo-element matches through its originating element.
        let of = doc.is_pseudo(node).then(|| doc.parent(node)).flatten();
        let wanted = of.map(|_| if doc.tag(node) == Some("::before") { PseudoElement::Before } else { PseudoElement::After });
        let subject = of.unwrap_or(node);
        let inline: Vec<RawDecl> = doc.get_attribute(node, "style").map(parse_declarations).unwrap_or_default();
        let presentation: Vec<RawDecl> = size_hints(doc, node).into_iter().chain(svg_hints(doc, node)).chain(direction_hint(doc, node)).collect();
        let list_hint = list_hints(doc, node);

        let mut cands: Vec<Candidate> = Vec::new();
        for (i, d) in presentation.iter().enumerate() {
            cands.push(Candidate { key: (0, 0, 0, 0, i as u32), decl: d });
        }
        if let Some(d) = &list_hint {
            // Over the user agent's `ol` and `ul` rules, under every author rule.
            cands.push(Candidate { key: (rank(Origin::UserAgent, false), u32::MAX, u32::MAX, 0, 0), decl: d });
        }
        let mut undrawn: Vec<(&str, &str)> = Vec::new();
        for (ri, rr) in self.rules.iter().enumerate() {
            let missing = match (&rr.rule.pseudo, &wanted) {
                (None, None) => None,
                (Some(a), Some(b)) if a == b => None,
                (Some(PseudoElement::Undrawn(name)), None) => Some(name.as_str()),
                (Some(pseudo), None) if doc.pseudos(node).is_none() => Some(if *pseudo == PseudoElement::Before { "before" } else { "after" }),
                _ => continue,
            };
            let Some(spec) = rr.rule.selectors.match_specificity(doc, subject, None) else { continue };
            if let Some(name) = missing {
                if paints(doc, node, name, &rr.rule.decls) {
                    undrawn.push((name, &rr.rule.selectors.text));
                }
                continue;
            }
            for (di, d) in rr.rule.decls.iter().enumerate() {
                let layer = if d.important { u32::MAX - 1 - rr.layer } else { rr.layer };
                cands.push(Candidate { key: (rank(rr.origin, d.important), layer, spec, ri as u32, di as u32), decl: d });
            }
        }
        for (i, d) in inline.iter().enumerate() {
            cands.push(Candidate { key: (rank(Origin::Author, d.important), u32::MAX, u32::MAX, u32::MAX, i as u32), decl: d });
        }
        cands.sort_by_key(|c| c.key);
        if wanted.is_some() && cands.is_empty() {
            return ComputedStyle::default();
        }

        let custom =
            resolve_custom(parent.map(ComputedStyle::custom_map).as_ref(), &cands, &self.registered, animated.custom.get(&node).map_or(&[], Vec::as_slice));
        let mut style = ComputedStyle::default();
        if let Some(p) = parent {
            style.inherit_from(p);
        }
        style.custom = custom.clone();

        let label = element_label(doc, subject) + wanted.as_ref().map_or("", |_| doc.tag(node).unwrap_or(""));
        let (animated_decls, animated_items) = animated_items(animated.values.get(&node).map_or(&[], Vec::as_slice));
        let mut animated_work: Vec<(&RawDecl, Item)> = animated_items.into_iter().map(|(at, i)| (&animated_decls[at], i)).collect();
        let is_animated = |d: &RawDecl| animated_decls.iter().any(|a| std::ptr::eq(a, d));
        let mut work: Vec<(&RawDecl, Item)> = Vec::new();
        for c in &cands {
            if c.decl.important {
                work.append(&mut animated_work);
            }
            if c.decl.name.starts_with("--") {
                if c.decl.value.trim().to_ascii_lowercase().starts_with("revert") {
                    record(&mut style, &label, c.decl, "revert is not supported".to_string());
                }
                continue;
            }
            let Some(text) = substitute_vars(&c.decl.value, &custom) else { continue };
            match self.parsed(&c.decl.name, &text) {
                Ok(items) => {
                    for i in items.iter() {
                        // An animated value of this longhand must go through the cascade.
                        if let Some(l) = i.longhand.filter(|l| (c.decl.important || matches!(i.action, Action::Wide(Wide::Inherit, _))) && !pinned.contains(l))
                        {
                            pinned.push(l);
                        }
                        work.push((c.decl, i.clone()));
                    }
                }
                Err(reason) => record(&mut style, &label, c.decl, reason),
            }
        }
        work.append(&mut animated_work);

        let default = ComputedStyle::default();
        // These come first: the other lengths are read in the font they make.
        let first = |i: &Item| {
            matches!(
                i.longhand,
                Some(Longhand::FontSize | Longhand::FontFamily | Longhand::FontWeight | Longhand::FontStyle | Longhand::FontStretch | Longhand::Color)
            )
        };
        let parent_fs = parent.map_or(16.0, |p| p.font_size);
        for pass_one in [true, false] {
            let font_size = if pass_one { parent_fs } else { style.font_size };
            // `font-size` itself reads the parent's font.
            let font = match (pass_one, parent) {
                (false, _) => measure(&style),
                (true, Some(p)) => measure(p),
                (true, None) => FontUnits::fallback(font_size),
            };
            let cx = Cx {
                len: LengthCtx { font_size, root_font_size: root_fs, vw: self.viewport.0, vh: self.viewport.1, font },
                parent_color: parent.map_or(Rgba::BLACK, |p| p.color),
                parent_weight: parent.map_or(400.0, |p| p.font_weight),
            };
            for (decl, item) in work.iter().filter(|(_, i)| first(i) == pass_one) {
                let result = match &item.action {
                    Action::Set(d) => apply(&mut style, d, &cx),
                    Action::Wide(kind, l) => {
                        apply_wide(&mut style, *kind, *l, parent, &default);
                        Ok(())
                    }
                };
                match result {
                    Err(reason) if is_animated(decl) => ve_dom::diag::unsupported(&decl.name, &decl.value, &reason),
                    Err(reason) => record(&mut style, &label, decl, reason),
                    Ok(()) => {}
                }
            }
        }
        for (name, selector) in undrawn {
            if name == "marker" && style.display != Display::ListItem && !matches!(doc.tag(node), Some("li" | "summary")) {
                continue;
            }
            let found = RawDecl { name: format!("::{name}"), value: selector.to_string(), important: false };
            record(&mut style, &label, &found, "this pseudo-element is not drawn".to_string());
        }
        let font = measure(&style);
        style.ctx = LengthCtx { font_size: style.font_size, root_font_size: root_fs, vw: self.viewport.0, vh: self.viewport.1, font };
        zero_hidden_borders(&mut style);
        blockify(&mut style, parent);
        pair_overflow(&mut style);
        if let Content::Items(items) = &mut style.content {
            for item in items {
                if let ContentItem::Attr(name, fallback) = item {
                    *item = ContentItem::Text(doc.get_attribute(subject, name).map_or_else(|| fallback.clone(), str::to_string));
                }
            }
        }
        style
    }
}

/// Animated values as declarations of the cascade; each item names its declaration by index.
fn animated_items(values: &[P<'static>]) -> (Vec<RawDecl>, Vec<(usize, Item)>) {
    let mut decls = Vec::with_capacity(values.len());
    let mut items = Vec::with_capacity(values.len());
    for (at, v) in values.iter().enumerate() {
        decls.push(RawDecl { name: v.property_id().name().to_string(), value: v.value_to_css_string(printer()).unwrap_or_default(), important: false });
        let mut longhands = Vec::new();
        expand(v.clone(), &mut longhands);
        items.extend(longhands.into_iter().map(|l| (at, Item { longhand: longhand_of(&l), action: Action::Set(Decl::Css(l)) })));
    }
    (decls, items)
}

/// Whether Chrome would put ink on the page for a pseudo-element rule that no box is made for. A still frame has no
/// selection and no scrollbar; a placeholder needs the attribute. A marker needs a list item, which the computed style says.
fn paints(doc: &Document, node: NodeId, name: &str, decls: &[RawDecl]) -> bool {
    match name {
        "selection" | "backdrop" => false,
        "placeholder" => doc.get_attribute(node, "placeholder").is_some(),
        "before" | "after" => decls.iter().any(|d| d.name == "content"),
        n => !n.starts_with("-webkit-scrollbar") && !n.starts_with("-webkit-resizer"),
    }
}

/// `open-quote` and `close-quote` as the marks of their depth, counted in document order (the English marks of `quotes: auto`).
fn resolve_quotes(doc: &Document, map: &mut StyleMap, root: NodeId) {
    let mut depth = 0usize;
    for n in doc.flat_descendants(root) {
        if !doc.is_pseudo(n) {
            continue;
        }
        let Some(style) = map.get_mut(n) else { continue };
        let auto = style.quotes == Quotes::Auto;
        let Content::Items(items) = &mut style.content else { continue };
        if !items.iter().any(|i| matches!(i, ContentItem::Quote(_))) {
            continue;
        }
        let foreign = std::iter::successors(Some(n), |&a| doc.parent(a))
            .find_map(|a| doc.get_attribute(a, "lang"))
            .filter(|l| !l.is_empty() && !l.to_ascii_lowercase().starts_with("en"));
        for item in items {
            let ContentItem::Quote(mark) = *item else { continue };
            let glyph = match mark {
                QuoteMark::Open | QuoteMark::NoOpen => {
                    let g = if depth == 0 { "\u{201c}" } else { "\u{2018}" };
                    depth += 1;
                    (mark == QuoteMark::Open).then_some(g)
                }
                QuoteMark::Close | QuoteMark::NoClose if depth > 0 => {
                    depth -= 1;
                    (mark == QuoteMark::Close).then_some(if depth == 0 { "\u{201d}" } else { "\u{2019}" })
                }
                QuoteMark::Close | QuoteMark::NoClose => None,
            };
            let glyph = glyph.filter(|_| auto);
            if let (Some(_), Some(lang)) = (glyph, foreign) {
                ve_dom::diag::unsupported("quotes", lang, "only the English quote marks are drawn");
            }
            *item = ContentItem::Text(glyph.unwrap_or("").to_string());
        }
    }
}

fn apply_wide(style: &mut ComputedStyle, kind: Wide, l: Longhand, parent: Option<&ComputedStyle>, default: &ComputedStyle) {
    let from_parent = match kind {
        Wide::Inherit => true,
        Wide::Initial => false,
        Wide::Unset => l.inherited(),
    };
    match (from_parent, parent) {
        (true, Some(p)) => style.copy_longhand(p, l),
        (true, None) | (false, _) => style.copy_longhand(default, l),
    }
}

fn record(style: &mut ComputedStyle, label: &str, decl: &RawDecl, reason: String) {
    let u = Unsupported { element: label.to_string(), property: decl.name.clone(), value: decl.value.clone(), reason, warning: false };
    if !style.unsupported.contains(&u) {
        ve_dom::diag::record(u.clone());
        style.unsupported.push(u);
    }
}

/// One axis cannot scroll while the other stays `visible` or `clip`: that one then computes to `auto` or `hidden`.
fn pair_overflow(style: &mut ComputedStyle) {
    let plain = |o: Overflow| matches!(o, Overflow::Visible | Overflow::Clip);
    if plain(style.overflow_x) == plain(style.overflow_y) {
        return;
    }
    let scrolls = |o: Overflow| match o {
        Overflow::Visible => Overflow::Auto,
        Overflow::Clip => Overflow::Hidden,
        other => other,
    };
    style.overflow_x = scrolls(style.overflow_x);
    style.overflow_y = scrolls(style.overflow_y);
}

/// CSS Display 3 section 2.7: the root, an absolutely positioned box and a flex or grid item are block-level.
fn blockify(style: &mut ComputedStyle, parent: Option<&ComputedStyle>) {
    let in_flex_or_grid = parent.is_some_and(|p| matches!(p.display, Display::Flex | Display::Grid | Display::InlineFlex | Display::InlineGrid));
    style.in_flex_or_grid = in_flex_or_grid;
    style.specified_inline = matches!(style.display, Display::Inline | Display::InlineBlock | Display::InlineFlex | Display::InlineGrid | Display::InlineTable);
    if !(parent.is_none() || in_flex_or_grid || matches!(style.position, Position::Absolute | Position::Fixed)) {
        return;
    }
    style.display = match style.display {
        Display::Inline | Display::InlineBlock => Display::Block,
        Display::InlineFlex => Display::Flex,
        Display::InlineGrid => Display::Grid,
        Display::InlineTable => Display::Table,
        other => other,
    };
}

fn zero_hidden_borders(style: &mut ComputedStyle) {
    let hidden = |s: BorderStyle| matches!(s, BorderStyle::None | BorderStyle::Hidden);
    if hidden(style.border_top_style) {
        style.border_top_width = 0.0;
    }
    if hidden(style.border_right_style) {
        style.border_right_width = 0.0;
    }
    if hidden(style.border_bottom_style) {
        style.border_bottom_width = 0.0;
    }
    if hidden(style.border_left_style) {
        style.border_left_width = 0.0;
    }
}

fn element_label(doc: &Document, node: NodeId) -> String {
    let mut s = doc.tag(node).unwrap_or("?").to_string();
    if let Some(id) = doc.get_attribute(node, "id").filter(|i| !i.is_empty()) {
        s.push('#');
        s.push_str(id);
    }
    if let Some(cls) = doc.get_attribute(node, "class") {
        for c in cls.split_whitespace() {
            s.push('.');
            s.push_str(c);
        }
    }
    s
}

/// One `ComputedStyle` per `NodeId` (text and comment nodes get a default one).
#[derive(Clone, Debug, Default)]
pub struct StyleMap {
    styles: Vec<ComputedStyle>,
    /// The longhands some element declares `!important` or `inherit`.
    pinned: Vec<Longhand>,
}

impl StyleMap {
    pub fn grow_to(&mut self, n: usize) {
        if self.styles.len() < n {
            self.styles.resize(n, ComputedStyle::default());
        }
    }

    pub fn with_len(n: usize) -> Self {
        StyleMap { styles: vec![ComputedStyle::default(); n], pinned: Vec::new() }
    }

    pub fn get(&self, id: NodeId) -> Option<&ComputedStyle> {
        self.styles.get(id.index())
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut ComputedStyle> {
        self.styles.get_mut(id.index())
    }

    /// Every element-level finding of the document, each (property, value, reason) once.
    pub fn unsupported(&self) -> Vec<Unsupported> {
        let mut out: Vec<Unsupported> = Vec::new();
        for s in &self.styles {
            for u in s.unsupported() {
                if !out.iter().any(|o| o.property == u.property && o.value == u.value && o.reason == u.reason) {
                    out.push(u.clone());
                }
            }
        }
        out
    }
}

/// The svg presentation attributes that are drawn from a computed style. The others reach the svg parser as they are written.
const PRESENTATION: [&str; 32] = [
    "clip-path",
    "color",
    "display",
    "dominant-baseline",
    "fill",
    "fill-opacity",
    "fill-rule",
    "filter",
    "font-family",
    "font-size",
    "font-stretch",
    "font-style",
    "font-variation-settings",
    "font-weight",
    "letter-spacing",
    "mask",
    "opacity",
    "paint-order",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "text-anchor",
    "text-decoration",
    "visibility",
    "word-spacing",
];

/// The presentation attributes of an svg element: below every author rule, so a
/// specified `none` turns them off. The `transform` attribute has svg syntax and its own origin, so it enters as the matrix
/// usvg reads; the outer `<svg>` keeps its attribute for its own picture.
fn svg_hints(doc: &Document, node: NodeId) -> Vec<RawDecl> {
    let Some(el) = doc.element(node).filter(|e| e.namespace == ve_dom::Namespace::Svg) else { return Vec::new() };
    let outer = el.tag == "svg" && doc.parent(node).and_then(|p| doc.element(p)).is_none_or(|p| p.namespace != ve_dom::Namespace::Svg);
    let value = |name: &str, v: &str| match name {
        // A length in an attribute may leave out `px`.
        "font-size" | "letter-spacing" | "word-spacing" if v.parse::<f32>().is_ok() => format!("{v}px"),
        _ => v.to_string(),
    };
    let mut out: Vec<RawDecl> = PRESENTATION
        .iter()
        .filter_map(|n| doc.get_attribute(node, n).map(|v| RawDecl { name: (*n).to_string(), value: value(n, v.trim()), important: false }))
        .collect();
    if !outer && let Some(m) = doc.get_attribute(node, "transform").and_then(svg_transform) {
        let [a, b, c, d, e, f] = m;
        out.push(RawDecl { name: "transform".into(), value: format!("matrix({a}, {b}, {c}, {d}, {e}, {f})"), important: false });
    }
    out
}

/// The matrix of an svg `transform` attribute, as `[a, b, c, d, e, f]`.
pub fn svg_transform(value: &str) -> Option<[f32; 6]> {
    let t: svgtypes::Transform = value.parse().ok()?;
    Some([t.a, t.b, t.c, t.d, t.e, t.f].map(|v| v as f32))
}

/// The `width` and `height` attributes of an image, video, canvas or svg, as the presentational hints they are: below every author rule.
fn size_hints(doc: &Document, node: NodeId) -> Vec<RawDecl> {
    if !matches!(doc.tag(node), Some("img" | "video" | "canvas" | "svg")) {
        return Vec::new();
    }
    ["width", "height"]
        .iter()
        .filter_map(|n| {
            let v = doc.get_attribute(node, n)?.trim();
            let value = if v.ends_with('%') { v.to_string() } else { format!("{}px", v.trim_end_matches("px")) };
            v.trim_end_matches(['%', 'p', 'x']).parse::<f32>().ok().map(|_| RawDecl { name: (*n).to_string(), value, important: false })
        })
        .collect()
}

fn direction_hint(doc: &Document, node: NodeId) -> Option<RawDecl> {
    let dir = doc.get_attribute(node, "dir")?;
    let value = ["rtl", "ltr"].into_iter().find(|v| dir.trim().eq_ignore_ascii_case(v))?;
    Some(RawDecl { name: "direction".into(), value: value.into(), important: false })
}

fn list_hints(doc: &Document, node: NodeId) -> Option<RawDecl> {
    let tag = doc.tag(node).filter(|t| matches!(*t, "ol" | "ul" | "li"))?;
    let kind = doc.get_attribute(node, "type")?;
    let value = match kind {
        "1" if tag != "ul" => "decimal",
        "a" if tag != "ul" => "lower-alpha",
        "A" if tag != "ul" => "upper-alpha",
        "i" if tag != "ul" => "lower-roman",
        "I" if tag != "ul" => "upper-roman",
        k if tag != "ol" => ["disc", "circle", "square", "none"].into_iter().find(|v| k.eq_ignore_ascii_case(v))?,
        _ => return None,
    };
    Some(RawDecl { name: "list-style-type".into(), value: value.into(), important: false })
}
