//! `vawe-engine verify`: per page check and determinism (two runs, 1 vs 3 workers), in one table.

use std::path::{Path, PathBuf};

use super::timings::StageTotals;
use crate::check::check_source;
use crate::exit::{CliError, ExitCode};
use crate::meta::fnv1a;
use crate::render::{FrameRenderer, PageSource};

const GOLDEN_DEFAULT: &str = include_str!("../../../../verify/golden.txt");
const WORKERS: usize = 3;
const FRACTIONS: [f64; 4] = [0.0, 0.25, 0.5, 0.75];
const LAST_FRAME_S: f64 = 1.0 / 60.0;

pub const DEFAULT_SIZE: (u32, u32) = (480, 270);

pub struct VerifyOpts {
    /// `--size`; when `None`, the page's `<meta name="verify-size">`, else `DEFAULT_SIZE`.
    pub size: Option<(u32, u32)>,
    pub at: Option<Vec<f64>>,
    pub timings: bool,
    /// The vawe checkout that `/core/...` urls resolve against.
    pub root: Option<PathBuf>,
}

#[derive(Default)]
pub struct PageResult {
    pub label: String,
    pub problems: Vec<String>,
    pub check_ok: bool,
    pub determinism_ok: Option<bool>,
    pub frames: usize,
    pub timings: Option<StageTotals>,
}

impl PageResult {
    pub fn passed(&self) -> bool {
        self.problems.is_empty()
    }
}

struct Pass {
    hashes: Vec<u64>,
    timings: StageTotals,
}

fn render_pass(path: &Path, root: Option<&Path>, size: (u32, u32), times: &[f64]) -> Result<Pass, CliError> {
    let mut renderer = FrameRenderer::new(&PageSource::load(path)?.with_root(root), size)?;
    let mut pass = Pass { hashes: Vec::new(), timings: StageTotals::default() };
    for t in times {
        let frame = renderer.frame_at(t * 1000.0)?;
        pass.timings.add(&renderer.timings());
        pass.hashes.push(fnv1a(&frame.data));
    }
    Ok(pass)
}

fn worker_slices(times: &[f64]) -> Vec<Vec<usize>> {
    (0..WORKERS).map(|k| (0..times.len()).filter(|i| i % WORKERS == k).collect()).collect()
}

struct Renders {
    first: Pass,
    second: Vec<u64>,
    sliced: Vec<u64>,
}

fn render_all(path: &Path, root: Option<&Path>, size: (u32, u32), times: &[f64]) -> Result<Renders, CliError> {
    let slices = worker_slices(times);
    let panicked = || CliError::new(ExitCode::Engine, "a render thread panicked", "run again; if it repeats, report it with the page");
    std::thread::scope(|s| {
        let a = s.spawn(|| render_pass(path, root, size, times));
        let b = s.spawn(|| render_pass(path, root, size, times));
        let workers: Vec<_> = slices
            .iter()
            .map(|idx| {
                let own: Vec<f64> = idx.iter().map(|i| times[*i]).collect();
                s.spawn(move || render_pass(path, root, size, &own))
            })
            .collect();
        let first = a.join().map_err(|_| panicked())??;
        let second = b.join().map_err(|_| panicked())??.hashes;
        let mut sliced = vec![0u64; times.len()];
        for (idx, w) in slices.iter().zip(workers) {
            for (i, h) in idx.iter().zip(w.join().map_err(|_| panicked())??.hashes) {
                sliced[*i] = h;
            }
        }
        Ok(Renders { first, second, sliced })
    })
}

/// Start, quarter, half, three quarters and the last frame of the page.
pub fn default_times(duration: f64) -> Vec<f64> {
    let mut times: Vec<f64> = FRACTIONS.iter().map(|f| f * duration).collect();
    times.push((duration - LAST_FRAME_S).max(0.0));
    let round = |t: f64| (t * 1000.0).round() / 1000.0;
    let mut out: Vec<f64> = Vec::new();
    for t in times.into_iter().map(round) {
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// `$VAWE_REPO`, else the nearest folder above the working directory that holds `bin/vawe`.
pub fn default_repo() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VAWE_REPO") {
        return Some(PathBuf::from(p));
    }
    let cwd = std::env::current_dir().ok()?;
    cwd.ancestors().find(|d| d.join("bin/vawe").is_file()).map(Path::to_path_buf)
}

pub fn parse_times(list: &str) -> Result<Vec<f64>, CliError> {
    let bad = |s: &str| CliError::new(ExitCode::Usage, format!("--at {s:?} is not a number of seconds"), "use for example --at 0,1.5,3");
    let times =
        list.split(',').map(|s| s.trim().parse::<f64>().ok().filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(s))).collect::<Result<Vec<_>, _>>()?;
    Ok(times)
}

