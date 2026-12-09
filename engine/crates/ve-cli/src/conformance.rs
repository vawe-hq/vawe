use std::path::{Path, PathBuf};

use crate::check::check_page;
use crate::exit::{CliError, ExitCode};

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

/// Lists every page under `dir` with its static check result. Frame comparison against Chrome is not wired yet:
/// it will render each page with the engine, load the Chrome frame, and compare with `Frame::mean_abs_diff`.
pub fn run_conformance(dir: &Path, strict: bool) -> Result<(), CliError> {
    let mut files = Vec::new();
    html_files(dir, &mut files).map_err(|e| CliError::io(dir, &e))?;
    let mut failing = 0;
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
    }
    println!("{} pages, {} with unsupported features, frame comparison: not wired yet", files.len(), failing);
    if strict && failing > 0 {
        return Err(CliError::new(ExitCode::Contract, format!("{failing} page(s) use unsupported features"), "implement the missing features or drop the page from the suite"));
    }
    Ok(())
}
