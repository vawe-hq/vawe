use std::path::{Path, PathBuf};

use crate::check::check_page;
use crate::exit::{CliError, ExitCode};
use crate::metrics::{psnr, ssim};
use crate::render::{FrameRenderer, PageSource};

fn html_files(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            html_files(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "html") {
            out.push(p);
        }
    }
    Ok(())
}

/// The key of a page in the reference folder: its path under `dir` without `.html`, with `/` written as `__`.
pub fn reference_key(dir: &Path, page: &Path) -> String {
    let rel = page.strip_prefix(dir).unwrap_or(page).with_extension("");
    rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("__")
}

/// Reference frames of one page: files `<key>@<seconds>.png`, sorted by seconds.
pub fn references_of(chrome_ref: &Path, key: &str) -> Vec<(f64, PathBuf)> {
    let prefix = format!("{key}@");
    let mut found: Vec<(f64, PathBuf)> = std::fs::read_dir(chrome_ref)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let t = name.strip_prefix(&prefix)?.strip_suffix(".png")?.parse::<f64>().ok()?;
            Some((t, e.path()))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

struct Row {
    label: String,
    ssim: f64,
    psnr: f64,
}

fn compare_page(page: &Path, refs: &[(f64, PathBuf)]) -> Result<Vec<(f64, f64, f64)>, CliError> {
    let source = PageSource::load(page)?;
    let mut rows = Vec::new();
    for (t, png) in refs {
        let reference = ve_encode::read_png(png)?;
        let ours = FrameRenderer::new(&source, (reference.width, reference.height))?.frame_at(t * 1000.0)?;
        let (s, p) = (ssim(&ours, &reference), psnr(&ours, &reference));
        rows.push((*t, s.unwrap_or(0.0), p.unwrap_or(0.0)));
    }
    Ok(rows)
}

fn print_table(rows: &[Row], min_ssim: f64) -> usize {
    println!("{:<44} {:>8} {:>9}  result", "page @ seconds", "ssim", "psnr dB");
    let mut below = 0;
    for r in rows {
        let pass = r.ssim >= min_ssim;
        below += usize::from(!pass);
        println!("{:<44} {:>8.4} {:>9.2}  {}", r.label, r.ssim, r.psnr, if pass { "ok" } else { "below" });
    }
    below
}

/// Lists every page under `dir` with its static check result. With `chrome_ref`, also renders each page at the
/// seconds of its reference pngs (`<key>@<seconds>.png`, made by scripts/chrome-refs.sh) and prints SSIM and PSNR.
pub fn run_conformance(dir: &Path, strict: bool, chrome_ref: Option<&Path>, min_ssim: f64) -> Result<(), CliError> {
    let mut files = Vec::new();
    html_files(dir, &mut files).map_err(|e| CliError::io(dir, &e))?;
    let mut failing = 0;
    let mut rows = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(dir).unwrap_or(f).display();
        match check_page(f) {
            Ok(r) if r.is_clean() => println!("ok           {rel}"),
            Ok(r) => {
                failing += 1;
                println!("unsupported  {rel}: css [{}] dom [{}]", r.unsupported_css.join(", "), r.unsupported_dom.join(", "));
            }
            Err(e) => {
                failing += 1;
                println!("error        {rel}: {}", e.error);
            }
        }
        if let Some(chrome_ref) = chrome_ref {
            let refs = references_of(chrome_ref, &reference_key(dir, f));
            for (t, s, p) in compare_page(f, &refs)? {
                rows.push(Row { label: format!("{rel} @ {t}"), ssim: s, psnr: p });
            }
        }
    }
    println!("{} pages, {} with unsupported features", files.len(), failing);
    let mut below = 0;
    if chrome_ref.is_some() {
        below = print_table(&rows, min_ssim);
        println!("{} frames compared, {below} below ssim {min_ssim}", rows.len());
    }
    if strict && failing + below > 0 {
        return Err(CliError::new(ExitCode::Contract, format!("{failing} page(s) use unsupported features, {below} frame(s) below ssim {min_ssim}"), "implement the missing features or drop the page from the suite"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_reference_names_pair_up() {
        let dir = Path::new("films");
        assert_eq!(reference_key(dir, Path::new("films/colour-sting/page.html")), "colour-sting__page");
        let tmp = std::env::temp_dir().join(format!("ve-conf-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        for n in ["a__page@1.5.png", "a__page@0.png", "b__page@0.png", "a__page@x.png"] {
            std::fs::write(tmp.join(n), b"").unwrap();
        }
        let ts: Vec<f64> = references_of(&tmp, "a__page").into_iter().map(|r| r.0).collect();
        assert_eq!(ts, vec![0.0, 1.5]);
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn engine_frame_matches_an_identical_reference() {
        let tmp = std::env::temp_dir().join(format!("ve-conf-cmp-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let page = tmp.join("p.html");
        std::fs::write(&page, "<meta name=duration content=1><style>body{background:#336699}</style><body>").unwrap();
        let png = tmp.join("p@0.png");
        ve_encode::write_png(&ve_encode::Frame::solid(16, 16, [0x33, 0x66, 0x99, 255]), &png).unwrap();
        let rows = compare_page(&page, &[(0.0, png)]).unwrap();
        assert!(rows[0].1 > 0.999 && rows[0].2 >= 99.0, "{rows:?}");
        std::fs::remove_dir_all(&tmp).unwrap();
    }
}
