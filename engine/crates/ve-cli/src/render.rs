use std::path::{Path, PathBuf};
use std::time::Instant;

use regex::Regex;
use ve_dom::Document;
use ve_encode::{EncodeConfig, FfmpegSink, Frame, FrameSink, PixelFormat, Quality};
use ve_render::{FrameSource, PageRenderer, PageSetup};
use ve_style::{StyleSources, collect_style_sources};

use crate::exit::{CliError, ExitCode};
use crate::fake::FakeRenderer;
use crate::meta::{fnv1a, json_string, write_meta};
use crate::pipeline::{RenderPlan, auto_workers, render_frames};
use crate::tools::motion::{MotionAnalyzer, MotionSink};

/// A page read from disk: parsed once, shared read-only; each worker clones the `Document`.
pub struct PageSource {
    pub path: PathBuf,
    pub base_dir: PathBuf,
    pub html: String,
    pub doc: Document,
    pub styles: StyleSources,
    pub setup: PageSetup,
}

/// The root when `--root` is not given: `$VAWE_ROOT` wins (the contract root reads it), else the `$VAWE_REPO` checkout.
fn default_root() -> Option<PathBuf> {
    root_fallback(std::env::var_os("VAWE_ROOT"), std::env::var_os("VAWE_REPO"))
}

fn root_fallback(vawe_root: Option<std::ffi::OsString>, vawe_repo: Option<std::ffi::OsString>) -> Option<PathBuf> {
    if vawe_root.is_some_and(|v| !v.is_empty()) {
        return None;
    }
    vawe_repo.filter(|v| !v.is_empty()).map(PathBuf::from)
}

impl PageSource {
    pub fn load(path: &Path) -> Result<PageSource, CliError> {
        let html = std::fs::read_to_string(path).map_err(|e| CliError::io(path, &e))?;
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut page = PageSource::from_html(&html, &base);
        page.path = path.to_path_buf();
        page.setup.root = default_root();
        Ok(page)
    }

    /// A `setup` with no root gets the default one.
    pub fn with_setup(self, setup: PageSetup) -> PageSource {
        let root = setup.root.clone();
        PageSource { setup, ..self }.with_root(root.as_deref())
    }

    pub fn with_fps(mut self, fps: f64) -> PageSource {
        self.setup.render_fps = fps;
        self
    }

    pub fn with_root(mut self, root: Option<&Path>) -> PageSource {
        self.setup.root = root.map(Path::to_path_buf).or_else(default_root);
        self
    }

    pub fn contract_root(&self) -> PathBuf {
        let page = if self.path.as_os_str().is_empty() { self.base_dir.join("page.html") } else { self.path.clone() };
        ve_js::contract_root(&page, self.setup.root.clone())
    }

    /// What the page takes from the vawe checkout and its root does not hold. The page clock and `window.seek` are built in.
    pub fn core_problem(&self) -> Option<String> {
        let (what, file) = if self.html.contains("/core/") || self.html.contains("page-clock") {
            ("/core/".to_string(), "core/engine/page-clock.js")
        } else {
            (self.vawe_ease()?, "core/motion/presets.js")
        };
        let path = self.contract_root().join(file);
        (!path.is_file()).then(|| format!("the page uses {what} but {} does not exist", path.display()))
    }

    /// The first `var(--ease-...)` with no fallback that the page never sets: vawe sets it from `core/motion/presets.js`.
    fn vawe_ease(&self) -> Option<String> {
        let ease = Regex::new(r"var\(\s*(--ease-[\w-]+)\s*\)").expect("ease pattern");
        let text = std::iter::once(self.html.as_str()).chain(self.styles.sheets.iter().map(|s| s.as_ref())).collect::<Vec<_>>().join("\n");
        let elsewhere = ease.replace_all(&text, "");
        ease.captures_iter(&text).map(|c| c[1].to_string()).find(|name| !elsewhere.contains(name.as_str()))
    }

    pub fn from_html(html: &str, base_dir: &Path) -> PageSource {
        let doc = Document::parse(html);
        let styles = collect_style_sources(&doc, base_dir);
        PageSource { path: PathBuf::new(), base_dir: base_dir.to_path_buf(), html: html.to_string(), doc, styles, setup: PageSetup::default() }
    }

