use std::path::Path;
use std::sync::Arc;

use ve_style::FontFaceRule;

use crate::{FontFace, FontRegistry};

/// A pinned face of a generic family, with the name and the line metrics, in em, of the font it stands in for in Chrome on macOS.
pub struct Bundled {
    pub family: &'static str,
    pub data: &'static [u8],
    pub stands_in_for: &'static str,
    pub ascent: f32,
    pub descent: f32,
}

// Chrome on macOS draws sans-serif, serif and monospace in Helvetica, Times and Menlo. Their hhea
// ascent and descent are 1577/471, 1536/512 and 1901/483 per 2048 em. The vendored parley_engine
// adds Blink's per-size ascent adjustment to a face whose `name` table says Helvetica or Times.
// Liberation Sans has the advance widths of Helvetica, Liberation Serif those of Times; Menlo is drawn from DejaVu Sans Mono.
const HELVETICA: (&str, f32, f32) = ("Helvetica", 1577.0 / 2048.0, 471.0 / 2048.0);
const TIMES: (&str, f32, f32) = ("Times", 1536.0 / 2048.0, 512.0 / 2048.0);
const MENLO: (&str, f32, f32) = ("Menlo", 1901.0 / 2048.0, 483.0 / 2048.0);

pub const BUNDLED: [Bundled; 8] = [
    Bundled {
        family: "VE Sans",
        data: include_bytes!("../fonts/LiberationSans-Regular.woff"),
        stands_in_for: HELVETICA.0,
        ascent: HELVETICA.1,
        descent: HELVETICA.2,
    },
    Bundled {
        family: "VE Sans",
        data: include_bytes!("../fonts/LiberationSans-Bold.woff"),
        stands_in_for: HELVETICA.0,
        ascent: HELVETICA.1,
        descent: HELVETICA.2,
    },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-Regular.woff"), stands_in_for: TIMES.0, ascent: TIMES.1, descent: TIMES.2 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-Bold.woff"), stands_in_for: TIMES.0, ascent: TIMES.1, descent: TIMES.2 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-Italic.woff"), stands_in_for: TIMES.0, ascent: TIMES.1, descent: TIMES.2 },
    Bundled { family: "VE Serif", data: include_bytes!("../fonts/LiberationSerif-BoldItalic.woff"), stands_in_for: TIMES.0, ascent: TIMES.1, descent: TIMES.2 },
    Bundled { family: "VE Mono", data: include_bytes!("../fonts/DejaVuSansMono.woff"), stands_in_for: MENLO.0, ascent: MENLO.1, descent: MENLO.2 },
    Bundled { family: "VE Mono", data: include_bytes!("../fonts/DejaVuSansMono-Bold.woff"), stands_in_for: MENLO.0, ascent: MENLO.1, descent: MENLO.2 },
];

impl Bundled {
    /// The face as `sfnt`, its family name and line metrics replaced by those of the font it stands in for.
    pub fn sfnt(&self) -> Vec<u8> {
        let data = to_sfnt(self.data.to_vec()).expect("bundled font decodes");
        let data = with_line_metrics(data, self.ascent, self.descent).expect("bundled font has head, hhea and OS/2");
        with_family_name(data, self.stands_in_for).expect("bundled font has a name table")
    }
}

/// Replaces the `name` table of an `sfnt` with one that holds only the family name; `None` when the font has no `name` table.
pub fn with_family_name(mut sfnt: Vec<u8>, family: &str) -> Option<Vec<u8>> {
    let n = u16::from_be_bytes(sfnt.get(4..6)?.try_into().ok()?) as usize;
    let rec = (0..n).map(|i| 12 + i * 16).find(|&r| sfnt.get(r..r + 4) == Some(b"name"))?;
    let text: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut table = Vec::new();
    // format 0, one record, strings after the 6 byte header and the 12 byte record
    for v in [0u16, 1, 18, 3, 1, 0x0409, 1, text.len() as u16, 0] {
        table.extend_from_slice(&v.to_be_bytes());
    }
    table.extend_from_slice(&text);
    sfnt.resize(sfnt.len().next_multiple_of(4), 0);
    let at = sfnt.len() as u32;
    sfnt.extend_from_slice(&table);
    sfnt[rec + 8..rec + 12].copy_from_slice(&at.to_be_bytes());
    sfnt[rec + 12..rec + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    Some(sfnt)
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
        "sans-serif" | "ui-sans-serif" | "ui-rounded" | "cursive" | "fantasy" | "math" | "emoji" => Some("VE Sans"),
        _ => None,
    }
}

