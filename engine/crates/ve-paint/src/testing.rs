//! Test helper: a document and its styles from the real cascade.

use std::path::Path;
use ve_dom::Document;
use ve_style::collect_style_sources;
use ve_style::typed::{StyleEngine, StyleMap};

pub(crate) fn resolved(html: &str) -> (Document, StyleMap) {
    let doc = Document::parse(html);
    let mut engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    engine.set_viewport(400.0, 300.0);
    let styles = engine.resolve(&doc);
    (doc, styles)
}