    /// The length the page was opened with, else its `<meta name="duration">`, in seconds.
    pub fn duration(&self) -> Result<f64, CliError> {
        if let Some(seconds) = self.setup.duration {
            return Ok(seconds);
        }
        let raw = self.doc.meta_content("duration").ok_or_else(|| {
            CliError::new(ExitCode::Contract, "the page has no <meta name=\"duration\">", "add <meta name=\"duration\" content=\"3\"> or pass --duration")
        })?;
        raw.trim().parse::<f64>().ok().filter(|d| d.is_finite() && *d > 0.0).ok_or_else(|| {
            CliError::new(
                ExitCode::Contract,
                format!("duration {raw:?} is not a positive number of seconds"),
                "use a number such as 12.4, or pass --duration <seconds> (a page with the duration auto needs it)",
            )
        })
    }
}

/// What a worker needs from a renderer. Both calls are pure functions of time: nothing carries over between calls.
pub trait Renderer {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError>;

    /// Pixels the fastest moving box travels between `t_ms` and `next_ms`; sizes the motion-blur subframe count.
    fn travel_px(&mut self, _t_ms: f64, _next_ms: f64) -> Result<f64, CliError> {
        Ok(0.0)
    }

    /// The rounded mean of the frames at `times` (`ve_comp::accumulate`): one motion-blurred frame.
    fn frame_blurred(&mut self, times: &[f64]) -> Result<Frame, CliError> {
        let mut frames = Vec::with_capacity(times.len());
        for t in times {
            frames.push(self.frame_at(*t)?);
        }
        Ok(ve_comp::accumulate(&frames).expect("at least one subframe time"))
    }

    /// Starts the output frame that is the mean of the frames at `times`. A renderer that holds frames while the GPU works
    /// returns the oldest one once it holds as many as it may, else `None`; this default draws the frame at once.
    fn submit(&mut self, times: &[f64]) -> Result<Option<Frame>, CliError> {
        Ok(Some(match times {
            [t] => self.frame_at(*t)?,
            _ => self.frame_blurred(times)?,
        }))
    }

    /// The oldest frame still held after the last `submit`; call until `None`.
    fn flush(&mut self) -> Result<Option<Frame>, CliError> {
        Ok(None)
    }

    /// Whether one GPU draws for every worker.
    fn on_gpu(&self) -> bool {
        false
    }

    /// Stage times of the frame last returned, or of the last `travel_px`.
    fn timings(&self) -> ve_render::Timings {
        ve_render::Timings::default()
    }
}

impl Renderer for FrameRenderer {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
        FrameRenderer::frame_at(self, t_ms)
    }

    fn travel_px(&mut self, t_ms: f64, next_ms: f64) -> Result<f64, CliError> {
        Ok(self.inner.travel_px(t_ms, next_ms)?)
    }

    fn frame_blurred(&mut self, times: &[f64]) -> Result<Frame, CliError> {
        let frame = self.inner.frame_blurred(times)?;
        self.inner.check_faithful()?;
        Ok(frame)
    }

    fn submit(&mut self, times: &[f64]) -> Result<Option<Frame>, CliError> {
        self.inner.submit(times)?;
        if self.inner.in_flight() < ve_render::MAX_IN_FLIGHT {
            return Ok(None);
        }
        self.flush()
    }

    fn flush(&mut self) -> Result<Option<Frame>, CliError> {
        if self.inner.in_flight() == 0 {
            return Ok(None);
        }
        let frame = self.inner.collect()?;
        self.inner.check_faithful()?;
        Ok(Some(frame))
    }

    fn on_gpu(&self) -> bool {
        self.inner.on_gpu()
    }

    fn timings(&self) -> ve_render::Timings {
        self.inner.timings
    }
}

/// One worker's pipeline: ve-render's `PageRenderer`, which owns the V8 isolate, so build it on the thread that renders.
pub struct FrameRenderer {
    inner: PageRenderer,
}

