//! CSS parsing (lightningcss), selector matching (selectors) and the cascade, for the MVP property subset.
//! A property outside the subset is never dropped silently: it is recorded in `ComputedStyle::unsupported`.

mod cascade;
mod color;
mod property;

pub use cascade::{StyleEngine, StyleSources, collect_style_sources, scan_inline_style_names, scan_property_names};
pub use color::Rgba;
pub use property::{Property, PropertyClass, classify_property};

use std::collections::BTreeMap;
use ve_dom::{Document, NodeId};

#[derive(Debug, thiserror::Error)]
pub enum StyleError {
    #[error("css parse error: {0}")]
    Parse(String),
    #[error("selector error: {0}")]
    Selector(String),
    #[error("not implemented yet: {0}")]
    NotImplemented(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Percent(f32),
    Em(f32),
    Rem(f32),
    Vw(f32),
    Vh(f32),
    Auto,
}

/// A resolved declaration value. `Raw` carries what the cascade could not type yet (the css text).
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
    custom: BTreeMap<String, String>,
    unsupported: Vec<String>,
}

impl ComputedStyle {
    pub fn get(&self, p: Property) -> Option<&Value> {
        self.values.get(&p)
    }

    pub fn set(&mut self, p: Property, v: Value) {
        self.values.insert(p, v);
    }

    pub fn custom(&self, name: &str) -> Option<&str> {
        self.custom.get(name).map(String::as_str)
    }

    pub fn set_custom(&mut self, name: &str, value: &str) {
        self.custom.insert(name.to_string(), value.to_string());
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
}

/// One `ComputedStyle` per `NodeId` (text and comment nodes get an empty one).
#[derive(Clone, Debug, Default)]
pub struct StyleMap {
    styles: Vec<ComputedStyle>,
}

impl StyleMap {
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

/// A parsed selector list. `query_selector_all` is the one entry point the JS ops use.
#[derive(Clone, Debug)]
pub struct SelectorList {
    pub text: String,
}

impl SelectorList {
    pub fn parse(text: &str) -> Result<Self, StyleError> {
        Ok(SelectorList { text: text.to_string() })
    }

    pub fn matches(&self, _doc: &Document, _node: NodeId) -> Result<bool, StyleError> {
        Err(StyleError::NotImplemented("selector matching (implement selectors::Element for a NodeId wrapper)"))
    }
}

pub fn query_selector_all(doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, StyleError> {
    let list = SelectorList::parse(selector)?;
    let mut out = Vec::new();
    for n in doc.descendants(scope) {
        if n != scope && doc.element(n).is_some() && list.matches(doc, n)? {
            out.push(n);
        }
    }
    Ok(out)
}
