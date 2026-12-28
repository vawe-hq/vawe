//! `vawe-engine verify`: per page check, determinism (two runs, 1 vs 3 workers) and a Chrome comparison, in one table.

use std::path::{Path, PathBuf};

use ve_encode::Frame;

use super::refs::{ChromeRefs, time_key};
use super::sidebyside::{IndexRow, side_by_side, write_index};
use super::timings::StageTotals;
use crate::check::check_source;
use crate::exit::{CliError, ExitCode};
use crate::meta::fnv1a;
use crate::metrics::{psnr, ssim};
use crate::render::{FrameRenderer, PageSource};

const GOLDEN_DEFAULT: &str = include_str!("../../../../verify/golden.txt");
const WORKERS: usize = 3;
const FRACTIONS: [f64; 4] = [0.0, 0.25, 0.5, 0.75];
const LAST_FRAME_S: f64 = 1.0 / 60.0;
/// The fps `bin/vawe frame` assumes for a page with no `<meta name="fps">` (vawe `harness/media/still.mjs`).
const CHROME_STILL_FPS: f64 = 30.0;

pub const DEFAULT_SIZE: (u32, u32) = (480, 270);

pub struct VerifyOpts {
    /// `--size`; when `None`, the page's `<meta name="verify-size">`, else `DEFAULT_SIZE`.
    pub size: Option<(u32, u32)>,
    pub at: Option<Vec<f64>>,
    pub min_ssim: f64,
    pub out: PathBuf,
    pub chrome: bool,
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
    pub min_ssim: Option<f64>,
    pub min_psnr: Option<f64>,
    pub frames: usize,
    pub timings: Option<StageTotals>,
    pub images: Vec<IndexRow>,
}

impl PageResult {
    pub fn passed(&self) -> bool {
        self.problems.is_empty()
    }
}

struct Pass {
    hashes: Vec<u64>,
    frames: Vec<Frame>,
    timings: StageTotals,
}