impl FrameRenderer {
    pub fn new(page: &PageSource, size: (u32, u32)) -> Result<FrameRenderer, CliError> {
        if let Some(problem) = page.core_problem() {
            return Err(core_error(problem));
        }
        let path = if page.path.as_os_str().is_empty() { page.base_dir.join("page.html") } else { page.path.clone() };
        let mut inner = PageRenderer::from_html_with(&page.html, &path, size, page.setup.clone())?;
        inner.check_faithful()?;
        Ok(FrameRenderer { inner })
    }

    /// Fails when the frame is not what the page asks for: a font that did not load, a script error, an unsupported value.
    pub fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
        let frame = self.inner.frame_at(t_ms)?;
        self.inner.check_faithful()?;
        Ok(frame)
    }

    pub fn timings(&self) -> ve_render::Timings {
        self.inner.timings
    }

    /// Evaluates an expression in the page as it stands after the last frame (a promise is awaited); JSON text.
    pub fn eval_json(&mut self, expression: &str) -> Result<String, CliError> {
        Ok(self.inner.eval_json(expression)?)
    }

    pub fn seek(&mut self, t_ms: f64, layout: bool) -> Result<(), CliError> {
        Ok(self.inner.seek(t_ms, layout)?)
    }

    pub fn own_page_seeks(&mut self) -> Result<(), CliError> {
        Ok(self.inner.own_page_seeks()?)
    }

    /// The page as it stands, with no seek; `clear` keeps the alpha of its ground.
    pub fn frame_now(&mut self, clear: bool) -> Result<Frame, CliError> {
        let frame = self.inner.frame_now(clear)?;
        self.inner.check_faithful()?;
        Ok(frame)
    }

    pub fn problems(&mut self) -> Vec<String> {
        self.inner.problems()
    }

    pub fn console(&mut self) -> Vec<(String, String)> {
        self.inner.console()
    }
}

/// Longest film and highest rate accepted; past these a typo would queue hours of frames.
pub const MAX_DURATION_SECS: f64 = 3600.0;
pub const MAX_FPS: f64 = 240.0;
pub const MAX_FRAMES: u64 = 10_000_000;

/// The one place a size is checked: each edge is rounded up to even (yuv420p needs it), then capped.
pub fn checked_size(w: u32, h: u32, what: &str) -> Result<(u32, u32), CliError> {
    let bad = || {
        CliError::new(
            ExitCode::Usage,
            format!("{what} {w}x{h} is not a size from 2x2 to {}x{} within {} pixels", ve_comp::MAX_EDGE, ve_comp::MAX_EDGE, ve_comp::MAX_PIXELS),
            "use for example 1920x1080",
        )
    };
    let even = |v: u32| v.checked_add(1).map(|n| n & !1);
    let (w, h) = (even(w).ok_or_else(bad)?, even(h).ok_or_else(bad)?);
    ve_comp::check_size(w, h).map_err(|_| bad())?;
    Ok((w, h))
}

pub fn core_error(problem: String) -> CliError {
    CliError::new(ExitCode::Contract, problem, "pass --root <the vawe checkout> or set VAWE_ROOT")
}

pub fn parse_size(s: &str) -> Result<(u32, u32), CliError> {
    let bad = || CliError::new(ExitCode::Usage, format!("--size {s:?} is not WIDTHxHEIGHT"), "use for example --size 1920x1080");
    let (w, h) = s.split_once('x').ok_or_else(bad)?;
    let (w, h) = (w.parse::<u32>().map_err(|_| bad())?, h.parse::<u32>().map_err(|_| bad())?);
    if w == 0 || h == 0 {
        return Err(bad());
    }
    checked_size(w, h, "--size")
}

/// The long edge of `reference` carries the ratio `W:H`; both edges are even so that yuv420p accepts them.
pub fn size_for_aspect(aspect: &str, reference: (u32, u32)) -> Result<(u32, u32), CliError> {
    let bad = || CliError::new(ExitCode::Usage, format!("--aspect {aspect:?} is not W:H of whole numbers"), "use for example --aspect 9:16");
    let (w, h) = aspect.split_once(':').ok_or_else(bad)?;
    let (w, h) = (w.parse::<u32>().map_err(|_| bad())?, h.parse::<u32>().map_err(|_| bad())?);
    if w == 0 || h == 0 {
        return Err(bad());
    }
    let long = reference.0.max(reference.1) as f64;
    let edge = |v: f64| if v.is_finite() && v < f64::from(u32::MAX) / 2.0 { ((v / 2.0).round() as u32).max(1) * 2 } else { u32::MAX };
    let (w, h) = if w >= h { (edge(long), edge(long * h as f64 / w as f64)) } else { (edge(long * w as f64 / h as f64), edge(long)) };
    checked_size(w, h, "--aspect")
}

