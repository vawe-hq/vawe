//! Every value in tests/css/values.json (engine/scripts/css-values.mjs makes it from the CSS grammar, with Chrome's answers) is
//! either computed as Chrome computes it or refused. tests/css/values-open.txt lists the ones that are not computed yet.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ve_dom::Document;
use ve_style::StyleSources;
use ve_style::typed::StyleEngine;

type Values = BTreeMap<String, BTreeMap<String, String>>;

enum Answer {
    Text(String),
    Unread,
    Refused,
}

fn answer(engine: &StyleEngine, name: &str, value: &str) -> Answer {
    let quoted = value.replace('"', "&quot;");
    let doc = Document::parse(&format!("<!doctype html><html><body><div><div id=t style=\"{name}:{quoted}\"></div></div></body></html>"));
    let map = engine.resolve(&doc);
    if !map.unsupported().is_empty() {
        return Answer::Refused;
    }
    let style = map.get(doc.get_element_by_id("t").unwrap()).unwrap();
    style.computed_text(name).map_or(Answer::Unread, Answer::Text)
}

#[test]
fn every_valid_value_is_computed_as_in_chrome_or_refused() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/css");
    let values: Values = serde_json::from_str(&std::fs::read_to_string(dir.join("values.json")).unwrap()).unwrap();
    let engine = StyleEngine::new(StyleSources { sheets: Vec::new() });
    let mut open = Vec::new();
    for (name, cases) in &values {
        let answers: Vec<_> = cases.iter().map(|(value, want)| (value, want, answer(&engine, name, value))).collect();
        if answers.iter().all(|(_, _, got)| matches!(got, Answer::Refused)) {
            open.push(format!("refused  {name}"));
            continue;
        }
        if answers.iter().any(|(_, _, got)| matches!(got, Answer::Unread)) {
            open.push(format!("unread   {name}"));
        }
        for (value, want, got) in answers {
            match got {
                Answer::Text(got) if &got != want => open.push(format!("differs  {name}: {value} | {got} | Chrome {want}")),
                Answer::Refused => open.push(format!("refused  {name}: {value}")),
                Answer::Text(_) | Answer::Unread => {}
            }
        }
    }
    let now = open.join("\n") + "\n";
    let file = dir.join("values-open.txt");
    if std::env::var_os("VE_UPDATE").is_some() {
        std::fs::write(&file, &now).unwrap();
    }
    let known = std::fs::read_to_string(&file).unwrap_or_default();
    let missing = |a: &str, b: &str| a.lines().filter(|l| !b.lines().any(|k| k == *l)).map(str::to_string).collect::<Vec<_>>();
    let (new, gone) = (missing(&now, &known), missing(&known, &now));
    assert!(
        new.is_empty() && gone.is_empty(),
        "not in values-open.txt:\n{}\nfixed, remove from values-open.txt (VE_UPDATE=1 rewrites it):\n{}",
        new.join("\n"),
        gone.join("\n")
    );
}
