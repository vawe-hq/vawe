//! Selector parsing and matching on the arena DOM, through the `selectors` crate.
//! The `Element` impl follows the scraper crate's (MIT/Apache) shape.

use std::fmt;

use cssparser::ToCss;
use precomputed_hash::PrecomputedHash;
use selectors::SelectorList as RawList;
use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::context::{MatchingContext, MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode, SelectorCaches};
use selectors::matching::matches_selector;
use selectors::parser::{self, ParseRelative, SelectorParseErrorKind};
use selectors::{Element, OpaqueElement};
use ve_dom::{Document, NodeId, NodeKind};

use crate::StyleError;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CssStr(pub String);

impl<'a> From<&'a str> for CssStr {
    fn from(s: &'a str) -> Self {
        CssStr(s.to_string())
    }
}

impl ToCss for CssStr {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        dest.write_str(&self.0)
    }
}

impl PrecomputedHash for CssStr {
    fn precomputed_hash(&self) -> u32 {
        let mut h: u32 = 2166136261;
        for b in self.0.bytes() {
            h = (h ^ b as u32).wrapping_mul(16777619);
        }
        h
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttrValue(pub String);

impl<'a> From<&'a str> for AttrValue {
    fn from(s: &'a str) -> Self {
        AttrValue(s.to_string())
    }
}

impl AsRef<str> for AttrValue {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl ToCss for AttrValue {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        cssparser::serialize_string(&self.0, dest)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Impl;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateClass {
    /// What a person does to a page: nobody does it to a film.
    Never(&'static str),
    Link(&'static str),
}

impl StateClass {
    const ALL: [StateClass; 11] = [
        StateClass::Never("hover"),
        StateClass::Never("active"),
        StateClass::Never("focus"),
        StateClass::Never("focus-visible"),
        StateClass::Never("focus-within"),
        StateClass::Never("visited"),
        StateClass::Never("target"),
        StateClass::Never("autofill"),
        StateClass::Never("fullscreen"),
        StateClass::Link("link"),
        StateClass::Link("any-link"),
    ];

    fn name(self) -> &'static str {
        match self {
            StateClass::Never(name) | StateClass::Link(name) => name,
        }
    }
}

impl parser::NonTSPseudoClass for StateClass {
    fn is_active_or_hover(&self) -> bool {
        false
    }
    fn is_user_action_state(&self) -> bool {
        false
    }
}

impl ToCss for StateClass {
    fn to_css<W: fmt::Write>(&self, dest: &mut W) -> fmt::Result {
        write!(dest, ":{}", self.name())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPseudoElement {}

impl parser::PseudoElement for NoPseudoElement {}

impl ToCss for NoPseudoElement {
    fn to_css<W: fmt::Write>(&self, _dest: &mut W) -> fmt::Result {
        Ok(())
    }
}

impl parser::SelectorImpl for Impl {
    type ExtraMatchingData<'a> = ();
    type AttrValue = AttrValue;
    type Identifier = CssStr;
    type LocalName = CssStr;
    type NamespaceUrl = CssStr;
    type NamespacePrefix = CssStr;
    type BorrowedNamespaceUrl = CssStr;
    type BorrowedLocalName = CssStr;
    type NonTSPseudoClass = StateClass;
    type PseudoElement = NoPseudoElement;
}

struct SelParser;

impl<'i> parser::Parser<'i> for SelParser {
    type Impl = Impl;
    type Error = SelectorParseErrorKind;

    fn parse_is_and_where(&self) -> bool {
        true
    }

    fn parse_has(&self) -> bool {
        true
    }

    fn parse_nth_child_of(&self) -> bool {
        true
    }

    fn parse_non_ts_pseudo_class(&self, name: &str) -> Result<StateClass, cssparser::ParseError<SelectorParseErrorKind>> {
        StateClass::ALL
            .into_iter()
            .find(|c| c.name().eq_ignore_ascii_case(name))
            .ok_or_else(|| cssparser::ParseError::custom(SelectorParseErrorKind::UnsupportedPseudoClassOrElement))
    }
}

/// A parsed selector list. `query_selector_all` and the cascade both match through it.
#[derive(Clone, Debug)]
pub struct SelectorList {
    pub text: String,
    list: RawList<Impl>,
}

impl SelectorList {
    pub fn parse(text: &str) -> Result<Self, StyleError> {
        let mut parser = cssparser::Parser::new(text);
        let list = RawList::parse(&SelParser, &mut parser, ParseRelative::No).map_err(|e| StyleError::Selector(format!("{e:?}")))?;
        Ok(SelectorList { text: text.to_string(), list })
    }

    /// The highest specificity among the selectors of the list that match `node`, or `None` when none matches.
    pub fn match_specificity(&self, doc: &Document, node: NodeId, scope: Option<NodeId>) -> Option<u32> {
        doc.element(node)?;
        let el = El { doc, id: node };
        let mut caches = SelectorCaches::default();
        let mut ctx = MatchingContext::new(MatchingMode::Normal, None, &mut caches, QuirksMode::NoQuirks, NeedsSelectorFlags::No, MatchingForInvalidation::No);
        ctx.scope_element = scope.map(|s| El { doc, id: s }.opaque());
        let mut best: Option<u32> = None;
        for sel in self.list.slice() {
            if matches_selector(sel, 0, None, el, &mut ctx) {
                best = Some(best.map_or(sel.specificity(), |b| b.max(sel.specificity())));
            }
        }
        best
    }

    pub fn matches(&self, doc: &Document, node: NodeId) -> Result<bool, StyleError> {
        Ok(self.match_specificity(doc, node, None).is_some())
    }
}

/// `element.matches(sel)` with `scope` as `:scope`.
pub fn matches_in_scope(list: &SelectorList, doc: &Document, node: NodeId, scope: NodeId) -> bool {
    list.match_specificity(doc, node, Some(scope)).is_some()
}

pub fn query_selector_all(doc: &Document, scope: NodeId, selector: &str) -> Result<Vec<NodeId>, StyleError> {
    let list = SelectorList::parse(selector)?;
    let mut out = Vec::new();
    for n in doc.descendants(scope) {
        if n != scope && matches_in_scope(&list, doc, n, scope) {
            out.push(n);
        }
    }
    Ok(out)
}

pub fn query_selector(doc: &Document, scope: NodeId, selector: &str) -> Result<Option<NodeId>, StyleError> {
    Ok(query_selector_all(doc, scope, selector)?.into_iter().next())
}

#[derive(Clone, Copy)]
struct El<'a> {
    doc: &'a Document,
    id: NodeId,
}

impl fmt::Debug for El<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "El({:?})", self.id)
    }
}

impl<'a> El<'a> {
    fn sibling_elements(&self, forward: bool) -> Option<El<'a>> {
        let parent = self.doc.parent(self.id)?;
        let kids = self.doc.children(parent);
        let pos = kids.iter().position(|&k| k == self.id)?;
        let found: Option<&NodeId> = if forward {
            kids[pos + 1..].iter().find(|&&k| self.doc.element(k).is_some())
        } else {
            kids[..pos].iter().rev().find(|&&k| self.doc.element(k).is_some())
        };
        found.map(|&id| El { doc: self.doc, id })
    }
}

impl Element for El<'_> {
    type Impl = Impl;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self.doc.node(self.id))
    }

    fn parent_element(&self) -> Option<Self> {
        let p = self.doc.parent(self.id)?;
        self.doc.element(p).map(|_| El { doc: self.doc, id: p })
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.sibling_elements(false)
    }

    fn next_sibling_element(&self) -> Option<Self> {
        self.sibling_elements(true)
    }

    fn first_element_child(&self) -> Option<Self> {
        self.doc.children(self.id).iter().find(|&&c| self.doc.element(c).is_some()).map(|&id| El { doc: self.doc, id })
    }

    fn is_html_element_in_html_document(&self) -> bool {
        self.doc.element(self.id).is_some_and(|e| e.namespace == ve_dom::Namespace::Html)
    }

    fn has_local_name(&self, name: &CssStr) -> bool {
        self.doc.tag(self.id).is_some_and(|t| t.eq_ignore_ascii_case(&name.0))
    }

    fn has_namespace(&self, _ns: &CssStr) -> bool {
        true
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.doc.tag(self.id) == other.doc.tag(other.id)
    }

    fn attr_matches(&self, _ns: &NamespaceConstraint<&CssStr>, local_name: &CssStr, operation: &AttrSelectorOperation<&AttrValue>) -> bool {
        self.doc.element(self.id).is_some_and(|e| e.attrs.iter().any(|a| a.name.eq_ignore_ascii_case(&local_name.0) && operation.eval_str(&a.value)))
    }

    fn match_non_ts_pseudo_class(&self, pc: &StateClass, _context: &mut MatchingContext<'_, Impl>) -> bool {
        match pc {
            StateClass::Never(_) => false,
            StateClass::Link(_) => self.is_link(),
        }
    }

    fn match_pseudo_element(&self, pe: &NoPseudoElement, _context: &mut MatchingContext<Impl>) -> bool {
        match *pe {}
    }

    fn apply_selector_flags(&self, _flags: selectors::matching::ElementSelectorFlags) {}

    fn is_link(&self) -> bool {
        self.doc.tag(self.id) == Some("a") && self.doc.get_attribute(self.id, "href").is_some()
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(&self, id: &CssStr, case: CaseSensitivity) -> bool {
        self.doc.get_attribute(self.id, "id").is_some_and(|v| case.eq(id.0.as_bytes(), v.as_bytes()))
    }

    fn has_class(&self, name: &CssStr, case: CaseSensitivity) -> bool {
        self.doc.get_attribute(self.id, "class").is_some_and(|v| v.split_ascii_whitespace().any(|c| case.eq(name.0.as_bytes(), c.as_bytes())))
    }

    fn has_custom_state(&self, _name: &CssStr) -> bool {
        false
    }

    fn imported_part(&self, _name: &CssStr) -> Option<CssStr> {
        None
    }

    fn is_part(&self, _name: &CssStr) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        !self.doc.children(self.id).iter().any(|&c| match &self.doc.node(c).kind {
            NodeKind::Element(_) => true,
            NodeKind::Text(t) => !t.is_empty(),
            _ => false,
        })
    }

    fn is_root(&self) -> bool {
        self.doc.parent(self.id).is_some_and(|p| matches!(self.doc.node(p).kind, ve_dom::NodeKind::Document))
    }

    fn add_element_unique_hashes(&self, _filter: &mut BloomFilter) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_class_descendant_and_structural() {
        let doc = Document::parse("<body><div class='a b'><p id=x><span>1</span><span>2</span></p></div></body>");
        let sel = |s: &str| query_selector_all(&doc, doc.root(), s).unwrap().len();
        assert_eq!(sel(".a .b span"), 0);
        assert_eq!(sel(".a p span"), 2);
        assert_eq!(sel("div.b > p#x"), 1);
        assert_eq!(sel("span:first-child"), 1);
        assert_eq!(sel("span:nth-child(2)"), 1);
        assert_eq!(sel("div:not(.c) span, nothing"), 2);
        assert_eq!(sel(":root"), 1);
        assert_eq!(sel("[id=x]"), 1);
        assert_eq!(sel("p :nth-child(odd of span)"), 1);
        assert_eq!(sel("p :nth-last-child(1 of :not(p))"), 1);
        assert_eq!(sel("p:hover"), 0);
        assert_eq!(sel("p, p:hover, a:focus-visible"), 1);
        assert_eq!(sel("p:not(:hover)"), 1);
        assert!(SelectorList::parse("a[").is_err());
    }

    #[test]
    fn specificity_orders() {
        let doc = Document::parse("<body><p id=x class=c>");
        let p = doc.get_element_by_id("x").unwrap();
        let a = SelectorList::parse("p").unwrap().match_specificity(&doc, p, None).unwrap();
        let b = SelectorList::parse(".c").unwrap().match_specificity(&doc, p, None).unwrap();
        let c = SelectorList::parse("#x").unwrap().match_specificity(&doc, p, None).unwrap();
        assert!(a < b && b < c);
    }
}