/// The poster a render also writes: its time, its file, and its size when it is not the film's.
pub type Still = (f64, PathBuf, Option<(u32, u32)>);

#[derive(Clone, Debug)]
pub struct RenderOpts {
    pub fps: f64,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub size: (u32, u32),
    pub quality: Quality,
    pub blur: u32,
    pub workers: Option<usize>,
    pub videotoolbox: bool,
    pub fake: bool,
    pub prores: bool,
    /// Write ProRes 4444 with the alpha of the page instead of an mp4.
    pub alpha: bool,
    pub timings: bool,
    /// Print `progress <frames written> <frames>` on stderr while it runs.
    pub progress: bool,
    pub hash_frames: Option<PathBuf>,
    pub motion: Option<PathBuf>,
    pub still: Option<Still>,
}

pub fn plan_for(page: &PageSource, opts: &RenderOpts) -> Result<RenderPlan, CliError> {
    let duration = page.duration()?;
    if !(duration.is_finite() && duration > 0.0 && duration <= MAX_DURATION_SECS) {
        return Err(CliError::new(
            ExitCode::Usage,
            format!("duration {duration} s is outside 0 to {MAX_DURATION_SECS} s"),
            "use a shorter film or pass --duration",
        ));
    }
    if !(opts.fps.is_finite() && opts.fps > 0.0 && opts.fps <= MAX_FPS) {
        return Err(CliError::new(ExitCode::Usage, format!("--fps {} is outside 0 to {MAX_FPS}", opts.fps), "use for example --fps 60"));
    }
    let size = checked_size(opts.size.0, opts.size.1, "size")?;
    let from = opts.from.unwrap_or(0.0);
    let to = opts.to.unwrap_or(duration);
    let bad_number = |name: &str, v: f64| {
        CliError::new(ExitCode::Usage, format!("{name} {v} is not a finite number of seconds, 0 or more"), format!("use a number such as 12.4 for {name}"))
    };
    for (name, v) in [("--duration", duration), ("--from", from), ("--to", to)] {
        if !v.is_finite() || v < 0.0 {
            return Err(bad_number(name, v));
        }
    }
    let first_frame = (from * opts.fps).round() as u64;
    let end_frame = (to * opts.fps).round() as u64;
    if to <= from || end_frame <= first_frame {
        return Err(CliError::new(
            ExitCode::Usage,
            format!("the range --from {from} --to {to} holds no frame at {} fps", opts.fps),
            "use --from smaller than --to, at least one frame apart",
        ));
    }
    if end_frame > MAX_FRAMES {
        return Err(CliError::new(ExitCode::Usage, format!("the range holds more than {MAX_FRAMES} frames"), "render a shorter range or use a lower --fps"));
    }
    let frames = end_frame - first_frame;
    let workers = opts.workers.unwrap_or_else(|| auto_workers(frames));
    Ok(RenderPlan { fps: opts.fps, first_frame, frames, size, blur: opts.blur, workers, grow: opts.workers.is_none() })
}

