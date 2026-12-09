use std::path::{Path, PathBuf};

use crate::exit::CliError;

/// Same rule as `metaPath` of harness/lib/render-meta.mjs: `x.mp4` gives `x.meta.json`.
pub fn meta_path(out: &Path) -> PathBuf {
    let s = out.display().to_string();
    match s.strip_suffix(".mp4").or_else(|| s.strip_suffix(".mov")) {
        Some(stem) => PathBuf::from(format!("{stem}.meta.json")),
        None => PathBuf::from(format!("{s}.meta.json")),
    }
}

pub fn json_string(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

/// `fields` are (key, already-encoded JSON value). Written through a temp file and a rename so a reader never sees half of it.
pub fn write_meta(out: &Path, fields: &[(&str, String)]) -> Result<(), CliError> {
    let body: Vec<String> = fields.iter().map(|(k, v)| format!("  {}: {v}", json_string(k))).collect();
    let file = meta_path(out);
    let tmp = PathBuf::from(format!("{}.tmp-{}", file.display(), std::process::id()));
    let io = |e: std::io::Error| CliError::io(&file, &e);
    std::fs::write(&tmp, format!("{{\n{}\n}}\n", body.join(",\n"))).map_err(io)?;
    std::fs::rename(&tmp, &file).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_path_swaps_the_extension() {
        assert_eq!(meta_path(Path::new("out/a-draft.mp4")), PathBuf::from("out/a-draft.meta.json"));
        assert_eq!(meta_path(Path::new("out/a.webm")), PathBuf::from("out/a.webm.meta.json"));
    }

    #[test]
    fn strings_are_escaped() {
        assert_eq!(json_string("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
    }
}
