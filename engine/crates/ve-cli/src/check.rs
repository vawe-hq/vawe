use std::path::Path;

use regex::Regex;
use ve_dom::api::{NULL_FALLBACK_APIS, UNSUPPORTED_DOM_APIS};
use ve_style::typed::StyleEngine;

use crate::exit::{CliError, ExitCode};
use crate::render::{FrameRenderer, MAX_DURATION_SECS, PageSource};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub unsupported_css: Vec<String>,
    pub unsupported_dom: Vec<String>,
    /// Script files that cannot be read, and a page with nothing to draw.
    pub page_problems: Vec<String>,
    pub notes: Vec<String>,
}

impl CheckReport {
    pub fn is_clean(&self) -> bool {
        self.unsupported_css.is_empty() && self.unsupported_dom.is_empty() && self.page_problems.is_empty()
    }
}

fn push_unique(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}

fn is_script_type(kind: &str) -> bool {
    kind.is_empty() || kind == "module" || kind.contains("javascript")
}

/// Relative and `/absolute` module specifiers of static `import ... from`, `import "x"` and `export ... from`.
fn static_imports(source: &str) -> Vec<String> {
    let re = Regex::new(r#"(?m)(?:^|[;}\s])(?:import|export)\s*(?:[^'";]*?\sfrom\s*)?['"]([^'"]+)['"]"#).expect("import pattern");
    re.captures_iter(source)
        .map(|c| c[1].to_string())
        .filter(|spec| (spec.starts_with("./") || spec.starts_with("../") || (spec.starts_with('/') && !spec.starts_with("//"))) && !spec.contains("://"))
        .collect()
}

fn read_module_tree(root: &Path, page_dir: &Path, path: &Path, seen: &mut Vec<std::path::PathBuf>, out: &mut Vec<String>, problems: &mut Vec<String>) {
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    // Vendored libraries are not the page's own code: three's WebGPU build also names the WebGL context.
    if seen.contains(&key) || key.components().any(|c| c.as_os_str() == "vendor") {
        return;
    }
    seen.push(key);
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => {
            push_unique(problems, format!("cannot read module {}", path.display()));
            return;
        }
    };
    for spec in static_imports(&text) {
        match ve_js::module_path(root, page_dir, path, &spec) {
            Ok(next) => read_module_tree(root, page_dir, &next, seen, out, problems),
            Err(e) => push_unique(problems, format!("cannot read module {spec}: {e}")),
        }
    }
    out.push(text);
}

/// The text of every classic script and module the page runs, and the reasons a script could not be read.
fn script_sources(page: &PageSource) -> (Vec<String>, Vec<String>) {
    let doc = &page.doc;
    let root = std::path::absolute(page.contract_root()).unwrap_or_else(|_| page.contract_root());
    // The renderer opens the page at its canonical path, so module urls resolve from there.
    let page_file = page.base_dir.join("page.html");
    let page_file = if page.path.as_os_str().is_empty() { page_file } else { page.path.clone() };
    let page_file = page_file.canonicalize().or_else(|_| std::path::absolute(&page_file)).unwrap_or(page_file);
    let page_dir = page_file.parent().unwrap_or(Path::new("/")).to_path_buf();
    let (mut out, mut problems, mut seen) = (Vec::new(), Vec::new(), Vec::new());
    for n in doc.descendants(doc.root()) {
        if doc.tag(n) != Some("script") {
            continue;
        }
        let kind = doc.get_attribute(n, "type").unwrap_or("").trim().to_ascii_lowercase();
        if !is_script_type(&kind) {
            continue;
        }
        let module = kind == "module";
        match doc.get_attribute(n, "src") {
            Some(src) if !ve_dom::contain::is_remote(src) && module => {
                let relative = if src.starts_with('/') || src.starts_with("./") || src.starts_with("../") { src.to_string() } else { format!("./{src}") };
                match ve_js::module_path(&root, &page_dir, &page_file, &relative) {
                    Ok(path) => read_module_tree(&root, &page_dir, &path, &mut seen, &mut out, &mut problems),
                    Err(e) => push_unique(&mut problems, format!("cannot read module {src}: {e}")),
                }
            }
            Some(src) if !ve_dom::contain::is_remote(src) => match ve_dom::contain::resolve_page_file(&root, &page.base_dir, src) {
                Ok(path) => match std::fs::read_to_string(&path) {
                    Ok(text) => out.push(text),
                    Err(_) => push_unique(&mut problems, format!("cannot read script {src}")),
                },
                Err(e) => push_unique(&mut problems, format!("cannot read script {src}: {e}")),
            },
            Some(_) => {}
            None => {
                let text = doc.text_content(n);
                if module {
                    for spec in static_imports(&text) {
                        match ve_js::module_path(&root, &page_dir, &page_file, &spec) {
                            Ok(path) => read_module_tree(&root, &page_dir, &path, &mut seen, &mut out, &mut problems),
                            Err(e) => push_unique(&mut problems, format!("cannot read module {spec}: {e}")),
                        }
                    }
                }
                out.push(text);
            }
        }
    }
    (out, problems)
}