pub fn run_render(path: &Path, setup: PageSetup, opts: &RenderOpts, out: &Path) -> Result<(), CliError> {
    let setup = PageSetup { render_fps: opts.fps, clear: opts.alpha, ..setup };
    let page = PageSource::load(path)?.with_setup(setup.clone());
    let plan = plan_for(&page, opts)?;
    if !opts.fake {
        let report = crate::check::check_source(&page);
        if !report.is_clean() {
            return Err(crate::check::unclean_error(path, &report));
        }
    }
    let mut sink: Box<dyn FrameSink> = match &opts.hash_frames {
        Some(file) => Box::new(HashSink::create(file)?),
        None => Box::new(FfmpegSink::spawn(&EncodeConfig {
            width: plan.size.0,
            height: plan.size.1,
            fps: plan.fps,
            format: PixelFormat::Rgba8,
            quality: if opts.alpha { Quality::Alpha } else { opts.quality },
            videotoolbox: opts.videotoolbox,
            audio: None,
            prores: opts.prores.then(|| ve_encode::prores_path(out)),
            out: out.to_path_buf(),
        })?),
    };
    let start = Instant::now();
    let size = plan.size;
    let fake = opts.fake;
    let factory = move || -> Result<Box<dyn Renderer>, CliError> {
        if fake {
            return Ok(Box::new(FakeRenderer::new(size)));
        }
        Ok(Box::new(FrameRenderer::new(&PageSource::load(path)?.with_setup(setup.clone()), size)?))
    };
    if opts.progress {
        sink = Box::new(ProgressSink { inner: sink, done: 0, frames: plan.frames, told: start });
    }
    let mut motion = opts.motion.as_ref().map(|_| MotionAnalyzer::new(plan.fps, plan.first_frame));
    let rendered = match motion.take() {
        Some(analyzer) => {
            let mut tee = MotionSink { inner: sink.as_mut(), analyzer };
            let rendered = render_frames(&plan, &factory, &mut tee)?;
            motion = Some(tee.analyzer);
            rendered
        }
        None => render_frames(&plan, &factory, sink.as_mut())?,
    };
    let (n, secs) = (rendered.frames, start.elapsed().as_secs_f64());
    if let (Some(analyzer), Some(file)) = (&motion, &opts.motion) {
        analyzer.write(file)?;
        println!("measured motion of {n} frames at {:.2} ms per frame: {}", analyzer.ms_per_frame(), file.display());
    }
    if let Some(file) = &opts.hash_frames {
        println!("hashed {n} frames in {secs:.2} s on {} worker(s): {}", plan.workers, file.display());
    } else {
        write_meta(out, &render_meta(path, &plan, opts, out, n, secs)?)?;
        println!("rendered {n} frames in {secs:.2} s on {} worker(s): {}", plan.workers, out.display());
    }
    if let Some((t_secs, still_out, still_size)) = &opts.still {
        let s_size = still_size.unwrap_or(plan.size);
        let frame = FrameRenderer::new(&page, s_size)?.frame_at(t_secs * 1000.0)?;
        ve_encode::write_png(&frame, still_out)?;
    }
    if opts.timings {
        let s = &rendered.stages;
        println!(
            "{:.2} ms per frame wall, {:.1} subframes per frame; ms per frame per worker: {}",
            secs * 1000.0 / n.max(1) as f64,
            s.subframes() as f64 / n.max(1) as f64,
            s.line()
        );
    }
    Ok(())
}

/// Tells whoever runs the render how far it is, at most five times a second.
struct ProgressSink {
    inner: Box<dyn FrameSink>,
    done: u64,
    frames: u64,
    told: Instant,
}

impl FrameSink for ProgressSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), ve_encode::EncodeError> {
        self.inner.write_frame(frame)?;
        self.done += 1;
        if self.done == self.frames || self.told.elapsed().as_millis() >= 200 {
            self.told = Instant::now();
            eprintln!("progress {} {}", self.done, self.frames);
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<ve_encode::EncodeSummary, ve_encode::EncodeError> {
        self.inner.finish()
    }

    fn abort(&mut self) {
        self.inner.abort();
    }
}

/// One line per frame: index and the fnv1a hash of its bytes.
struct HashSink {
    file: std::io::BufWriter<std::fs::File>,
    index: u64,
}

impl HashSink {
    fn create(path: &Path) -> Result<HashSink, CliError> {
        let file = std::fs::File::create(path).map_err(|e| CliError::io(path, &e))?;
        Ok(HashSink { file: std::io::BufWriter::new(file), index: 0 })
    }
}

impl FrameSink for HashSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), ve_encode::EncodeError> {
        use std::io::Write;
        writeln!(self.file, "{} {:016x}", self.index, fnv1a(&frame.data))?;
        self.index += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<ve_encode::EncodeSummary, ve_encode::EncodeError> {
        use std::io::Write;
        self.file.flush()?;
        Ok(Default::default())
    }
}

