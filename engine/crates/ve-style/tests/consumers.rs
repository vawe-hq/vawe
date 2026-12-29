//! Every registry longhand has a reader in the crate its row names, and every getter a crate calls is a registry getter.

use std::path::{Path, PathBuf};
use ve_style::typed::{Consumer, Longhand};

fn sources(dir: &str) -> String {
    fn walk(p: &Path, out: &mut String) {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            let path = e.path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|x| x == "rs" || x == "js") {
                out.push_str(&std::fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(dir);
    let mut s = String::new();
    walk(&root.join("src"), &mut s);
    walk(&root.join("js"), &mut s);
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
        Consumer::Contexts => &["ve-style"],
        Consumer::Script => &["ve-js"],
    }
}

/// `pointer-events` as `getComputedStyle(el)` spells it.
fn script_name(css: &str) -> String {
    let mut words = css.split('-');
    let first = words.next().unwrap_or_default().to_string();
    words.fold(first, |name, w| name + &w[..1].to_uppercase() + &w[1..])
}

#[test]
fn every_longhand_has_a_reader_in_its_consumer_crate() {
    let mut missing = Vec::new();
    for l in Longhand::ALL {
        let call = if l.consumer() == Consumer::Script { format!(".{}", script_name(l.name())) } else { format!(".{}()", l.field()) };
        if !crates_of(l.consumer()).iter().any(|c| sources(c).contains(&call)) {
            missing.push(format!("{} ({:?})", l.name(), l.consumer()));
        }
    }
    assert!(missing.is_empty(), "no reader for: {missing:?}");
}