/// Names Chrome on macOS draws in the system UI font (San Francisco). No free font has its metrics, so it is the installed one.
pub(crate) fn is_system_ui(family: &str) -> bool {
    matches!(family.to_ascii_lowercase().as_str(), "system-ui" | "-apple-system" | "blinkmacsystemfont")
}

/// Characters that draw nothing by design, so a font without them is no loss.
fn draws_nothing(c: char) -> bool {
    c.is_whitespace()
        || c.is_control()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}')
}

/// Warns once per character that no font of `stack` holds: glyph 0 is the font's empty box.
pub(crate) fn note_missing<B: parley::Brush>(cluster: &parley::layout::Cluster<'_, B>, text: &str, stack: &str) {
    if !cluster.glyphs().any(|g| g.id == 0) {
        return;
    }
    for c in text.chars().filter(|c| !draws_nothing(*c)) {
        ve_dom::diag::warn("font-family", stack, &format!("no font has the letter {c:?} (U+{:04X}), so an empty box is drawn", u32::from(c)));
    }
}

/// A `font-family` list for parley: each generic family becomes the pinned font of that generic (`system-ui` stays the
/// generic), each name is quoted.
pub fn pin_generics(families: &[String]) -> String {
    families
        .iter()
        .map(|f| match bundled_for(&f.to_ascii_lowercase()) {
            Some(name) => format!("\"{name}\""),
            None if is_system_ui(f) => "system-ui".to_string(),
            None => format!("\"{}\"", f.replace('"', "\\\"")),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Raw font bytes as `sfnt`: a WOFF or WOFF2 file is decoded, anything else passes through.
pub fn to_sfnt(bytes: Vec<u8>) -> Option<Vec<u8>> {
    decode_sfnt(bytes).ok()
}

pub(crate) fn decode_sfnt(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    let head = bytes.get(..4).ok_or_else(|| "the file is empty or too short to be a font".to_string())?;
    match head {
        b"wOF2" => wuff::decompress_woff2(&bytes).map_err(|e| format!("woff2 decode failed: {e:?}")),
        b"wOFF" => wuff::decompress_woff1(&bytes).map_err(|e| format!("woff decode failed: {e:?}")),
        _ => Ok(bytes),
    }
}

fn read_source(url: &str, base_dir: &Path, root: &Path) -> Result<Vec<u8>, String> {
    if url.starts_with("data:") {
        return ve_image::data_url::decode(url).ok_or_else(|| "the data: url does not decode".to_string()).and_then(decode_sfnt);
    }
    if ve_dom::contain::is_remote(url) {
        return Err("remote urls are not fetched".into());
    }
    let path = ve_dom::contain::resolve_page_file(root, base_dir, url).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&path).map_err(|_| "cannot read the file".to_string())?;
    decode_sfnt(bytes)
}

/// Reads every `@font-face` source that exists on disk (relative to `base_dir`, inside `root` or the page folder, first
/// usable source wins). A face with no usable source is skipped; the returned list holds its family and the reason each source was skipped.
pub fn load_font_registry(faces: &[FontFaceRule], base_dir: &Path, root: &Path) -> (FontRegistry, Vec<String>) {
    let mut reg = FontRegistry::default();
    let mut missing = Vec::new();
    for face in faces {
        let mut reasons = Vec::new();
        let mut loaded = None;
        for src in &face.sources {
            match read_source(&src.url, base_dir, root) {
                Ok(data) => {
                    loaded = Some(data);
                    break;
                }
                Err(why) => reasons.push(format!("{}: {why}", src.url)),
            }
        }
        match loaded {
            Some(data) => reg.register(FontFace {
                family: face.family.clone(),
                weight_min: face.weight_min,
                weight_max: face.weight_max,
                italic: face.italic,
                stretch: face.stretch,
                data: Arc::new(data),
            }),
            None if reasons.is_empty() => missing.push(format!("{}: the @font-face has no src", face.family)),
            None => missing.push(format!("{}: {}", face.family, reasons.join("; "))),
        }
    }
    (reg, missing)
}
