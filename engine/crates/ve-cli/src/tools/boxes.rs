//! `verify --boxes`: every element's box, font, transform, text run and baseline in the engine against the same
//! measure in Chrome (scripts/box-dump.js on both sides), the elements that differ most first.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::refs::{ChromeRefs, page_hash, time_key};
use crate::exit::{CliError, ExitCode};
use crate::meta::fnv1a;
use crate::render::{FrameRenderer, PageSource};

const DUMP: &str = include_str!("../../../../scripts/box-dump.js");
const CHROME_SCRIPT: &str = include_str!("../../../../scripts/chrome-boxes.mjs");
/// Differences below this, in CSS px, are rounding.
const TOLERANCE_PX: f64 = 0.5;
/// The score of a font or letter-spacing that differs: above any box error, so it sorts first.
const TEXT_STYLE_ERROR: f64 = 10_000.0;
const SHOWN: usize = 40;

/// One element property that is not the same in the engine and in Chrome.
#[derive(Debug, PartialEq)]
pub struct Difference {
    pub key: String,
    pub property: String,
    pub engine: String,
    pub chrome: String,
    pub error: f64,
}

fn numbers(v: &Value) -> Vec<f64> {
    match v {
        Value::Number(n) => n.as_f64().into_iter().collect(),
        Value::Array(a) => a.iter().flat_map(numbers).collect(),
        Value::String(s) => s.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e')).filter_map(|t| t.parse().ok()).collect(),
        _ => Vec::new(),
    }
}

/// The largest difference between two measures, or `None` when their shapes differ (one has a value the other lacks).
fn spread(a: &Value, b: &Value) -> Option<f64> {
    let (x, y) = (numbers(a), numbers(b));
    (x.len() == y.len()).then(|| x.iter().zip(&y).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max))
}

/// The properties that differ between the engine rows and the Chrome rows, largest error first.
pub fn compare(engine: &Value, chrome: &Value) -> Vec<Difference> {
    let rows = |v: &Value| v["rows"].as_array().cloned().unwrap_or_default();
    let (ours, theirs) = (rows(engine), rows(chrome));
    let by_key: std::collections::HashMap<&str, &Value> = theirs.iter().filter_map(|r| Some((r["key"].as_str()?, r))).collect();
    let mut out = Vec::new();
    for row in &ours {
        let key = row["key"].as_str().unwrap_or_default();
        let Some(other) = by_key.get(key) else {
            out.push(Difference { key: key.into(), property: "element".into(), engine: "present".into(), chrome: "missing".into(), error: TEXT_STYLE_ERROR });
            continue;
        };
        let unseen = |r: &Value| numbers(&r["rect"]).iter().all(|v| *v == 0.0);
        if unseen(row) && unseen(other) {
            continue;
        }
        for prop in ["rect", "text", "baseline", "transform", "font", "letterSpacing", "display"] {
            let (a, b) = (&row[prop], &other[prop]);
            let untexted = matches!(prop, "font" | "letterSpacing") && row["text"].is_null() && other["text"].is_null();
            if a == b || untexted {
                continue;
            }
            let error = match prop {
                "font" | "letterSpacing" | "display" => TEXT_STYLE_ERROR,
                _ => spread(a, b).unwrap_or(TEXT_STYLE_ERROR),
            };
            if error > TOLERANCE_PX || matches!(prop, "font" | "letterSpacing" | "display") {
                out.push(Difference { key: key.into(), property: prop.into(), engine: a.to_string(), chrome: b.to_string(), error });
            }
        }
    }
    let ours_keys: std::collections::HashSet<&str> = ours.iter().filter_map(|r| r["key"].as_str()).collect();
    for key in theirs.iter().filter_map(|r| r["key"].as_str()).filter(|k| !ours_keys.contains(k)) {
        out.push(Difference { key: key.into(), property: "element".into(), engine: "missing".into(), chrome: "present".into(), error: TEXT_STYLE_ERROR });
    }
    out.sort_by(|a, b| b.error.total_cmp(&a.error).then_with(|| a.key.cmp(&b.key)));
    out
}

fn chrome_cache(refs: &ChromeRefs) -> PathBuf {
    refs.cache.parent().map_or_else(|| refs.cache.join("boxes"), |p| p.join("chrome-boxes"))
}

/// The Chrome measure of `page` at `t`, made once per page, size, time and dump script.
fn chrome_boxes(refs: &ChromeRefs, page: &Path, size: (u32, u32), t: f64) -> Result<Value, String> {
    let hash = page_hash(page).map_err(|e| format!("cannot read {}: {e}", page.display()))?;
    let tools = fnv1a(format!("{DUMP}{CHROME_SCRIPT}").as_bytes());
    let dir = chrome_cache(refs).join(format!("{hash:016x}-{}x{}-{tools:08x}", size.0, size.1));
    let file = dir.join(format!("{}.json", time_key(t)));
    if !file.exists() {
        let repo = refs.vawe_repo.as_ref().ok_or("no cached Chrome boxes and no vawe repo (run it inside a vawe checkout, or pass --vawe-repo)")?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let (script, dump) = (dir.join("chrome-boxes.mjs"), dir.join("box-dump.js"));
        std::fs::write(&script, CHROME_SCRIPT).and_then(|()| std::fs::write(&dump, DUMP)).map_err(|e| format!("cannot write the Chrome script: {e}"))?;
        let page = page.canonicalize().unwrap_or_else(|_| page.to_path_buf());
        let out = Command::new("node")
            .arg(&script)
            .arg(repo)
            .arg(&page)
            .arg(time_key(t))
            .arg(format!("{}x{}", size.0, size.1))
            .arg(&file)
            .arg(&dump)
            .output()
            .map_err(|e| format!("cannot run node: {e}"))?;
        if !out.status.success() || !file.exists() {
            let text = String::from_utf8_lossy(&out.stderr).into_owned();
            return Err(format!(
                "the Chrome box dump at {} s failed: {}",
                time_key(t),
                text.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no output")
            ));
        }
    }
    let text = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))
}

