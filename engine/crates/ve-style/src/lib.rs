//! CSS parsing (lightningcss), selector matching (selectors) and the typed cascade. A declaration the registry cannot hold
//! is never dropped silently: it is recorded as `typed::Unsupported`.

mod cascade;
mod color;
mod color_filter;
mod conditions;
pub mod inline;
mod rebase;
pub mod registered;
mod selector;
mod sheet;
mod text;
pub mod typed;
mod value;

pub use cascade::{StyleSources, collect_style_sources, collect_style_sources_in, sheet_signature, substitute_vars};
pub use color::Rgba;
pub use color_filter::{ColorFunction, ColorMatrix, apply_color_matrix};
pub use selector::{SelectorList, matches_in_scope, query_selector, query_selector_all};
pub use sheet::{CssomRule, FontFaceRule, FontSource, KeyframeBlock, KeyframesRule, Layers, ParsedSheet, PseudoElement, cssom_rules, parse_sheet};
pub use text::{RawDecl, parse_declarations};
pub use value::{FontUnits, LengthCtx, parse_color};

#[derive(Debug, thiserror::Error)]
pub enum StyleError {
    #[error("css parse error: {0}")]
    Parse(String),
    #[error("selector error: {0}")]
    Selector(String),
    #[error("not implemented yet: {0}")]
    NotImplemented(&'static str),
}
