//! A deno extension names its .js files by their path on the build machine. This puts their text in the binary.

use deno_core::{Extension, ExtensionFileSource, ExtensionFileSourceCode};
use std::path::Path;

include!(concat!(env!("OUT_DIR"), "/deno_sources.rs"));

pub fn embed(mut extension: Extension) -> Extension {
    for files in [&mut extension.js_files, &mut extension.esm_files, &mut extension.lazy_loaded_esm_files, &mut extension.lazy_loaded_js_files] {
        for file in files.to_mut() {
            if let ExtensionFileSourceCode::LoadedFromFsDuringSnapshot(path) = file.code
                && let Some(text) = deno_source(&key(path))
            {
                *file = ExtensionFileSource::new(file.specifier, text);
            }
        }
    }
    extension
}

/// The last two parts of the path: the crate with its version, and the file.
fn key(path: &str) -> String {
    let mut parts: Vec<_> = Path::new(path).iter().rev().take(2).map(|part| part.to_string_lossy()).collect();
    parts.reverse();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    #[test]
    fn no_extension_reads_a_file_of_the_build_machine() {
        let mut count = 0;
        for extension in crate::webgpu::extensions() {
            for files in [&extension.js_files, &extension.esm_files, &extension.lazy_loaded_esm_files, &extension.lazy_loaded_js_files] {
                for file in files.iter() {
                    assert!(file.is_runtime_loadable(), "{} is not in the binary: {:?}", file.specifier, file.code);
                    count += 1;
                }
            }
        }
        assert!(count > 0, "the extensions hold no files");
    }
}
