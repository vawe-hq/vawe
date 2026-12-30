//! Finds the .js files of the deno extension crates, so `deno_sources.rs` puts their text in the binary.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CRATES: [&str; 3] = ["deno_webidl", "deno_web", "deno_webgpu"];

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=../../Cargo.lock");
    let mut arms = String::new();
    if env::var_os("CARGO_FEATURE_WEBGPU").is_some() {
        for dir in crate_dirs() {
            for file in script_files(&dir) {
                writeln!(arms, "        {:?} => Some(deno_core::ascii_str_include!({file:?})),", key(&file)).expect("write to a string");
            }
        }
    }
    let code = format!("fn deno_source(key: &str) -> Option<deno_core::FastStaticString> {{\n    match key {{\n{arms}        _ => None,\n    }}\n}}\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out.join("deno_sources.rs"), code).expect("write deno_sources.rs");
}

fn crate_dirs() -> Vec<PathBuf> {
    let output = Command::new(env::var_os("CARGO").expect("cargo sets CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--filter-platform"])
        .arg(env::var_os("TARGET").expect("cargo sets TARGET"))
        .output()
        .expect("run cargo metadata");
    assert!(output.status.success(), "cargo metadata: {}", String::from_utf8_lossy(&output.stderr));
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).expect("cargo metadata prints JSON");
    let packages = metadata["packages"].as_array().expect("cargo metadata lists packages");
    CRATES
        .iter()
        .map(|name| {
            let package = packages.iter().find(|p| p["name"] == *name).unwrap_or_else(|| panic!("{name} is not a dependency"));
            let manifest = package["manifest_path"].as_str().expect("a package has a manifest path");
            Path::new(manifest).parent().expect("a manifest is in a directory").to_path_buf()
        })
        .collect()
}

fn script_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.expect("read a directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "js"))
        .collect();
    files.sort();
    files
}

fn key(file: &Path) -> String {
    let name = |path: &Path| path.file_name().expect("a file has a name").to_string_lossy().into_owned();
    format!("{}/{}", name(file.parent().expect("a file is in a directory")), name(file))
}
