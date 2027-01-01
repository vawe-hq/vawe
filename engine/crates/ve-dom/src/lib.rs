//! Arena DOM. Nodes are plain data addressed by `NodeId`; no reference counting, no interior mutability.
//! Every mutation bumps `Document::version()` so downstream caches (style, layout) know to rebuild.

pub mod api;
pub mod contain;
pub mod diag;

use html5ever::tendril::TendrilSink;
use html5ever::{ParseOpts, QualName, ns, parse_document, parse_fragment};
use markup5ever_rcdom::{Handle, NodeData, RcDom};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

impl NodeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Namespace {
    Html,
    Svg,
    MathMl,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct Element {
    pub tag: String,
    pub namespace: Namespace,
    pub attrs: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub enum NodeKind {
    Document,
    Element(Element),
    Text(String),
    Comment(String),
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// The `::before` and `::after` of an element: its children for style, layout and animation, not for the DOM.
    pub pseudos: Option<[NodeId; 2]>,
}

#[derive(Clone, Debug)]
pub struct Document {
    nodes: Vec<Node>,
    version: u64,
    /// `<style>` elements rewritten through the CSSOM: the text they had then, and the sheet now.
    sheet_rules: std::collections::BTreeMap<u32, (String, String)>,
    /// Natural size of replaced elements the renderer measured (a `<video>` stream), by node index.
    intrinsic: std::collections::BTreeMap<u32, (f32, f32)>,
    /// The document node of each `<iframe>` that has one, by iframe node index. Its nodes share this arena.
    frames: std::collections::BTreeMap<u32, NodeId>,
    generate_pseudos: bool,
    /// The `content` fragment of each `<template>`, by template node index. Its nodes are in no document.
    templates: std::collections::BTreeMap<u32, NodeId>,
}

impl Default for Document {
    fn default() -> Self {
        Self::empty()
    }
}

impl Document {
    pub fn empty() -> Self {
        Document {
            nodes: vec![Node { kind: NodeKind::Document, parent: None, children: vec![], pseudos: None }],
            version: 0,
            sheet_rules: Default::default(),
            intrinsic: Default::default(),
            frames: Default::default(),
            templates: Default::default(),
            generate_pseudos: false,
        }
    }

    pub fn parse(html: &str) -> Document {
        let dom = parse_document(RcDom::default(), ParseOpts::default()).one(html);
        let mut doc = Document::empty();
        for child in dom.document.children.borrow().iter() {
            doc.import(child, NodeId(0));
        }
        doc.version = 0;
        doc
    }

    pub fn root(&self) -> NodeId {
        NodeId(0)
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// The css of a `<style>` element: its text, or what `insertRule` and `deleteRule` made of it since the text last changed.
    pub fn sheet_text(&self, id: NodeId) -> String {
        let text = self.text_content(id);
        match self.sheet_rules.get(&id.0) {
            Some((of, rules)) if *of == text => rules.clone(),
            _ => text,
        }
    }

    pub fn set_sheet_text(&mut self, id: NodeId, css: String) {
        self.sheet_rules.insert(id.0, (self.text_content(id), css));
        self.changed(id);
    }

    pub fn intrinsic_size(&self, id: NodeId) -> Option<(f32, f32)> {
        self.intrinsic.get(&id.0).copied()
    }

    /// Bumps the version when the size is new, so the layout of the old size is not reused.
    pub fn set_intrinsic_size(&mut self, id: NodeId, size: (f32, f32)) {
        if self.intrinsic.insert(id.0, size) != Some(size) {
            self.version += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.node(id).parent
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.node(id).children
    }

    pub fn element(&self, id: NodeId) -> Option<&Element> {
        match &self.node(id).kind {
            NodeKind::Element(e) => Some(e),
            _ => None,
        }
    }

    pub fn tag(&self, id: NodeId) -> Option<&str> {
        self.element(id).map(|e| e.tag.as_str())
    }

    pub fn document_element(&self) -> Option<NodeId> {
        self.document_element_of(self.root())
    }

    pub fn head(&self) -> Option<NodeId> {
        self.child_by_tag(self.document_element()?, "head")
    }

    pub fn body(&self) -> Option<NodeId> {
        self.child_by_tag(self.document_element()?, "body")
    }

    /// The root element of `document`: this document's root or an iframe's document.
    pub fn document_element_of(&self, document: NodeId) -> Option<NodeId> {
        self.children(document).iter().copied().find(|&c| self.element(c).is_some())
    }

    pub fn head_of(&self, document: NodeId) -> Option<NodeId> {
        self.child_by_tag(self.document_element_of(document)?, "head")
    }

    pub fn body_of(&self, document: NodeId) -> Option<NodeId> {
        self.child_by_tag(self.document_element_of(document)?, "body")
    }

    /// The document node at the top of `id`'s tree; the main document for a node in no document.
    pub fn owner_document(&self, id: NodeId) -> NodeId {
        let top = std::iter::successors(Some(id), |&n| self.parent(n)).last().unwrap_or(id);
        if matches!(self.node(top).kind, NodeKind::Document) { top } else { self.root() }
    }

    /// Parses `html` as a new document for `iframe`, in this arena.
    pub fn create_frame_document(&mut self, iframe: NodeId, html: &str) -> NodeId {
        let dom = parse_document(RcDom::default(), ParseOpts::default()).one(html);
        let document = self.push_node(NodeKind::Document);
        for child in dom.document.children.borrow().iter() {
            self.import(child, document);
        }
        self.frames.insert(iframe.0, document);
        self.version += 1;
        document
    }

    pub fn frame_document(&self, iframe: NodeId) -> Option<NodeId> {
        self.frames.get(&iframe.0).copied()
    }

    /// Each `(iframe, document)` pair.
    pub fn frame_documents(&self) -> impl Iterator<Item = (NodeId, NodeId)> + '_ {
        self.frames.iter().map(|(&i, &d)| (NodeId(i), d))
    }

    pub fn template_content(&self, template: NodeId) -> Option<NodeId> {
        self.templates.get(&template.0).copied()
    }

    /// The `content` fragment of `template`, made on first use; `None` for any other node.
    pub fn ensure_template_content(&mut self, template: NodeId) -> Option<NodeId> {
        if self.tag(template) != Some("template") {
            return None;
        }
        if let Some(content) = self.template_content(template) {
            return Some(content);
        }
        let content = self.create_element("#fragment");
        self.templates.insert(template.0, content);
        Some(content)
    }

    fn child_by_tag(&self, parent: NodeId, tag: &str) -> Option<NodeId> {
        self.children(parent).iter().copied().find(|&c| self.tag(c) == Some(tag))
    }

    /// Pre-order list of `id` and everything under it.
    pub fn descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            out.push(n);
            stack.extend(self.children(n).iter().rev());
        }
        out
    }

    pub fn get_attribute(&self, id: NodeId, name: &str) -> Option<&str> {
        self.element(id)?.attrs.iter().find(|a| a.name == name).map(|a| a.value.as_str())
    }

    pub fn set_attribute(&mut self, id: NodeId, name: &str, value: &str) {
        let NodeKind::Element(e) = &mut self.nodes[id.index()].kind else { return };
        match e.attrs.iter_mut().find(|a| a.name == name) {
            Some(a) if a.value == value => return,
            Some(a) => a.value = value.to_string(),
            None => e.attrs.push(Attribute { name: name.to_string(), value: value.to_string() }),
        }
        self.changed(id);
    }

    pub fn remove_attribute(&mut self, id: NodeId, name: &str) {
        if let NodeKind::Element(e) = &mut self.nodes[id.index()].kind {
            e.attrs.retain(|a| a.name != name);
            self.changed(id);
        }
    }

    pub fn get_element_by_id(&self, wanted: &str) -> Option<NodeId> {
        self.descendants(self.root()).into_iter().find(|&n| self.get_attribute(n, "id") == Some(wanted))
    }

    /// The `content` of the first `<meta name="...">`.
    pub fn meta_content(&self, name: &str) -> Option<&str> {
        self.descendants(self.root())
            .into_iter()
            .filter(|&n| self.tag(n) == Some("meta") && self.get_attribute(n, "name") == Some(name))
            .find_map(|n| self.get_attribute(n, "content"))
    }

    pub fn create_element(&mut self, tag: &str) -> NodeId {
        let namespace = if tag == "svg" { Namespace::Svg } else { Namespace::Html };
        self.push_node(NodeKind::Element(Element { tag: tag.to_ascii_lowercase(), namespace, attrs: vec![] }))
    }

    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.push_node(NodeKind::Text(text.to_string()))
    }