fn render_meta(page: &Path, plan: &RenderPlan, opts: &RenderOpts, out: &Path, frames: u64, secs: f64) -> Result<Vec<(&'static str, String)>, CliError> {
    let bytes = std::fs::read(page).map_err(|e| CliError::io(page, &e))?;
    let quality = if opts.quality == Quality::Final { "final" } else { "draft" };
    Ok(vec![
        ("engine", json_string("native")),
        ("page", json_string(&page.display().to_string())),
        ("pageHash", json_string(&format!("{:016x}", fnv1a(&bytes)))),
        ("out", json_string(&out.display().to_string())),
        ("fps", plan.fps.to_string()),
        ("from", (plan.first_frame as f64 / plan.fps).to_string()),
        ("frames", frames.to_string()),
        ("size", format!("[{}, {}]", plan.size.0, plan.size.1)),
        ("quality", json_string(quality)),
        ("blur", plan.blur.to_string()),
        ("workers", plan.workers.to_string()),
        ("renderSeconds", format!("{secs:.3}")),
    ])
}

pub fn run_still(page: &PageSource, t_secs: f64, size: (u32, u32), out: &Path) -> Result<(), CliError> {
    let frame = FrameRenderer::new(page, size)?.frame_at(t_secs * 1000.0)?;
    ve_encode::write_png(&frame, out)?;
    println!("still at {t_secs} s: {}", out.display());
    Ok(())
}

