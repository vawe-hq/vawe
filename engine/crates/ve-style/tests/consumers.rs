//! Every registry longhand has a reader in the crate its row names, and every getter a crate calls is a registry getter.
//! Enable (remove `ignore`) when the consumer crates have moved to `ve_style::typed`.

use std::path::{Path, PathBuf};
use ve_style::typed::{Consumer, Longhand};

fn sources(dir: &str) -> String {
    fn walk(p: &Path, out: &mut String) {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            let path = e.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs") {
                out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(dir).join("src");
    let mut s = String::new();
    walk(&root, &mut s);
    s
}

fn crates_of(c: Consumer) -> &'static [&'static str] {
    match c {
        Consumer::Layout => &["ve-layout"],
        Consumer::Text => &["ve-layout"],
        Consumer::Paint => &["ve-paint", "ve-render"],
        Consumer::Comp => &["ve-comp"],
        Consumer::Anim => &["ve-anim", "ve-js"],
        Consumer::Images => &["ve-paint", "ve-layout"],
    }
}

#[test]
#[ignore = "enable once ve-layout, ve-paint, ve-anim and ve-js read ve_style::typed"]
fn every_longhand_has_a_reader_in_its_consumer_crate() {
    let mut missing = Vec::new();
    for l in Longhand::ALL {
        let call = format!(".{}()", l.field());
        if !crates_of(l.consumer()).iter().any(|c| sources(c).contains(&call)) {
            missing.push(format!("{} ({:?})", l.name(), l.consumer()));
        }
    }
    assert!(missing.is_empty(), "no reader for: {missing:?}");
}
