//! CSS parsing (lightningcss), selector matching (selectors) and the cascade, for the MVP property subset.
//! A property outside the subset is never dropped silently: it is recorded in `ComputedStyle::unsupported`.

mod cascade;
mod color;
mod compute;
pub mod inline;
mod property;
mod selector;
mod sheet;
mod text;
mod value;
pub mod typed;

pub use cascade::{StyleEngine, StyleSources, collect_style_sources, scan_inline_style_names, scan_property_names, substitute_vars};
pub use color::Rgba;
pub use property::{Property, PropertyClass, classify_property};
pub use selector::{SelectorList, matches_in_scope, query_selector, query_selector_all};
pub use sheet::{FontFaceRule, FontSource, ParsedSheet, parse_sheet};
pub use text::{RawDecl, parse_declarations};
pub use value::{Dim, LengthCtx, eval_dim, normalize_lengths, parse_color, parse_length, parse_number};

use std::collections::BTreeMap;
use std::sync::Arc;
use ve_dom::NodeId;

#[derive(Debug, thiserror::Error)]
pub enum StyleError {
    #[error("css parse error: {0}")]
    Parse(String),
    #[error("selector error: {0}")]
    Selector(String),
    #[error("not implemented yet: {0}")]
    NotImplemented(&'static str),
}

/// A computed length. Relative units are already pixels; `Percent` and `Calc` still need the containing block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Percent(f32),
    Em(f32),
    Rem(f32),
    Vw(f32),
    Vh(f32),
    Auto,
    /// `px + pct%` of the containing block (a `calc()` that mixes the two).
    Calc { px: f32, pct: f32 },
}

impl Length {
    /// Pixels against `basis` (the containing block size) for the definite forms. `Auto` and the unresolved units give `None`.
    pub fn resolve(self, basis: f32) -> Option<f32> {
        match self {
            Length::Px(v) => Some(v),
            Length::Percent(p) => Some(p / 100.0 * basis),
            Length::Calc { px, pct } => Some(px + pct / 100.0 * basis),
            _ => None,
        }
    }
}

/// A resolved declaration value. See `compute.rs` for the form each property takes.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Keyword(String),
    Number(f32),
    Length(Length),
    Color(Rgba),
    List(Vec<Value>),
    Raw(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Declaration {
    pub property: Property,
    pub value: Value,
    pub important: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ComputedStyle {
    values: BTreeMap<Property, Value>,
    custom: Arc<BTreeMap<String, String>>,
    unsupported: Vec<String>,
}

impl ComputedStyle {
    pub fn get(&self, p: Property) -> Option<&Value> {
        self.values.get(&p)
    }

    pub fn set(&mut self, p: Property, v: Value) {
        self.values.insert(p, v);
    }

    pub fn remove(&mut self, p: Property) {
        self.values.remove(&p);
    }

    pub fn custom(&self, name: &str) -> Option<&str> {
        self.custom.get(name).map(String::as_str)
    }

    pub fn set_custom(&mut self, name: &str, value: &str) {
        Arc::make_mut(&mut self.custom).insert(name.to_string(), value.to_string());
    }

    pub fn custom_map(&self) -> Arc<BTreeMap<String, String>> {
        self.custom.clone()
    }

    pub(crate) fn set_custom_map(&mut self, m: Arc<BTreeMap<String, String>>) {
        self.custom = m;
    }

    pub fn unsupported(&self) -> &[String] {
        &self.unsupported
    }

    pub fn record_unsupported(&mut self, name: &str) {
        if !self.unsupported.iter().any(|n| n == name) {
            self.unsupported.push(name.to_string());
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Property, &Value)> {
        self.values.iter()
    }

    pub fn color(&self, p: Property) -> Option<Rgba> {
        match self.get(p) {
            Some(Value::Color(c)) => Some(*c),
            _ => None,
        }
    }

    pub fn length(&self, p: Property) -> Option<Length> {
        match self.get(p) {
            Some(Value::Length(l)) => Some(*l),
            _ => None,
        }
    }

    pub fn number(&self, p: Property) -> Option<f32> {
        match self.get(p) {
            Some(Value::Number(n)) => Some(*n),
            _ => None,
        }
    }

    pub fn keyword(&self, p: Property) -> Option<&str> {
        match self.get(p) {
            Some(Value::Keyword(k)) => Some(k.as_str()),
            _ => None,
        }
    }

    pub fn raw(&self, p: Property) -> Option<&str> {
        match self.get(p) {
            Some(Value::Raw(r)) => Some(r.as_str()),
            _ => None,
        }
    }

    /// Computed `font-size` in pixels (16 when unset).
    pub fn font_size(&self) -> f32 {
        match self.length(Property::FontSize) {
            Some(Length::Px(v)) => v,
            _ => 16.0,
        }
    }
}

/// One `ComputedStyle` per `NodeId` (text and comment nodes get an empty one).
#[derive(Clone, Debug, Default)]
pub struct StyleMap {
    styles: Vec<ComputedStyle>,
}

impl StyleMap {
    pub fn grow_to(&mut self, n: usize) {
        if self.styles.len() < n {
            self.styles.resize(n, ComputedStyle::default());
        }
    }

    pub fn with_len(n: usize) -> Self {
        StyleMap { styles: vec![ComputedStyle::default(); n] }
    }

    pub fn get(&self, id: NodeId) -> Option<&ComputedStyle> {
        self.styles.get(id.index())
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut ComputedStyle> {
        self.styles.get_mut(id.index())
    }

    /// Every unsupported property name seen on any node, once.
    pub fn unsupported(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in &self.styles {
            for n in s.unsupported() {
                if !out.contains(n) {
                    out.push(n.clone());
                }
            }
        }
        out
    }
}
