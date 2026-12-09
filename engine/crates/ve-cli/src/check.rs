use std::path::Path;

use regex::Regex;
use ve_dom::api::{NULL_FALLBACK_APIS, UNSUPPORTED_DOM_APIS};
use ve_style::{PropertyClass, classify_property, scan_inline_style_names, scan_property_names};

use crate::exit::{CliError, ExitCode};
use crate::render::PageSource;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub unsupported_css: Vec<String>,
    pub unsupported_dom: Vec<String>,
    pub notes: Vec<String>,
}

impl CheckReport {
    pub fn is_clean(&self) -> bool {
        self.unsupported_css.is_empty() && self.unsupported_dom.is_empty()
    }
}

fn push_unique(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}

fn script_sources(page: &PageSource) -> Vec<String> {
    let doc = &page.doc;
    let mut out = Vec::new();
    for n in doc.descendants(doc.root()) {
        if doc.tag(n) != Some("script") {
            continue;
        }
        let kind = doc.get_attribute(n, "type").unwrap_or("");
        if !(kind.is_empty() || kind == "module" || kind.contains("javascript")) {
            continue;
        }
        match doc.get_attribute(n, "src") {
            Some(src) if !src.contains("://") => {
                if let Ok(text) = ve_dom::contain::resolve_contained(&page.base_dir, &page.base_dir, src).map_err(|_| ()).and_then(|p| std::fs::read_to_string(p).map_err(|_| ())) {
                    out.push(text);
                }
            }
            Some(_) => {}
            None => out.push(doc.text_content(n)),
        }
    }
    out
}

pub fn check_source(page: &PageSource) -> CheckReport {
    let mut report = CheckReport::default();
    let mut names: Vec<String> = page.styles.sheets.iter().flat_map(|css| scan_property_names(css)).collect();
    for n in page.doc.descendants(page.doc.root()) {
        if let Some(style) = page.doc.get_attribute(n, "style") {
            names.extend(scan_inline_style_names(style));
        }
    }
    for name in names {
        if let PropertyClass::Unsupported(u) = classify_property(&name) {
            push_unique(&mut report.unsupported_css, u);
        }
    }
    let scripts = script_sources(page).join("\n");
    for (pattern, label) in UNSUPPORTED_DOM_APIS {
        if Regex::new(pattern).expect("api pattern").is_match(&scripts) {
            push_unique(&mut report.unsupported_dom, label.to_string());
        }
    }
    for api in NULL_FALLBACK_APIS {
        if scripts.contains(&format!("{api}(")) {
            report.notes.push(format!("{api} returns null: the page must take its fallback path"));
        }
    }
    report
}

pub fn check_page(path: &Path) -> Result<CheckReport, CliError> {
    Ok(check_source(&PageSource::load(path)?))
}

pub fn run_check(path: &Path) -> Result<(), CliError> {
    let report = check_page(path)?;
    for n in &report.notes {
        println!("note: {n}");
    }
    for p in &report.unsupported_css {
        println!("unsupported css property: {p}");
    }
    for a in &report.unsupported_dom {
        println!("unsupported dom api: {a}");
    }
    if report.is_clean() {
        println!("check ok: {}", path.display());
        return Ok(());
    }
    Err(CliError::new(
        ExitCode::Contract,
        format!("{} uses {} unsupported css propert(ies) and {} unsupported dom api(s)", path.display(), report.unsupported_css.len(), report.unsupported_dom.len()),
        "use the supported subset (ARCHITECTURE.md, MVP subset) or render this page with the Chrome pipeline (bin/vawe)",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(html: &str) -> PageSource {
        PageSource::from_html(html, Path::new("."))
    }

    #[test]
    fn flags_unsupported_css_and_dom() {
        let r = check_source(&page(
            "<style>div{translate:0 1px;color:red}</style><div style='mask-image:none'></div><script>new ResizeObserver(()=>{}); c.getContext('2d')</script>",
        ));
        assert_eq!(r.unsupported_css, vec!["translate", "mask-image"]);
        assert_eq!(r.unsupported_dom, vec!["ResizeObserver"]);
        assert_eq!(r.notes.len(), 1);
    }

    #[test]
    fn clean_page_is_clean() {
        assert!(check_source(&page("<style>body{background:#000;opacity:.5}</style><script>document.querySelector('a')</script>")).is_clean());
    }
}