fn engine_boxes(source: &PageSource, size: (u32, u32), seek: f64) -> Result<Value, CliError> {
    let mut renderer = FrameRenderer::new(source, size)?;
    renderer.frame_at(seek * 1000.0)?;
    let text = renderer.eval_json(&format!("({DUMP})()"))?;
    serde_json::from_str(&text).map_err(|e| CliError::new(ExitCode::Engine, format!("the engine box dump is not JSON: {e}"), "report this as an engine bug"))
}

/// Prints, per page and time, the element properties that differ from Chrome, and writes all of them to `out`.
pub fn run_boxes(pages: &[PathBuf], opts: &super::verify::VerifyOpts, refs: &ChromeRefs) -> Result<(), CliError> {
    for page in pages {
        let source = PageSource::load(page)?.with_root(opts.root.as_deref());
        let (times, size, seeks) = super::verify::plan(&source, opts)?;
        for (t, seek) in times.iter().zip(&seeks) {
            let chrome = chrome_boxes(refs, page, size, *t).map_err(|e| CliError::new(ExitCode::Io, e, "check that the vawe repo runs `bin/vawe frame`"))?;
            let engine = engine_boxes(&source, size, *seek)?;
            let diffs = compare(&engine, &chrome);
            println!("{} @ {} s: {} differences over {TOLERANCE_PX} px", page.display(), time_key(*t), diffs.len());
            for d in diffs.iter().take(SHOWN) {
                let error = if d.error >= TEXT_STYLE_ERROR { "-".to_string() } else { format!("{:.2}", d.error) };
                println!("  {error:>7}  {}  {}: engine {} | chrome {}", d.key, d.property, d.engine, d.chrome);
            }
            let stem: String = page.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
            let report = serde_json::json!({ "engine": engine, "chrome": chrome });
            let file = opts.out.join(format!("boxes-{stem}@{}.json", time_key(*t)));
            std::fs::create_dir_all(&opts.out)
                .and_then(|()| std::fs::write(&file, report.to_string()))
                .map_err(|e| CliError::new(ExitCode::Io, format!("cannot write {}: {e}", file.display()), "check the --out folder is writable"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn differences_are_sorted_by_error_and_name_the_property() {
        let engine = json!({ "rows": [
            { "key": "div:0", "rect": [0, 0, 100, 20], "font": "400 16px/normal serif", "transform": "none" },
            { "key": "div:1", "rect": [0, 30, 100, 20], "font": "400 16px/normal serif", "transform": "matrix(1, 0, 0, 1, 0, 3)", "baseline": [10, 45.2] },
            { "key": "p:2", "rect": [0, 0, 1, 1], "font": "a" },
            { "key": "i:4", "rect": [0, 0, 0, 0], "display": "block" },
            { "key": "b:5", "rect": [0, 0, 4, 4], "font": "400 16px/normal sans-serif" },
        ]});
        let chrome = json!({ "rows": [
            { "key": "div:0", "rect": [0, 0, 100.3, 20], "font": "400 16px/normal serif", "transform": "none" },
            { "key": "div:1", "rect": [0, 34, 100, 20], "font": "400 16px/normal serif", "transform": "matrix(1, 0, 0, 1, 0, 3)", "baseline": [10, 49] },
            { "key": "span:3", "rect": [0, 0, 1, 1], "font": "a" },
            { "key": "i:4", "rect": [0, 0, 0, 0], "display": "none" },
            { "key": "b:5", "rect": [0, 0, 4, 4], "font": "400 16px/normal Times" },
        ]});
        let d = compare(&engine, &chrome);
        let got: Vec<(&str, &str)> = d.iter().map(|d| (d.key.as_str(), d.property.as_str())).collect();
        assert_eq!(
            got,
            [("p:2", "element"), ("span:3", "element"), ("div:1", "rect"), ("div:1", "baseline")],
            "0.3 px is rounding; an unseen box and the font of a box without text are skipped"
        );
        assert_eq!(d[2].error, 4.0);
        assert!((d[3].error - 3.8).abs() < 1e-9);
    }

    #[test]
    fn a_font_that_differs_sorts_before_any_box() {
        let engine = json!({ "rows": [{ "key": "a:0", "rect": [0, 0, 1, 1], "font": "700 20px/normal Anybody", "text": [[0, 0, 1, 1]] }, { "key": "b:1", "rect": [0, 0, 1, 1] }] });
        let chrome = json!({ "rows": [{ "key": "a:0", "rect": [0, 0, 1, 1], "font": "700 20px/normal Anybody, sans-serif", "text": [[0, 0, 1, 1]] }, { "key": "b:1", "rect": [90, 0, 1, 1] }] });
        let d = compare(&engine, &chrome);
        assert_eq!((d[0].property.as_str(), d[1].property.as_str()), ("font", "rect"));
    }
}
