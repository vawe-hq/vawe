//! A value makes a stacking context ("s") or the containing block of absolute ("a") or fixed ("f") boxes exactly when it does in
//! Chrome, or it is refused. tests/css/contexts.json holds Chrome's answer for every value of tests/css/values.json.

use std::collections::BTreeMap;
use std::path::PathBuf;

use ve_dom::Document;
use ve_style::StyleSources;
use ve_style::typed::StyleEngine;

type Values = BTreeMap<String, BTreeMap<String, String>>;

/// `interactivity: inert` hides the box from the hit test that finds stacking contexts, `zoom` changes the width that finds
/// containing blocks. Neither makes one.
const PROBE_ERRORS: [&str; 2] = ["interactivity", "zoom"];

fn read(file: &str) -> Values {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/css");
    serde_json::from_str(&std::fs::read_to_string(dir.join(file)).unwrap()).unwrap()
}

fn contexts(engine: &StyleEngine, name: &str, value: &str) -> Option<String> {
    let quoted = value.replace('"', "&quot;");
    let doc = Document::parse(&format!("<!doctype html><html><body><div><div id=t style=\"{name}:{quoted}\"></div></div></body></html>"));
    let map = engine.resolve(&doc);
    if !map.unsupported().is_empty() {
        return None;
    }
    let c = map.get(doc.get_element_by_id("t").unwrap()).unwrap().contexts();
    Some([(c.stacks, "s"), (c.holds_absolute, "a"), (c.holds_fixed, "f")].into_iter().filter_map(|(on, f)| on.then_some(f)).collect())
}

#[test]
fn a_value_makes_a_context_exactly_when_it_does_in_chrome() {
    let (values, chrome) = (read("values.json"), read("contexts.json"));
    let engine = StyleEngine::new(StyleSources { sheets: Vec::new() });
    let named = values.keys().map(|p| ("will-change", p.as_str()));
    let each = values.iter().flat_map(|(name, of)| of.keys().map(move |v| (name.as_str(), v.as_str())));
    let (mut wrong, mut checked) = (Vec::new(), 0);
    for (name, value) in each.chain(named).filter(|(name, _)| !PROBE_ERRORS.contains(name)) {
        let want = chrome.get(name).and_then(|of| of.get(value)).map_or("", String::as_str);
        let Some(got) = contexts(&engine, name, value) else { continue };
        checked += 1;
        if got != want {
            wrong.push(format!("{name}: {value} | {got} | Chrome {want}"));
        }
    }
    assert!(checked > 3000, "{checked} values checked");
    assert!(wrong.is_empty(), "{} of {checked}:\n{}", wrong.len(), wrong.join("\n"));
}