/// The seconds to render and the frame size.
pub fn plan(source: &PageSource, opts: &VerifyOpts) -> Result<(Vec<f64>, (u32, u32)), CliError> {
    let times = match &opts.at {
        Some(t) => t.clone(),
        None => default_times(source.duration()?),
    };
    let size = match opts.size {
        Some(s) => s,
        None => source
            .doc
            .meta_content("verify-size")
            .map(|s| crate::render::parse_size(s.trim()))
            .transpose()
            .map_err(|e| CliError::new(ExitCode::Usage, format!("<meta name=\"verify-size\">: {}", e.error), e.fix))?
            .unwrap_or(DEFAULT_SIZE),
    };
    Ok((times, size))
}

pub fn verify_page(path: &Path, label: &str, opts: &VerifyOpts) -> PageResult {
    let mut r = PageResult { label: label.to_string(), ..PageResult::default() };
    let source = match PageSource::load(path) {
        Ok(s) => s.with_root(opts.root.as_deref()),
        Err(e) => {
            r.problems.push(format!("cannot load the page: {}", e.error));
            return r;
        }
    };
    let report = check_source(&source);
    r.check_ok = report.is_clean();
    if !r.check_ok {
        r.problems.push(format!(
            "check: css [{}] dom [{}] page [{}]",
            report.unsupported_css.join(", "),
            report.unsupported_dom.join(", "),
            report.page_problems.join("; ")
        ));
    }
    let (times, size) = match plan(&source, opts) {
        Ok(p) => p,
        Err(e) => {
            r.problems.push(format!("{} ({})", e.error, e.fix));
            return r;
        }
    };
    r.frames = times.len();
    let renders = match render_all(path, opts.root.as_deref(), size, &times) {
        Ok(x) => x,
        Err(e) => {
            r.problems.push(format!("render failed: {}", e.error));
            return r;
        }
    };
    r.timings = Some(renders.first.timings);
    let mut unstable = Vec::new();
    for (i, t) in times.iter().enumerate() {
        if renders.first.hashes[i] != renders.second[i] {
            unstable.push(format!("{t:.3} (two runs)"));
        }
        if renders.first.hashes[i] != renders.sliced[i] {
            unstable.push(format!("{t:.3} (1 vs {WORKERS} workers)"));
        }
    }
    r.determinism_ok = Some(unstable.is_empty());
    if !unstable.is_empty() {
        r.problems.push(format!("determinism: frames differ at {}", unstable.join(", ")));
    }
    r
}

pub fn print_table(results: &[PageResult], opts: &VerifyOpts) {
    let width = results.iter().map(|r| r.label.len()).max().unwrap_or(4).max(4);
    println!("{:<width$}  {:>5}  {:>11}  {:>6}  result", "page", "check", "determinism", "frames");
    for r in results {
        let det = r.determinism_ok.map_or("-", |ok| if ok { "ok" } else { "FAIL" });
        let (check, result) = (if r.check_ok { "ok" } else { "FAIL" }, if r.passed() { "PASS" } else { "FAIL" });
        println!("{:<width$}  {check:>5}  {det:>11}  {:>6}  {result}", r.label, r.frames);
    }
    for r in results.iter().filter(|r| !r.passed()) {
        for p in &r.problems {
            println!("  {}: {p}", r.label);
        }
    }
    if opts.timings {
        println!("\nms per frame (first run, mean):");
        for r in results {
            match &r.timings {
                Some(t) => println!("  {} ({} frames): {}", r.label, t.frames(), t.line()),
                None => println!("  {}: n/a (no frames rendered)", r.label),
            }
        }
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let page = dir.join("page.html");
    if page.is_file() {
        out.push(page);
        return Ok(());
    }
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.path());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "html") {
            out.push(p);
        }
    }
    Ok(())
}

/// A file is a page. A folder gives its `page.html`, or else every `.html` under it, not descending into a folder that holds a `page.html`.
pub fn discover(paths: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    let mut pages: Vec<PathBuf> = Vec::new();
    for p in paths {
        let mut found = Vec::new();
        if p.is_dir() {
            walk(p, &mut found).map_err(|e| CliError::io(p, &e))?;
        } else if p.is_file() {
            found.push(p.clone());
        } else {
            return Err(CliError::new(ExitCode::Io, format!("{} is not a file or folder", p.display()), "check the path"));
        }
        for f in found {
            if !pages.contains(&f) {
                pages.push(f);
            }
        }
    }
    Ok(pages)
}

/// The golden pages that exist in `repo`, and the listed ones that do not. Errors when none exists: the repo is wrong.
pub fn golden_pages(file: Option<&Path>, repo: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), CliError> {
    let text = match file {
        Some(f) => std::fs::read_to_string(f).map_err(|e| CliError::io(f, &e))?,
        None => GOLDEN_DEFAULT.to_string(),
    };
    let listed: Vec<PathBuf> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| repo.join(l)).collect();
    let (pages, skipped): (Vec<PathBuf>, Vec<PathBuf>) = listed.into_iter().partition(|p| p.is_file());
    if pages.is_empty() {
        let missing: Vec<String> = skipped.iter().map(|p| p.display().to_string()).collect();
        return Err(CliError::new(
            ExitCode::Io,
            format!("golden pages not found:\n{}", missing.join("\n")),
            "point --vawe-repo at the vawe checkout that holds them",
        ));
    }
    Ok((pages, skipped))
}

