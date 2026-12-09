use std::path::Path;
use std::sync::Arc;

use ve_style::FontFaceRule;

use crate::{FontFace, FontRegistry};

/// A pinned face of a generic family and the line metrics, in em, that Chrome on macOS gives the font it stands in for.
pub struct Bundled {
    pub family: &'static str,
    pub data: &'static [u8],
    pub ascent: f32,
    pub descent: f32,
}

// Chrome on macOS draws sans-serif, serif and monospace in Helvetica, Times and Menlo. Their hhea
// ascent and descent are 1577/471, 1536/512 and 1901/483 per 2048 em, and Blink adds 15% of
// ascent + descent to the ascent of Helvetica, Times and Courier (simple_font_data.cc).
// Liberation Sans has the advance widths of Helvetica, Liberation Serif those of Times; Menlo is drawn from DejaVu Sans Mono.
const HELVETICA: (f32, f32) = ((1577.0 + 0.15 * 2048.0) / 2048.0, 471.0 / 2048.0);
const TIMES: (f32, f32) = ((1536.0 + 0.15 * 2048.0) / 2048.0, 512.0 / 2048.0);
const MENLO: (f32, f32) = (1901.0 / 2048.0, 483.0 / 2048.0);

pub const BUNDLED: [Bundled; 8] = [
    Bundled { family: "VE Sans", data: include_bytes!("../fonts/LiberationSans-Regular.woff"), ascent: HELVETICA.0, descent: HELVETICA.1 },
    Bundled { family: "VE Sans", data: include_bytes!("../fonts/LiberationSans-Bold.woff"), ascent: HELVETICA.0, descent: HELVETICA.1 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-Regular.woff"), ascent: TIMES.0, descent: TIMES.1 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-Bold.woff"), ascent: TIMES.0, descent: TIMES.1 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-Italic.woff"), ascent: TIMES.0, descent: TIMES.1 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-BoldItalic.woff"), ascent: TIMES.0, descent: TIMES.1 },
    Bundled { family: "VE Mono", data: include_bytes!("../fonts/DejaVuSansMono.woff"), ascent: MENLO.0, descent: MENLO.1 },
    Bundled { family: "VE Mono", data: include_bytes!("../fonts/DejaVuSansMono-Bold.woff"), ascent: MENLO.0, descent: MENLO.1 },
];

impl Bundled {
    /// The face as `sfnt`, its line metrics replaced by the stand-in's.
    pub fn sfnt(&self) -> Vec<u8> {
        let data = to_sfnt(self.data.to_vec()).expect("bundled font decodes");
        with_line_metrics(data, self.ascent, self.descent).expect("bundled font has head, hhea and OS/2")
    }
}

/// Sets the hhea and OS/2 ascent and descent of an `sfnt` and zeroes its line gap; `None` when a table is missing or short.
pub fn with_line_metrics(mut sfnt: Vec<u8>, ascent: f32, descent: f32) -> Option<Vec<u8>> {
    let read32 = |d: &[u8], at: usize| Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize);
    let table = |d: &[u8], tag: &[u8; 4]| -> Option<usize> {
        let n = u16::from_be_bytes(d.get(4..6)?.try_into().ok()?) as usize;
        let rec = (0..n).map(|i| 12 + i * 16).find(|&r| d.get(r..r + 4) == Some(tag))?;
        let (off, len) = (read32(d, rec + 8)?, read32(d, rec + 12)?);
        let need = match tag {
            b"head" => 20,
            b"hhea" => 10,
            _ => 74,
        };
        (len >= need && off + need <= d.len()).then_some(off)
    };
    let (head, hhea, os2) = (table(&sfnt, b"head")?, table(&sfnt, b"hhea")?, table(&sfnt, b"OS/2")?);
    let upem = u16::from_be_bytes([sfnt[head + 18], sfnt[head + 19]]) as f32;
    let (asc, desc) = ((ascent * upem).round() as i16, -((descent * upem).round() as i16));
    for (at, v) in [(hhea + 4, asc), (hhea + 6, desc), (hhea + 8, 0), (os2 + 68, asc), (os2 + 70, desc), (os2 + 72, 0)] {
        sfnt[at..at + 2].copy_from_slice(&v.to_be_bytes());
    }
    Some(sfnt)
}

fn bundled_for(generic: &str) -> Option<&'static str> {
    match generic {
        "serif" | "ui-serif" => Some("VE Serif"),
        "monospace" | "ui-monospace" => Some("VE Mono"),
        "sans-serif" | "system-ui" | "ui-sans-serif" | "ui-rounded" | "-apple-system" | "blinkmacsystemfont" | "cursive" | "fantasy" | "math" | "emoji" => Some("VE Sans"),
        _ => None,
    }
}

/// A `font-family` list for parley: each generic family becomes the pinned font of that generic, each name is quoted.
pub fn pin_generics(families: &[String]) -> String {
    families
        .iter()
        .map(|f| match bundled_for(&f.to_ascii_lowercase()) {
            Some(name) => format!("\"{name}\""),
            None => format!("\"{}\"", f.replace('"', "\\\"")),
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
