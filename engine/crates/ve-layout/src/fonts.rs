use std::path::Path;
use std::sync::Arc;

use ve_style::FontFaceRule;

use crate::{FontFace, FontRegistry};

/// The pinned font of each generic family: `(family name, woff2 bytes)`.
pub const BUNDLED: [(&str, &[u8]); 3] =
    [("VE Sans", include_bytes!("../fonts/InterVariable.woff2")), ("VE Serif", include_bytes!("../fonts/Fraunces.woff2")), ("VE Mono", include_bytes!("../fonts/IBMPlexMono-400.woff2"))];

fn bundled_for(generic: &str) -> Option<&'static str> {
    match generic {
        "serif" | "ui-serif" => Some("VE Serif"),
        "monospace" | "ui-monospace" => Some("VE Mono"),
        "sans-serif" | "system-ui" | "ui-sans-serif" | "ui-rounded" | "-apple-system" | "blinkmacsystemfont" | "cursive" | "fantasy" | "math" | "emoji" => Some("VE Sans"),
        _ => None,
    }
}

/// Replaces each unquoted generic family of a `font-family` list with the pinned font of that generic.
pub fn pin_generics(stack: &str) -> String {
    stack
        .split(',')
        .map(|f| {
            let f = f.trim();
            match bundled_for(&f.to_ascii_lowercase()) {
                Some(name) => format!("\"{name}\""),
                None => f.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Raw font bytes as `sfnt`: a WOFF or WOFF2 file is decoded, anything else passes through.
pub fn to_sfnt(bytes: Vec<u8>) -> Option<Vec<u8>> {
    decode_sfnt(bytes).ok()
}

fn decode_sfnt(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let head = bytes.get(..4).ok_or_else(|| "the file is empty or too short to be a font".to_string())?;
    match head {
        b"wOF2" => wuff::decompress_woff2(&bytes).map_err(|e| format!("woff2 decode failed: {e:?}")),
        b"wOFF" => wuff::decompress_woff1(&bytes).map_err(|e| format!("woff decode failed: {e:?}")),
        _ => Ok(bytes),
    }
}

fn read_source(url: &str, base_dir: &Path) -> Result<Vec<u8>, String> {
    if url.starts_with("data:") {
        return Err("data: urls are not read".into());
    }
    if url.contains("://") {
        return Err("remote urls are not fetched".into());
    }
    let path = ve_dom::contain::resolve_contained(base_dir, base_dir, url).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&path).map_err(|_| "cannot read the file".to_string())?;
    decode_sfnt(bytes)
}

/// Reads every `@font-face` source that exists on disk (relative to `base_dir`, first usable source wins).
/// A face with no usable source is skipped; the returned list holds its family and the reason each source was skipped.
pub fn load_font_registry(faces: &[FontFaceRule], base_dir: &Path) -> (FontRegistry, Vec<String>) {
    let mut reg = FontRegistry::default();
    let mut missing = Vec::new();
    for face in faces {
        let mut reasons = Vec::new();
        let mut loaded = None;
        for src in &face.sources {
            match read_source(&src.url, base_dir) {
                Ok(data) => {
                    loaded = Some(data);
                    break;
                }
                Err(why) => reasons.push(format!("{}: {why}", src.url)),
            }
        }
        match loaded {
            Some(data) => reg.register(FontFace { family: face.family.clone(), weight_min: face.weight_min, weight_max: face.weight_max, italic: face.italic, data: Arc::new(data) }),
            None if reasons.is_empty() => missing.push(format!("{}: the @font-face has no src", face.family)),
            None => missing.push(format!("{}: {}", face.family, reasons.join("; "))),
        }
    }
    (reg, missing)
}