pub fn run_verify(pages: &[PathBuf], root: Option<&Path>, opts: &VerifyOpts) -> Result<(), CliError> {
    if pages.is_empty() {
        return Err(CliError::new(ExitCode::Usage, "no pages to verify", "pass a page, a folder of pages, or --golden"));
    }
    let results: Vec<PageResult> = pages
        .iter()
        .map(|p| {
            let label = root.and_then(|r| p.strip_prefix(r).ok()).unwrap_or(p).display().to_string();
            let result = verify_page(p, &label, opts);
            eprintln!("{} {label}", if result.passed() { "pass" } else { "FAIL" });
            result
        })
        .collect();
    print_table(&results, opts);
    let failed = results.iter().filter(|r| !r.passed()).count();
    println!("\n{} of {} pages pass", results.len() - failed, results.len());
    if failed > 0 {
        return Err(CliError::new(ExitCode::Contract, format!("{failed} page(s) failed verify"), "read the problem lines above"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "<meta name=duration content=0.5><style>body{background:#336699}</style><body>";

    fn setup(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ve-verify-{name}-{}", std::process::id()));
        let film = dir.join("film");
        std::fs::create_dir_all(&film).unwrap();
        let page = film.join("page.html");
        std::fs::write(&page, PAGE).unwrap();
        (dir, page)
    }

    fn opts(size: Option<(u32, u32)>) -> VerifyOpts {
        VerifyOpts { size, at: None, timings: true, root: None }
    }

    #[test]
    fn default_times_cover_start_to_last_frame_once() {
        assert_eq!(default_times(2.0), vec![0.0, 0.5, 1.0, 1.5, 1.983]);
        assert_eq!(default_times(0.0), vec![0.0]);
        assert!(parse_times("0,x").is_err());
        assert_eq!(parse_times("0, 1.5").unwrap(), vec![0.0, 1.5]);
    }

    #[test]
    fn a_page_that_draws_the_same_each_time_passes() {
        let (dir, page) = setup("pass");
        let res = verify_page(&page, "p", &opts(Some((16, 16))));
        assert!(res.passed(), "{:?}", res.problems);
        assert_eq!((res.determinism_ok, res.frames), (Some(true), 5));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_without_size_flag_renders_at_its_verify_size_meta() {
        let (dir, page) = setup("meta-size");
        std::fs::write(&page, format!("<meta name=verify-size content=16x16>{PAGE}")).unwrap();
        assert_eq!(plan(&PageSource::load(&page).unwrap(), &opts(None)).unwrap().1, (16, 16));
        std::fs::write(&page, format!("<meta name=verify-size content=big>{PAGE}")).unwrap();
        let res = verify_page(&page, "p", &opts(None));
        assert!(res.problems.iter().any(|p| p.contains("verify-size")), "{:?}", res.problems);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unsupported_css_and_zero_pages_fail() {
        let (dir, page) = setup("check");
        std::fs::write(&page, "<meta name=duration content=0.2><style>body{offset-path:circle()}</style><body>").unwrap();
        let res = verify_page(&page, "p", &opts(Some((16, 16))));
        assert!(!res.check_ok && !res.passed());
        let err = run_verify(&[], None, &opts(None)).unwrap_err();
        assert_eq!(err.code, ExitCode::Usage);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn discover_takes_page_html_of_a_film_and_every_html_otherwise() {
        let (root, page) = setup("walk");
        let dir = page.parent().unwrap().to_path_buf();
        std::fs::write(dir.join("frames.html"), "x").unwrap();
        let loose = root.join("loose");
        std::fs::create_dir_all(&loose).unwrap();
        std::fs::write(loose.join("a.html"), "x").unwrap();
        std::fs::write(loose.join("b.html"), "x").unwrap();
        assert_eq!(discover(std::slice::from_ref(&dir)).unwrap(), vec![dir.join("page.html")]);
        assert_eq!(discover(std::slice::from_ref(&loose)).unwrap().len(), 2);
        assert!(discover(&[dir.join("nope")]).is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_built_in_golden_list_parses_and_names_html_pages() {
        let root = Path::new("/nonexistent-root");
        let err = golden_pages(None, root).unwrap_err();
        assert_eq!(err.code, ExitCode::Io);
        assert!(GOLDEN_DEFAULT.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).all(|l| l.ends_with(".html")));
    }

    #[test]
    fn a_golden_page_missing_from_the_checkout_is_skipped_and_an_existing_one_is_kept() {
        let dir = std::env::temp_dir().join(format!("ve-golden-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a")).unwrap();
        std::fs::write(dir.join("a/page.html"), PAGE).unwrap();
        let list = dir.join("golden.txt");
        std::fs::write(&list, "# c\na/page.html\nb/page.html\n").unwrap();
        let (pages, skipped) = golden_pages(Some(&list), &dir).unwrap();
        assert_eq!(pages, vec![dir.join("a/page.html")]);
        assert_eq!(skipped, vec![dir.join("b/page.html")]);
        std::fs::write(&list, "b/page.html\n").unwrap();
        assert_eq!(golden_pages(Some(&list), &dir).unwrap_err().code, ExitCode::Io);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