fn has_content(page: &PageSource) -> bool {
    const NO_CONTENT: [&str; 11] = ["html", "head", "body", "script", "style", "meta", "link", "title", "template", "noscript", "base"];
    let doc = &page.doc;
    let styled = page.styles.sheets.iter().any(|css| !css.trim().is_empty());
    styled
        || doc.descendants(doc.root()).into_iter().any(|n| match doc.tag(n) {
            Some(tag) => !NO_CONTENT.contains(&tag),
            None => doc.parent(n).and_then(|p| doc.tag(p)) == Some("body") && !doc.text_content(n).trim().is_empty(),
        })
}

pub fn check_source(page: &PageSource) -> CheckReport {
    let mut report = CheckReport::default();
    let engine = StyleEngine::new(page.styles.clone());
    let mut doc = page.doc.clone();
    engine.prepare(&mut doc);
    let map = engine.resolve(&doc);
    for u in engine.unsupported().iter().cloned().chain(map.unsupported()) {
        push_unique(&mut report.unsupported_css, if u.property.is_empty() { u.reason } else { u.property });
    }
    let (sources, problems) = script_sources(page);
    report.page_problems = problems;
    report.page_problems.extend(page.core_problem());
    let scripts = sources.join("\n");
    if scripts.trim().is_empty() && !has_content(page) {
        report.page_problems.push("the page has nothing to draw: no content element, text or script".into());
    }
    for (pattern, label) in UNSUPPORTED_DOM_APIS {
        if Regex::new(pattern).expect("api pattern").is_match(&scripts) {
            push_unique(&mut report.unsupported_dom, label.to_string());
        }
    }
    // Every API in NULL_FALLBACK_APIS fails the check; delete a name there when its context is implemented.
    for api in NULL_FALLBACK_APIS {
        if scripts.contains(&format!("{api}(")) {
            push_unique(&mut report.unsupported_dom, api.to_string());
        }
    }
    report
}

/// Opens the page as `render` does and draws its start, middle and end: what only running it can tell.
fn run_problems(page: &PageSource) -> Result<Option<String>, CliError> {
    let found = |e: CliError| match e.code {
        ExitCode::Contract => Ok(Some(e.error)),
        _ => Err(e),
    };
    let duration = match page.meta_duration() {
        Ok(d) => d.min(MAX_DURATION_SECS),
        Err(e) => return found(e),
    };
    let mut renderer = match FrameRenderer::new(page, (1920, 1080)) {
        Ok(r) => r,
        Err(e) => return found(e),
    };
    let last = (duration - 1.0 / page.render_fps).max(0.0);
    for t in [0.0, last / 2.0, last] {
        if let Err(e) = renderer.frame_at(t * 1000.0) {
            return found(e);
        }
    }
    Ok(None)
}

/// The static check `render` makes first, then, for a page that passes it, what drawing it reports.
pub fn check_page(path: &Path, root: Option<&Path>) -> Result<CheckReport, CliError> {
    let page = PageSource::load(path)?.with_root(root).with_fps(60.0);
    let mut report = check_source(&page);
    if report.is_clean() {
        report.page_problems.extend(run_problems(&page)?);
    }
    Ok(report)
}