    pub fn create_comment(&mut self, text: &str) -> NodeId {
        self.push_node(NodeKind::Comment(text.to_string()))
    }

    /// `createElementNS`: the tag keeps its case.
    pub fn create_element_ns(&mut self, tag: &str, namespace: Namespace) -> NodeId {
        self.push_node(NodeKind::Element(Element { tag: tag.to_string(), namespace, attrs: vec![] }))
    }

    /// Moves `child` into `parent` before `reference` (or at the end when `reference` is `None` or not a child of `parent`).
    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, reference: Option<NodeId>) {
        self.changed(child);
        self.detach(child);
        let at = reference.and_then(|r| self.nodes[parent.index()].children.iter().position(|&c| c == r));
        self.nodes[child.index()].parent = Some(parent);
        match at {
            Some(i) => self.nodes[parent.index()].children.insert(i, child),
            None => self.nodes[parent.index()].children.push(child),
        }
        self.changed(parent);
    }

    pub fn set_comment_or_text(&mut self, id: NodeId, text: &str) {
        match &mut self.nodes[id.index()].kind {
            NodeKind::Text(t) | NodeKind::Comment(t) => *t = text.to_string(),
            _ => return,
        }
        self.changed(id);
    }

    /// Moves `child` to the end of `parent`'s children.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        self.changed(child);
        self.detach(child);
        self.nodes[child.index()].parent = Some(parent);
        self.nodes[parent.index()].children.push(child);
        self.changed(parent);
    }

    pub fn remove_child(&mut self, child: NodeId) {
        self.changed(child);
        self.detach(child);
    }

    /// Concatenated text of all text nodes under `id`.
    pub fn text_content(&self, id: NodeId) -> String {
        self.descendants(id)
            .into_iter()
            .filter_map(|n| match &self.node(n).kind {
                NodeKind::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }

    pub fn set_text_content(&mut self, id: NodeId, text: &str) {
        for c in self.children(id).to_vec() {
            self.detach(c);
        }
        if !text.is_empty() {
            let t = self.create_text(text);
            self.append_child(id, t);
        }
        self.changed(id);
    }

    /// Replaces the children of `id` with the parsed fragment (parsed with `id` as the context element).
    pub fn set_inner_html(&mut self, id: NodeId, html: &str) {
        let NodeKind::Element(Element { tag, namespace, .. }) = &self.node(id).kind else { return };
        let ns = match namespace {
            Namespace::Svg => ns!(svg),
            Namespace::MathMl => ns!(mathml),
            Namespace::Html | Namespace::Other => ns!(html),
        };
        let context = QualName::new(None, ns, html5ever::LocalName::from(tag.as_str()));
        let id = self.ensure_template_content(id).unwrap_or(id);
        let dom = parse_fragment(RcDom::default(), ParseOpts::default(), context, vec![], false).one(html);
        for c in self.children(id).to_vec() {
            self.detach(c);
        }
        let top = dom.document.children.borrow().first().cloned();
        if let Some(top) = top {
            for child in top.children.borrow().iter() {
                self.import(child, id);
            }
        }
        self.changed(id);
    }

    /// A change at `id` changes what the documents show only when `id` is in one; a node not yet inserted is free to build.
    fn changed(&mut self, id: NodeId) {
        let top = std::iter::successors(Some(id), |&n| self.parent(n)).last().unwrap_or(id);
        if matches!(self.node(top).kind, NodeKind::Document) {
            self.version += 1;
        }
    }

    pub fn inner_text_of_scripts(&self) -> Vec<(NodeId, String)> {
        self.descendants(self.root()).into_iter().filter(|&n| self.tag(n) == Some("script")).map(|n| (n, self.text_content(n))).collect()
    }

    fn push_node(&mut self, kind: NodeKind) -> NodeId {
        let html = matches!(&kind, NodeKind::Element(e) if e.namespace == Namespace::Html);
        let id = self.alloc(kind);
        if html && self.generate_pseudos {
            self.add_pseudos(id);
        }
        id
    }

    fn alloc(&mut self, kind: NodeKind) -> NodeId {
        self.nodes.push(Node { kind, parent: None, children: vec![], pseudos: None });
        NodeId((self.nodes.len() - 1) as u32)
    }

    fn add_pseudos(&mut self, host: NodeId) {
        let pair = ["::before", "::after"].map(|tag| {
            let pseudo = self.alloc(NodeKind::Element(Element { tag: tag.to_string(), namespace: Namespace::Html, attrs: vec![] }));
            let text = self.alloc(NodeKind::Text(String::new()));
            self.nodes[pseudo.index()].parent = Some(host);
            self.nodes[pseudo.index()].children.push(text);
            self.nodes[text.index()].parent = Some(pseudo);
            pseudo
        });
        self.nodes[host.index()].pseudos = Some(pair);
    }

    /// Gives every HTML element, now and from here on, a `::before` and an `::after` node.
    pub fn generate_pseudo_elements(&mut self) {
        if std::mem::replace(&mut self.generate_pseudos, true) {
            return;
        }
        for i in 0..self.nodes.len() {
            let html = matches!(&self.nodes[i].kind, NodeKind::Element(e) if e.namespace == Namespace::Html);
            if html && self.nodes[i].pseudos.is_none() {
                self.add_pseudos(NodeId(i as u32));
            }
        }
    }

    /// `[::before, ::after]` of an element.
    pub fn pseudos(&self, id: NodeId) -> Option<[NodeId; 2]> {
        self.node(id).pseudos
    }

    pub fn is_pseudo(&self, id: NodeId) -> bool {
        self.tag(id).is_some_and(|t| t.starts_with("::"))
    }

    /// The children a box tree has: `::before`, the DOM children, `::after`.
    pub fn flat_children(&self, id: NodeId) -> impl DoubleEndedIterator<Item = NodeId> + '_ {
        let [before, after] = self.pseudos(id).map_or([None, None], |p| p.map(Some));
        before.into_iter().chain(self.children(id).iter().copied()).chain(after)
    }

    /// `descendants` with the pseudo-elements in place.
    pub fn flat_descendants(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            out.push(n);
            stack.extend(self.flat_children(n).rev());
        }
        out
    }

    fn detach(&mut self, child: NodeId) {
        if let Some(p) = self.nodes[child.index()].parent.take() {
            self.nodes[p.index()].children.retain(|&c| c != child);
        }
    }

    fn import(&mut self, handle: &Handle, parent: NodeId) {
        let mut template = None;
        let kind = match &handle.data {
            NodeData::Element { name, attrs, template_contents, .. } => {
                template = template_contents.borrow().clone();
                let namespace = if name.ns == ns!(svg) {
                    Namespace::Svg
                } else if name.ns == ns!(mathml) {
                    Namespace::MathMl
                } else if name.ns == ns!(html) {
                    Namespace::Html
                } else {
                    Namespace::Other
                };
                let attrs = attrs.borrow().iter().map(|a| Attribute { name: a.name.local.to_string(), value: a.value.to_string() }).collect();
                NodeKind::Element(Element { tag: name.local.to_string(), namespace, attrs })
            }
            NodeData::Text { contents } => NodeKind::Text(contents.borrow().to_string()),
            NodeData::Comment { contents } => NodeKind::Comment(contents.to_string()),
            _ => return,
        };
        let id = self.push_node(kind);
        self.nodes[id.index()].parent = Some(parent);
        self.nodes[parent.index()].children.push(id);
        for child in handle.children.borrow().iter() {
            self.import(child, id);
        }
        if let Some((template, content)) = template.zip(self.ensure_template_content(id)) {
            for child in template.children.borrow().iter() {
                self.import(child, content);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_meta_and_body() {
        let d = Document::parse("<!doctype html><meta name=duration content=3><body id=b><p>hi <b>there</b></p>");
        assert_eq!(d.meta_content("duration"), Some("3"));
        let b = d.get_element_by_id("b").unwrap();
        assert_eq!(d.body(), Some(b));
        assert_eq!(d.text_content(b), "hi there");
    }

    #[test]
    fn pseudo_elements_are_outside_the_dom() {
        let mut d = Document::parse("<body><p>x</p></body>");
        d.generate_pseudo_elements();
        let p = d.children(d.body().unwrap())[0];
        let [before, after] = d.pseudos(p).unwrap();
        assert_eq!(d.parent(before), Some(p));
        assert_eq!(d.children(p).len(), 1);
        assert_eq!(d.flat_children(p).collect::<Vec<_>>(), [before, d.children(p)[0], after]);
        assert!(d.descendants(d.root()).iter().all(|&n| !d.is_pseudo(n)));
        assert_eq!(d.text_content(p), "x");
        let made = d.create_element("i");
        assert!(d.pseudos(made).is_some(), "an element a script creates gets them too");
    }

    #[test]
    fn mutation_bumps_version() {
        let mut d = Document::parse("<body></body>");
        let v = d.version();
        let b = d.body().unwrap();
        let e = d.create_element("div");
        d.append_child(b, e);
        d.set_inner_html(e, "<i>x</i>y");
        assert!(d.version() > v);
        assert_eq!(d.text_content(e), "xy");
    }

    #[test]
    fn only_a_change_inside_a_document_bumps_the_version() {
        let mut d = Document::parse("<body></body>");
        let b = d.body().unwrap();
        let v = d.version();
        let loose = d.create_element("div");
        let t = d.create_text("x");
        d.append_child(loose, t);
        d.set_attribute(loose, "style", "color:red");
        d.set_inner_html(loose, "<i>y</i>");
        assert_eq!(d.version(), v, "a node outside every document is free to build");
        d.append_child(b, loose);
        let inserted = d.version();
        assert!(inserted > v);
        d.remove_child(loose);
        assert!(d.version() > inserted, "taking a node out of the document changes it");
        let out = d.version();
        d.set_attribute(loose, "id", "z");
        assert_eq!(d.version(), out);
    }
}
