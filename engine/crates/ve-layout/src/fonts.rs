use std::path::Path;
use std::sync::Arc;

use ve_style::FontFaceRule;

use crate::{FontFace, FontRegistry};

/// Raw font bytes as `sfnt`: a WOFF or WOFF2 file is decoded, anything else passes through.
pub fn to_sfnt(bytes: Vec<u8>) -> Option<Vec<u8>> {
    match bytes.get(..4)? {
        b"wOF2" => wuff::decompress_woff2(&bytes).ok(),
        b"wOFF" => wuff::decompress_woff1(&bytes).ok(),
        _ => Some(bytes),
    }
}

/// Reads every `@font-face` source that exists on disk (relative to `base_dir`, first usable source wins).
/// A face whose files are all missing or unreadable is skipped, and its family name goes in the returned list.
pub fn load_font_registry(faces: &[FontFaceRule], base_dir: &Path) -> (FontRegistry, Vec<String>) {
    let mut reg = FontRegistry::default();
    let mut missing = Vec::new();
    for face in faces {
        let loaded = face.sources.iter().find_map(|src| {
            if src.url.starts_with("data:") || src.url.contains("://") {
                return None;
            }
            let path = ve_dom::contain::resolve_contained(base_dir, base_dir, &src.url).ok()?;
            to_sfnt(std::fs::read(path).ok()?)
        });
        match loaded {
            Some(data) => reg.register(FontFace { family: face.family.clone(), weight_min: face.weight_min, weight_max: face.weight_max, italic: face.italic, data: Arc::new(data) }),
            None => missing.push(face.family.clone()),
        }
    }
    (reg, missing)
}