pub fn run_check(path: &Path, root: Option<&Path>) -> Result<(), CliError> {
    let report = check_page(path, root)?;
    for n in &report.notes {
        println!("note: {n}");
    }
    for p in &report.unsupported_css {
        println!("unsupported css property: {p}");
    }
    for a in &report.unsupported_dom {
        println!("unsupported dom api: {a}");
    }
    for p in &report.page_problems {
        println!("page problem: {p}");
    }
    if report.is_clean() {
        println!("check ok: {}", path.display());
        return Ok(());
    }
    Err(unclean_error(path, &report))
}

pub fn unclean_error(path: &Path, report: &CheckReport) -> CliError {
    CliError::new(
        ExitCode::Contract,
        format!(
            "{} uses {} unsupported css propert(ies) and {} unsupported dom api(s) and has {} page problem(s){}",
            path.display(),
            report.unsupported_css.len(),
            report.unsupported_dom.len(),
            report.page_problems.len(),
            report.page_problems.iter().map(|p| format!("\n{p}")).collect::<String>()
        ),
        "use the supported subset (ARCHITECTURE.md, MVP subset) or render this page with the Chrome pipeline (bin/vawe)",
    )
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
            "<style>div{zoom:2;color:red}</style><div style='mask-type:alpha'></div><script>new ResizeObserver(()=>{}); c.getContext('2d')</script>",
        ));
        assert_eq!(r.unsupported_css, vec!["zoom", "mask-type"]);
        assert_eq!(r.unsupported_dom, vec!["ResizeObserver"]);
    }

    #[test]
    fn a_3d_transform_and_its_properties_pass_the_check() {
        let r = check_source(&page(
            "<style>a{transform:rotateY(10deg);perspective:800px;perspective-origin:0 0;transform-style:flat;backface-visibility:hidden}</style><script>el.animate([{transform:'perspective(900px) rotateX(4deg)'}])</script>",
        ));
        assert!(r.is_clean(), "{r:?}");
    }

    #[test]
    fn clean_page_is_clean() {
        assert!(check_source(&page("<style>body{background:#000;opacity:.5}</style><script>document.querySelector('a')</script>")).is_clean());
    }

    #[test]
    fn get_computed_style_passes_the_check() {
        let r = check_source(&page("<div>x</div><script>parseFloat(getComputedStyle(root).getPropertyValue('--beat-1'))</script>"));
        assert!(r.unsupported_dom.is_empty(), "{:?}", r.unsupported_dom);
    }

    fn page_in(dir: &Path, html: &str) -> PageSource {
        PageSource::from_html(html, dir)
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ve-check-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn dom_apis_the_engine_runs_pass_the_check() {
        let r = check_source(&page(
            "<script>const i = new Image(); await fetch('a.txt'); a.cloneNode(true); document.createElementNS(ns, 'svg'); a.insertBefore(b, c); document.getElementsByClassName('x'); document.getElementsByTagName('p')</script>",
        ));
        assert!(r.unsupported_dom.is_empty(), "{:?}", r.unsupported_dom);
    }

    #[test]
    fn an_unreadable_script_src_fails_the_check() {
        let dir = temp_dir("src");
        let r = check_source(&page_in(&dir, "<div>x</div><script src='missing.js'></script>"));
        assert!(!r.is_clean());
        assert!(r.page_problems.iter().any(|p| p.contains("missing.js")), "{:?}", r.page_problems);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn module_imports_are_followed_and_a_missing_one_fails() {
        let dir = temp_dir("mod");
        std::fs::write(dir.join("a.js"), "import { b } from './b.js'; export const a = b;").unwrap();
        std::fs::write(dir.join("b.js"), "export const b = new ResizeObserver(() => {});").unwrap();
        let r = check_source(&page_in(&dir, "<div>x</div><script type=module src='a.js'></script>"));
        assert_eq!(r.unsupported_dom, vec!["ResizeObserver"]);
        assert!(r.page_problems.is_empty());
        let r = check_source(&page_in(&dir, "<div>x</div><script type=module>import './gone.js';</script>"));
        assert!(r.page_problems.iter().any(|p| p.contains("gone.js")), "{:?}", r.page_problems);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_relative_import_is_checked_where_the_loader_finds_it() {
        let top = temp_dir("lexical");
        let _ = std::fs::remove_dir_all(&top);
        let root = top.join("root");
        std::fs::create_dir_all(root.join("kit")).unwrap();
        std::fs::create_dir_all(root.join("films/a")).unwrap();
        std::fs::create_dir_all(root.join("shared/deep/lib")).unwrap();
        std::fs::write(root.join("kit/x.js"), "export const x = new ResizeObserver(() => {});").unwrap();
        std::fs::write(root.join("shared/deep/lib/m.js"), "import { x } from '../../../kit/x.js'; export const m = x;").unwrap();
        std::fs::write(top.join("outside.js"), "export const o = 1;").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("shared/deep/lib"), root.join("films/a/lib")).unwrap();
        let page = |html: &str| PageSource::from_html(html, &root.join("films/a")).with_root(Some(&root));
        let r = check_source(&page("<div>x</div><script type=module>import { x } from '../../kit/x.js';</script>"));
        assert!(r.page_problems.is_empty(), "{:?}", r.page_problems);
        assert_eq!(r.unsupported_dom, vec!["ResizeObserver"]);
        #[cfg(unix)]
        {
            let r = check_source(&page("<div>x</div><script type=module src='lib/m.js'></script>"));
            assert!(r.page_problems.is_empty(), "the url of lib/m.js is films/a/lib/m.js, so ../../../kit is the root's kit: {:?}", r.page_problems);
            assert_eq!(r.unsupported_dom, vec!["ResizeObserver"]);
        }
        let r = check_source(&page("<div>x</div><script type=module>import '../../../outside.js';</script>"));
        assert!(r.page_problems.iter().any(|p| p.contains("outside.js")), "an import that leaves the root is refused: {:?}", r.page_problems);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn an_empty_page_is_not_clean() {
        assert!(!check_source(&page("")).is_clean());
        assert!(check_source(&page("<style>body{background:#000}</style><body></body>")).is_clean(), "a styled page is a page");
        assert!(check_source(&page("<body>hello</body>")).is_clean());
        assert!(check_source(&page("<script>document.body.append('x')</script>")).is_clean());
    }

    #[test]
    fn every_null_fallback_api_fails_the_check_and_webgl_passes() {
        let r = check_source(&page("<script>c.getContext('webgl')</script>"));
        assert!(r.unsupported_dom.is_empty(), "{:?}", r.unsupported_dom);
        for api in NULL_FALLBACK_APIS {
            let r = check_source(&page(&format!("<div>x</div><script>x.{api}(1)</script>")));
            assert!(r.unsupported_dom.contains(&api.to_string()), "{api}");
        }
    }

    #[test]
    fn a_page_that_only_fails_while_it_runs_fails_the_check() {
        let dir = std::env::temp_dir().join(format!("ve-check-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let write = |name: &str, body: &str| {
            let path = dir.join(name);
            std::fs::write(&path, format!("<meta name=duration content=1>{body}")).unwrap();
            path
        };
        let clean = write("clean.html", "<p>words</p>");
        assert!(check_page(&clean, None).unwrap().is_clean());
        for (name, body) in [
            ("late.html", "<p>words</p><script>window.seek = (t) => { if (t > 0.9) document.body.style.zoom = 2; }</script>"),
            ("throws.html", "<p>words</p><script>window.seek = (t) => { if (t > 0.4) missing(); }</script>"),
            ("hook.html", "<p>words</p><script>vawe.onFrame((t) => { if (t > 0.4) document.querySelector('p').dir = 'rtl'; })</script>"),
        ] {
            let path = write(name, body);
            assert!(check_source(&PageSource::load(&path).unwrap()).is_clean(), "{name}");
            let report = check_page(&path, None).unwrap();
            assert_eq!(report.page_problems.len(), 1, "{name}: {report:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