pub fn run_bench(path: &Path, frames: u64, size: (u32, u32)) -> Result<(), CliError> {
    let page = PageSource::load(path)?;
    let mut renderer = FrameRenderer::new(&page, size)?;
    let mut sum = ve_render::Timings::default();
    let start = Instant::now();
    for i in 0..frames {
        renderer.frame_at(i as f64 * 1000.0 / 60.0)?;
        let t = renderer.timings();
        sum.js += t.js;
        sum.style += t.style;
        sum.layout += t.layout;
        sum.paint += t.paint;
        sum.gpu += t.gpu;
        sum.readback += t.readback;
    }
    let per = |d: std::time::Duration| d.as_secs_f64() * 1000.0 / frames.max(1) as f64;
    let ms = start.elapsed().as_secs_f64() * 1000.0 / frames.max(1) as f64;
    println!("bench: {frames} frames at {}x{}: {ms:.3} ms per frame", size.0, size.1);
    println!(
        "split ms per frame: js seek {:.3}, style {:.3}, layout {:.3}, paint {:.3}, draw {:.3}, readback {:.3}",
        per(sum.js),
        per(sum.style),
        per(sum.layout),
        per(sum.paint),
        per(sum.gpu),
        per(sum.readback)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn root_defaults_to_the_vawe_repo_unless_vawe_root_is_set() {
        use super::root_fallback;
        use std::ffi::OsString;
        let os = |s: &str| Some(OsString::from(s));
        assert_eq!(root_fallback(None, os("/v")), Some("/v".into()));
        assert_eq!(root_fallback(os(""), os("/v")), Some("/v".into()));
        assert_eq!(root_fallback(os("/r"), os("/v")), None);
        assert_eq!(root_fallback(None, os("")), None);
        assert_eq!(root_fallback(None, None), None);
    }

    use super::*;
    use ve_encode::MemorySink;

    const PAGE: &str = "<meta name=duration content=0.5><style>body{background:#336699}</style><body>";

    fn opts(workers: usize) -> RenderOpts {
        RenderOpts {
            fps: 10.0,
            from: None,
            to: None,
            size: (4, 2),
            quality: Quality::Draft,
            blur: 1,
            workers: Some(workers),
            videotoolbox: false,
            fake: false,
            prores: false,
            alpha: false,
            timings: false,
            progress: false,
            hash_frames: None,
            motion: None,
            still: None,
        }
    }

    fn lasting(seconds: f64) -> PageSource {
        PageSource::from_html(PAGE, Path::new(".")).with_setup(PageSetup { duration: Some(seconds), ..Default::default() })
    }

    #[test]
    fn renders_meta_duration_in_body_colour() {
        let page = PageSource::from_html(PAGE, Path::new("."));
        let plan = plan_for(&page, &opts(1)).unwrap();
        let factory = || -> Result<Box<dyn Renderer>, CliError> { Ok(Box::new(FrameRenderer::new(&PageSource::from_html(PAGE, Path::new(".")), (4, 2))?)) };
        let mut sink = MemorySink::default();
        assert_eq!(render_frames(&plan, &factory, &mut sink).unwrap().frames, 5);
        assert_eq!(&sink.frames[0].data[..4], &[0x33, 0x66, 0x99, 255]);
    }

    #[test]
    fn range_selects_frames_and_t0() {
        let page = PageSource::from_html(PAGE, Path::new("."));
        let plan = plan_for(&page, &RenderOpts { from: Some(0.2), to: Some(0.4), ..opts(1) }).unwrap();
        assert_eq!((plan.first_frame, plan.frames), (2, 2));
        assert!(plan_for(&page, &RenderOpts { from: Some(0.4), to: Some(0.2), ..opts(1) }).is_err());
    }

    #[test]
    fn plan_rejects_nan_inf_negative_and_empty_ranges() {
        let page = PageSource::from_html(PAGE, Path::new("."));
        let bad = |o: RenderOpts| plan_for(&page, &o).unwrap_err();
        assert_eq!(bad(RenderOpts { fps: f64::NAN, ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { fps: f64::INFINITY, ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { fps: -5.0, ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { from: Some(f64::NAN), ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { from: Some(-1.0), ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { to: Some(f64::INFINITY), ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(plan_for(&lasting(f64::NAN), &opts(1)).unwrap_err().code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { from: Some(0.2), to: Some(0.2), ..opts(1) }).code, ExitCode::Usage);
        assert_eq!(bad(RenderOpts { from: Some(0.21), to: Some(0.24), ..opts(1) }).code, ExitCode::Usage, "no frame inside the range");
    }

    #[test]
    fn a_missing_font_fails_the_render_with_contract_exit() {
        let html = "<meta name=duration content=0.5><style>@font-face{font-family:F;src:url(nope.woff2)}body{font-family:F}</style><body>hi";
        let page = PageSource::from_html(html, Path::new("."));
        let err = FrameRenderer::new(&page, (4, 2)).err().expect("a missing font must fail");
        assert_eq!(err.code, ExitCode::Contract);
        assert!(err.error.contains("nope.woff2"), "{}", err.error);
    }

    #[test]
    fn a_script_error_fails_the_render_with_contract_exit() {
        let html = "<meta name=duration content=0.5><body>hi<script>throw new Error('boom')</script>";
        let page = PageSource::from_html(html, Path::new("."));
        let err = FrameRenderer::new(&page, (4, 2)).err().expect("a script error must fail");
        assert_eq!(err.code, ExitCode::Contract);
        assert!(err.error.contains("boom"), "{}", err.error);
    }

    #[test]
    fn an_unsupported_value_fails_the_first_frame() {
        let html = "<meta name=duration content=0.5><style>div{display:grid;grid-template-columns:repeat(banana)}</style><div>x</div>";
        let page = PageSource::from_html(html, Path::new("."));
        let mut r = FrameRenderer::new(&page, (8, 4)).unwrap();
        let err = r.frame_at(0.0).unwrap_err();
        assert_eq!(err.code, ExitCode::Contract);
        assert!(err.error.contains("banana"), "{}", err.error);
    }

    #[test]
    fn the_page_reads_params_as_location_search_before_its_scripts_run() {
        let html = "<meta name=duration content=0.5><body><script>document.body.style.background = new URLSearchParams(location.search).get('c') + location.search.length;</script>";
        let search = crate::params::search_for(&["c=red".to_string(), "x=1".to_string()]).unwrap();
        let page = PageSource::from_html(html, Path::new(".")).with_setup(PageSetup { search: search.clone(), ..Default::default() });
        let r = FrameRenderer::new(&page, (4, 2));
        assert!(r.is_ok(), "{:?}", r.err().map(|e| e.error));
        let mut js = ve_js::JsPage::from_html(html, Path::new("/x/page.html"), ve_js::PageOptions { search: search.clone(), ..Default::default() }).unwrap();
        assert_eq!(
            js.eval_json("[location.search, new URLSearchParams(location.search).get('c'), document.body.style.background]").unwrap(),
            r#"["?c=red&x=1","red","red10"]"#
        );
    }

    #[test]
    fn a_page_using_core_without_the_page_clock_under_its_root_fails_with_a_fix() {
        let dir = std::env::temp_dir().join(format!("ve-core-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("root/core/engine")).unwrap();
        std::fs::create_dir_all(dir.join("films")).unwrap();
        let html = "<meta name=duration content=0.5><body><script src=\"/core/engine/page-clock.js\"></script>";
        let page = PageSource::from_html(html, &dir.join("films"));
        let err = FrameRenderer::new(&page, (4, 2)).err().expect("no clock must fail");
        assert_eq!(err.code, ExitCode::Contract);
        assert!(err.error.contains("page-clock.js") && err.fix.contains("--root"), "{} / {}", err.error, err.fix);
        assert!(crate::check::check_source(&page).page_problems.iter().any(|p| p.contains("page-clock.js")));
        std::fs::write(dir.join("root/core/engine/page-clock.js"), "").unwrap();
        let rooted = PageSource::from_html(html, &dir.join("films")).with_root(Some(&dir.join("root")));
        assert!(rooted.core_problem().is_none());
        let bare = |css: &str| PageSource::from_html(&format!("<style>{css}</style><body>hi"), &dir.join("films")).core_problem();
        assert!(bare("").is_none());
        assert!(bare("p { transition-timing-function: var(--ease-out-quint) }").is_some_and(|p| p.contains("--ease-out-quint") && p.contains("presets.js")));
        assert!(bare(":root { --ease-mine: linear } p { transition-timing-function: var(--ease-mine) }").is_none());
        assert!(bare("p { transition-timing-function: var(--ease-out-quint, ease) }").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn size_parse_rejects_junk() {
        assert_eq!(parse_size("1920x1080").unwrap(), (1920, 1080));
        assert!(parse_size("1920").is_err());
        assert!(parse_size("0x5").is_err());
    }

    #[test]
    fn aspect_keeps_the_long_edge() {
        assert_eq!(size_for_aspect("16:9", (1920, 1080)).unwrap(), (1920, 1080));
        assert_eq!(size_for_aspect("9:16", (1920, 1080)).unwrap(), (1080, 1920));
        assert_eq!(size_for_aspect("1:1", (1920, 1080)).unwrap(), (1920, 1920));
        assert!(size_for_aspect("16-9", (1920, 1080)).is_err());
    }

    #[test]
    fn size_is_capped_and_even() {
        assert_eq!(parse_size("1921x1080").unwrap(), (1922, 1080));
        assert_eq!(parse_size("3x3").unwrap(), (4, 4));
        assert!(parse_size("8192x4320").is_ok());
        assert!(parse_size("8193x100").is_err());
        assert!(parse_size("8192x8192").is_err());
        assert!(parse_size("4294967295x2").is_err());
        assert!(parse_size("70000x70000").is_err());
        assert!(size_for_aspect("1:1", (u32::MAX, 1080)).is_err());
        assert_eq!(size_for_aspect("1:1", (1921, 1080)).unwrap(), (1922, 1922));
    }

    #[test]
    fn plan_refuses_huge_sizes_rates_and_lengths() {
        let page = PageSource::from_html(PAGE, Path::new("."));
        assert_eq!(plan_for(&page, &RenderOpts { size: (1921, 1080), ..opts(1) }).unwrap().size, (1922, 1080));
        assert!(plan_for(&page, &RenderOpts { size: (100_000, 100_000), ..opts(1) }).is_err());
        assert!(plan_for(&page, &RenderOpts { fps: 10_000.0, ..opts(1) }).is_err());
        assert!(plan_for(&page, &RenderOpts { fps: f64::NAN, ..opts(1) }).is_err());
        assert!(plan_for(&lasting(1e9), &opts(1)).is_err());
        assert!(plan_for(&lasting(f64::INFINITY), &opts(1)).is_err());
        assert!(plan_for(&lasting(3600.0), &RenderOpts { fps: 240.0, ..opts(1) }).is_ok());
    }
}