fn render_pass(path: &Path, root: Option<&Path>, size: (u32, u32), times: &[f64], keep: bool) -> Result<Pass, CliError> {
    let mut renderer = FrameRenderer::new(&PageSource::load(path)?.with_root(root), size)?;
    let mut pass = Pass { hashes: Vec::new(), frames: Vec::new(), timings: StageTotals::default() };
    for t in times {
        let frame = renderer.frame_at(t * 1000.0)?;
        pass.timings.add(&renderer.timings());
        pass.hashes.push(fnv1a(&frame.data));
        if keep {
            pass.frames.push(frame);
        }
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
        let a = s.spawn(|| render_pass(path, root, size, times, true));
        let b = s.spawn(|| render_pass(path, root, size, times, false));
        let workers: Vec<_> = slices
            .iter()
            .map(|idx| {
                let own: Vec<f64> = idx.iter().map(|i| times[*i]).collect();
                s.spawn(move || render_pass(path, root, size, &own, false))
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

/// The time `bin/vawe frame --at t` shows: a time past the page's last frame shows the last frame (`clampToLastFrame` in vawe).
pub fn chrome_seek(t: f64, duration: Option<f64>, fps: f64) -> f64 {
    let Some(d) = duration else { return t };
    let last = ((d - 1.0 / fps).max(0.0) * 1000.0).round() / 1000.0;
    t.min(last)
}

fn page_fps(source: &PageSource) -> f64 {
    source.doc.meta_content("fps").and_then(|v| v.trim().parse::<f64>().ok()).filter(|f| f.is_finite() && *f > 0.0).unwrap_or(CHROME_STILL_FPS)
}

pub fn parse_times(list: &str) -> Result<Vec<f64>, CliError> {
    let bad = |s: &str| CliError::new(ExitCode::Usage, format!("--at {s:?} is not a number of seconds"), "use for example --at 0,1.5,3");
    let times =
        list.split(',').map(|s| s.trim().parse::<f64>().ok().filter(|t| t.is_finite() && *t >= 0.0).ok_or_else(|| bad(s))).collect::<Result<Vec<_>, _>>()?;
    Ok(times)
}

/// The times to compare, the frame size, and the engine seek for each time (the frame Chrome shows there).
pub type Plan = (Vec<f64>, (u32, u32), Vec<f64>);

pub fn plan(source: &PageSource, opts: &VerifyOpts) -> Result<Plan, CliError> {
    let times = match &opts.at {
        Some(t) => t.clone(),
        None => default_times(source.meta_duration()?),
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
    let duration = source.meta_duration().ok();
    let seeks = times.iter().map(|t| chrome_seek(*t, duration, page_fps(source))).collect();
    Ok((times, size, seeks))
}

pub fn verify_page(path: &Path, label: &str, opts: &VerifyOpts, refs: &ChromeRefs) -> PageResult {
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
    let (times, size, seeks) = match plan(&source, opts) {
        Ok(p) => p,
        Err(e) => {
            r.problems.push(format!("{} ({})", e.error, e.fix));
            return r;
        }
    };
    r.frames = times.len();
    let renders = match render_all(path, opts.root.as_deref(), size, &seeks) {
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
            unstable.push(format!("{} (two runs)", time_key(*t)));
        }
        if renders.first.hashes[i] != renders.sliced[i] {
            unstable.push(format!("{} (1 vs {WORKERS} workers)", time_key(*t)));
        }
    }
    r.determinism_ok = Some(unstable.is_empty());
    if !unstable.is_empty() {
        r.problems.push(format!("determinism: frames differ at {}", unstable.join(", ")));
    }
    if opts.chrome {
        compare_with_chrome(path, label, size, opts, refs, &times, &renders.first.frames, &mut r);
    }
    r
}

#[allow(clippy::too_many_arguments)]
fn compare_with_chrome(path: &Path, label: &str, size: (u32, u32), opts: &VerifyOpts, refs: &ChromeRefs, times: &[f64], ours: &[Frame], r: &mut PageResult) {
    let made = refs.ensure(path, size, times);
    let mut below: Vec<String> = Vec::new();
    let mut blank: Vec<String> = Vec::new();
    let stem: String = label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    for ((t, frame), reference) in times.iter().zip(ours).zip(made) {
        let png = match reference {
            Ok(p) => p,
            Err(e) => {
                r.problems.push(format!("no Chrome frame at {} s: {e}", time_key(*t)));
                continue;
            }
        };
        let chrome = match ve_encode::read_png(&png) {
            Ok(f) => f,
            Err(e) => {
                r.problems.push(format!("unreadable Chrome frame {}: {e}", png.display()));
                continue;
            }
        };
        let (Some(s), Some(p)) = (ssim(frame, &chrome), psnr(frame, &chrome)) else {
            r.problems.push(format!("Chrome frame at {} s is {}x{}, ours is {}x{}", time_key(*t), chrome.width, chrome.height, frame.width, frame.height));
            continue;
        };
        match (is_flat(frame), is_flat(&chrome)) {
            (true, false) => blank.push(format!("engine {}", time_key(*t))),
            (false, true) => blank.push(format!("chrome {}", time_key(*t))),
            _ => {}
        }
        r.min_ssim = Some(r.min_ssim.map_or(s, |m| m.min(s)));
        r.min_psnr = Some(r.min_psnr.map_or(p, |m| m.min(p)));
        if s < opts.min_ssim {
            let name = format!("{stem}@{}.png", time_key(*t));
            let written = std::fs::create_dir_all(&opts.out)
                .map_err(|e| e.to_string())
                .and_then(|()| ve_encode::write_png(&side_by_side(frame, &chrome), &opts.out.join(&name)).map_err(|e| e.to_string()));
            match written {
                Ok(()) => r.images.push(IndexRow { title: format!("{label} @ {} s: ssim {s:.4}, psnr {p:.1} dB", time_key(*t)), image: name }),
                Err(e) => r.problems.push(format!("side-by-side at {} s not written: {e}", time_key(*t))),
            }
            below.push(format!("{} s ({s:.4})", time_key(*t)));
        }
    }
    if !below.is_empty() {
        r.problems.push(format!("ssim below {} at {}", opts.min_ssim, below.join(", ")));
    }
    if !blank.is_empty() {
        r.problems.push(format!("one side is a single flat colour, the other is not ({}): a stale engine binary or a blank Chrome frame", blank.join(", ")));
    }
}

fn is_flat(f: &Frame) -> bool {
    f.data.as_chunks::<4>().0.windows(2).all(|w| w[0] == w[1])
}

fn cell<T: std::fmt::Display>(v: Option<T>, fmt: impl Fn(T) -> String, none: &str) -> String {
    v.map_or_else(|| none.to_string(), fmt)
}

pub fn print_table(results: &[PageResult], opts: &VerifyOpts) {
    let width = results.iter().map(|r| r.label.len()).max().unwrap_or(4).max(4);
    println!("{:<width$}  {:>5}  {:>11}  {:>6}  {:>8}  {:>8}  result", "page", "check", "determinism", "frames", "min ssim", "min psnr");
    for r in results {
        let det = cell(r.determinism_ok, |ok| if ok { "ok" } else { "FAIL" }.to_string(), "-");
        let s = cell(r.min_ssim, |v| format!("{v:.4}"), if opts.chrome { "-" } else { "skipped" });
        let p = cell(r.min_psnr, |v| format!("{v:.1}"), if opts.chrome { "-" } else { "skipped" });
        println!(
            "{:<width$}  {:>5}  {:>11}  {:>6}  {:>8}  {:>8}  {}",
            r.label,
            if r.check_ok { "ok" } else { "FAIL" },
            det,
            r.frames,
            s,
            p,
            if r.passed() { "PASS" } else { "FAIL" }
        );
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

pub fn run_verify(pages: &[PathBuf], root: Option<&Path>, opts: &VerifyOpts, refs: &ChromeRefs) -> Result<(), CliError> {
    if pages.is_empty() {
        return Err(CliError::new(ExitCode::Usage, "no pages to verify", "pass a page, a folder of pages, or --golden"));
    }
    let results: Vec<PageResult> = pages
        .iter()
        .map(|p| {
            let label = root.and_then(|r| p.strip_prefix(r).ok()).unwrap_or(p).display().to_string();
            let result = verify_page(p, &label, opts, refs);
            eprintln!("{} {label}", if result.passed() { "pass" } else { "FAIL" });
            result
        })
        .collect();
    let rows: Vec<IndexRow> = results.iter().flat_map(|r| r.images.iter().map(|i| IndexRow { title: i.title.clone(), image: i.image.clone() })).collect();
    if !rows.is_empty() {
        write_index(&opts.out, &rows)?;
    }
    print_table(&results, opts);
    let failed = results.iter().filter(|r| !r.passed()).count();
    println!(
        "\n{} of {} pages pass{}",
        results.len() - failed,
        results.len(),
        if rows.is_empty() { String::new() } else { format!("; side by side: {}", opts.out.join("index.html").display()) }
    );
    if failed > 0 {
        return Err(CliError::new(
            ExitCode::Contract,
            format!("{failed} page(s) failed verify"),
            "read the problem lines above; failing frames are in the --out folder",
        ));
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

    fn opts(dir: &Path, chrome: bool) -> VerifyOpts {
        VerifyOpts { size: Some((16, 16)), at: None, min_ssim: 0.98, out: dir.join("out"), chrome, timings: true, root: None }
    }

    fn refs(dir: &Path) -> ChromeRefs {
        ChromeRefs { cache: dir.join("cache"), vawe_repo: None, jobs: 1 }
    }

    fn seed(refs: &ChromeRefs, page: &Path, times: &[f64], colour: [u8; 4]) {
        let hash = super::super::refs::page_hash(page).unwrap();
        for t in times {
            let png = refs.path(hash, (16, 16), *t);
            std::fs::create_dir_all(png.parent().unwrap()).unwrap();
            ve_encode::write_png(&Frame::solid(16, 16, colour), &png).unwrap();
        }
    }

    #[test]
    fn default_times_cover_start_to_last_frame_once() {
        assert_eq!(default_times(2.0), vec![0.0, 0.5, 1.0, 1.5, 1.983]);
        assert_eq!(default_times(0.0), vec![0.0]);
        assert!(parse_times("0,x").is_err());
        assert_eq!(parse_times("0, 1.5").unwrap(), vec![0.0, 1.5]);
    }

    #[test]
    fn chrome_seek_moves_a_time_past_the_last_frame_to_it() {
        assert_eq!(chrome_seek(0.483, Some(0.5), 30.0), 0.467);
        assert_eq!(chrome_seek(0.483, Some(0.5), 60.0), 0.483);
        assert_eq!(chrome_seek(0.25, Some(0.5), 30.0), 0.25);
        assert_eq!(chrome_seek(9.0, None, 30.0), 9.0);
        assert_eq!(chrome_seek(0.0, Some(0.01), 30.0), 0.0);
    }

    #[test]
    fn the_last_frame_renders_at_the_time_chrome_shows() {
        let (dir, page) = setup("last");
        std::fs::write(&page, "<meta name=duration content=0.5><style>@keyframes k{from{background-color:#336699}to{background-color:#f00}}html{animation:k .475s steps(1,end) forwards}</style>").unwrap();
        let (o, r) = (opts(&dir, true), refs(&dir));
        seed(&r, &page, &default_times(0.5), [0x33, 0x66, 0x99, 255]);
        let res = verify_page(&page, "p", &o, &r);
        assert!(res.passed(), "{:?}", res.problems);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_without_size_flag_renders_at_its_verify_size_meta() {
        let (dir, page) = setup("meta-size");
        std::fs::write(&page, format!("<meta name=verify-size content=16x16>{PAGE}")).unwrap();
        let r = refs(&dir);
        seed(&r, &page, &default_times(0.5), [0x33, 0x66, 0x99, 255]);
        let res = verify_page(&page, "p", &VerifyOpts { size: None, ..opts(&dir, true) }, &r);
        assert!(res.passed(), "{:?}", res.problems);
        std::fs::write(&page, format!("<meta name=verify-size content=big>{PAGE}")).unwrap();
        let res = verify_page(&page, "p", &VerifyOpts { size: None, ..opts(&dir, false) }, &r);
        assert!(res.problems.iter().any(|p| p.contains("verify-size")), "{:?}", res.problems);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_page_matching_its_reference_passes() {
        let (dir, page) = setup("pass");
        let (o, r) = (opts(&dir, true), refs(&dir));
        seed(&r, &page, &default_times(0.5), [0x33, 0x66, 0x99, 255]);
        let res = verify_page(&page, "p", &o, &r);
        assert!(res.passed(), "{:?}", res.problems);
        assert_eq!((res.determinism_ok, res.frames), (Some(true), 5));
        assert!(res.min_ssim.unwrap() > 0.99);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_wrong_reference_fails_and_writes_the_side_by_side() {
        let (dir, page) = setup("fail");
        let (o, r) = (opts(&dir, true), refs(&dir));
        seed(&r, &page, &default_times(0.5), [0, 0, 0, 255]);
        let res = verify_page(&page, "p", &o, &r);
        assert!(!res.passed());
        assert_eq!(res.images.len(), 5);
        let img = ve_encode::read_png(&o.out.join(&res.images[0].image)).unwrap();
        assert_eq!((img.width, img.height), (48, 16));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_flat_engine_frame_against_a_drawn_reference_is_named() {
        let (dir, page) = setup("flat");
        let (o, r) = (opts(&dir, true), refs(&dir));
        let hash = super::super::refs::page_hash(&page).unwrap();
        for t in default_times(0.5) {
            let mut drawn = Frame::solid(16, 16, [0x33, 0x66, 0x99, 255]);
            drawn.data[0..3].copy_from_slice(&[255, 255, 0]);
            let png = r.path(hash, (16, 16), t);
            std::fs::create_dir_all(png.parent().unwrap()).unwrap();
            ve_encode::write_png(&drawn, &png).unwrap();
        }
        let res = verify_page(&page, "p", &o, &r);
        assert!(res.problems.iter().any(|p| p.contains("single flat colour") && p.contains("engine 0.000")), "{:?}", res.problems);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_reference_is_a_failure_not_a_pass() {
        let (dir, page) = setup("missing");
        let res = verify_page(&page, "p", &opts(&dir, true), &refs(&dir));
        assert!(!res.passed() && res.problems.iter().any(|p| p.contains("no Chrome frame")), "{:?}", res.problems);
        let skipped = verify_page(&page, "p", &opts(&dir, false), &refs(&dir));
        assert!(skipped.passed() && skipped.min_ssim.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn unsupported_css_and_zero_pages_fail() {
        let (dir, page) = setup("check");
        std::fs::write(&page, "<meta name=duration content=0.2><style>body{offset-path:circle()}</style><body>").unwrap();
        let res = verify_page(&page, "p", &opts(&dir, false), &refs(&dir));
        assert!(!res.check_ok && !res.passed());
        let err = run_verify(&[], None, &opts(&dir, false), &refs(&dir)).unwrap_err();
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
