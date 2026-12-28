//! Every value that depends on an animated one, against what Chrome answers (tests/anim, `scripts/anim-refs.mjs`).

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use ve_render::{FrameSource, PageRenderer};

fn answer(html: &str, cell: &str) -> Result<Value, String> {
    let html = html.replacen("<script>", &format!("<script>window.ONLY = {};", Value::from(cell)), 1);
    let mut r = PageRenderer::from_html(&html, &PathBuf::from("cascade.html"), (1920, 1080)).map_err(|e| e.to_string())?;
    r.frame_at(500.0).map_err(|e| e.to_string())?;
    r.check_faithful().map_err(|e| format!("refused: {}", e.to_string().replace('\n', " ")))?;
    let got: Value = serde_json::from_str(&r.eval_json("window.answers()").map_err(|e| e.to_string())?).unwrap();
    r.check_faithful().map_err(|e| format!("refused: {}", e.to_string().replace('\n', " ")))?;
    Ok(got[cell].clone())
}

/// Cells the engine refuses: it does not hold the property yet. Remove a cell here when it is built.
const REFUSED: [&str; 16] = [
    "color > caret-color: currentcolor",
    "color > child caret-color: currentcolor",
    "color > child column-rule-color: currentcolor",
    "color > child outline-color: currentcolor",
    "color > child text-emphasis-color: currentcolor",
    "color > color-mix(currentcolor)",
    "color > column-rule-color: currentcolor",
    "color > outline-color: currentcolor",
    "color > text-emphasis-color: currentcolor",
    "font-size > child grid-template-columns: em",
    "font-size > child outline-offset: em",
    "font-size > child text-indent: em",
    "font-size > grid-template-columns: em",
    "font-size > outline-offset: em",
    "font-size > text-indent: em",
    "text-indent > child text-indent: inherit",
];

/// Cells whose answer is known to differ.
const DIFFERS: [&str; 3] = [
    // Only the text a script reads: the shape is drawn from the font size of the frame.
    "font-size > clip-path: em",
    "font-size > child clip-path: em",
    // Chrome keeps the line height of the font size without the animation; css-inline-3 computes it from the animated one.
    "font-size > line-height: 150%",
];

#[test]
fn what_depends_on_an_animated_value_follows_it_as_in_chrome() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/anim");
    let html = std::fs::read_to_string(dir.join("cascade.html")).unwrap();
    let chrome: BTreeMap<String, Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("chrome.json")).unwrap()).unwrap();
    let mut problems = Vec::new();
    for (cell, want) in &chrome {
        let (name, got) = (cell.as_str(), answer(&html, cell));
        let expected = match &got {
            Ok(got) => (got == want) != DIFFERS.contains(&name) && !REFUSED.contains(&name),
            Err(_) => REFUSED.contains(&name),
        };
        if !expected {
            problems.push(format!("{cell}: engine {got:?}, Chrome {want}"));
        }
    }
    assert!(problems.is_empty(), "{} of {} cells are not as listed:\n{}", problems.len(), chrome.len(), problems.join("\n"));
}
