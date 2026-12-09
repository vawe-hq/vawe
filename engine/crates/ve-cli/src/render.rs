use std::path::{Path, PathBuf};
use std::time::Instant;

use ve_anim::AnimationTimeline;
use ve_comp::{Compositor, CpuSolidCompositor};
use ve_dom::Document;
use ve_encode::{EncodeConfig, FfmpegSink, Frame, PixelFormat, Quality};
use ve_layout::{FontRegistry, LayoutEngine, ViewportOnlyLayout, Viewport};
use ve_paint::build_display_list;
use ve_style::{StyleEngine, StyleSources, collect_style_sources};

use crate::exit::{CliError, ExitCode};
use crate::fake::FakeRenderer;
use crate::meta::{fnv1a, json_string, write_meta};
use crate::pipeline::{RenderPlan, auto_workers, render_frames};

/// A page read from disk: parsed once, shared read-only; each worker clones the `Document`.
pub struct PageSource {
    pub path: PathBuf,
    pub base_dir: PathBuf,
    pub doc: Document,
    pub styles: StyleSources,
}

impl PageSource {
    pub fn load(path: &Path) -> Result<PageSource, CliError> {
        let html = std::fs::read_to_string(path).map_err(|e| CliError::io(path, &e))?;
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut page = PageSource::from_html(&html, &base);
        page.path = path.to_path_buf();
        Ok(page)
    }

    pub fn from_html(html: &str, base_dir: &Path) -> PageSource {
        let doc = Document::parse(html);
        let styles = collect_style_sources(&doc, base_dir);
        PageSource { path: PathBuf::new(), base_dir: base_dir.to_path_buf(), doc, styles }
    }

    /// `<meta name="duration">` in seconds.
    pub fn meta_duration(&self) -> Result<f64, CliError> {
        let raw = self.doc.meta_content("duration").ok_or_else(|| {
            CliError::new(ExitCode::Contract, "the page has no <meta name=\"duration\">", "add <meta name=\"duration\" content=\"3\"> or pass --duration")
        })?;
        raw.trim().parse::<f64>().ok().filter(|d| *d > 0.0).ok_or_else(|| {
            CliError::new(ExitCode::Contract, format!("duration {raw:?} is not a positive number of seconds"), "use a number such as 12.4, or pass --duration (auto is not supported yet)")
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
}

impl Renderer for FrameRenderer {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
        FrameRenderer::frame_at(self, t_ms)
    }
}

/// One worker's pipeline. A frame is a pure function of `t_ms`: nothing carries over between calls.
pub struct FrameRenderer {
    doc: Document,
    engine: StyleEngine,
    timeline: AnimationTimeline,
    fonts: FontRegistry,
    layout: Box<dyn LayoutEngine>,
    comp: Box<dyn Compositor>,
    size: (u32, u32),
}

impl FrameRenderer {
    pub fn new(page: &PageSource, size: (u32, u32)) -> FrameRenderer {
        FrameRenderer {
            doc: page.doc.clone(),
            engine: StyleEngine::new(page.styles.clone()),
            timeline: AnimationTimeline::new(),
            fonts: FontRegistry::default(),
            layout: Box::new(ViewportOnlyLayout),
            comp: Box::new(CpuSolidCompositor),
            size,
        }
    }

    pub fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
        self.timeline.seek(t_ms);
        let styles = self.engine.resolve(&self.doc);
        let viewport = Viewport { width: self.size.0 as f32, height: self.size.1 as f32, scale: 1.0 };
        let tree = self.layout.layout(&self.doc, &styles, &self.fonts, viewport)?;
        let list = build_display_list(&tree, &styles, self.size.0, self.size.1);
        let mut frame = self.comp.render(&list)?;
        debug_assert_eq!(frame.format, PixelFormat::Rgba8);
        frame.format = PixelFormat::Rgba8;
        Ok(frame)
    }
}

pub fn parse_size(s: &str) -> Result<(u32, u32), CliError> {
    let bad = || CliError::new(ExitCode::Usage, format!("--size {s:?} is not WIDTHxHEIGHT"), "use for example --size 1920x1080");
    let (w, h) = s.split_once('x').ok_or_else(bad)?;
    let (w, h) = (w.parse::<u32>().map_err(|_| bad())?, h.parse::<u32>().map_err(|_| bad())?);
    if w == 0 || h == 0 {
        return Err(bad());
    }
    Ok((w, h))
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
    let even = |v: f64| ((v / 2.0).round() as u32).max(1) * 2;
    Ok(if w >= h { (even(long), even(long * h as f64 / w as f64)) } else { (even(long * w as f64 / h as f64), even(long)) })
}

#[derive(Clone, Debug)]
pub struct RenderOpts {
    pub fps: f64,
    pub duration: Option<f64>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub size: (u32, u32),
    pub quality: Quality,
    pub blur: u32,
    pub workers: Option<usize>,
    pub videotoolbox: bool,
    pub fake: bool,
}

pub fn plan_for(page: &PageSource, opts: &RenderOpts) -> Result<RenderPlan, CliError> {
    let duration = match opts.duration {
        Some(d) => d,
        None => page.meta_duration()?,
    };
    let from = opts.from.unwrap_or(0.0);
    let to = opts.to.unwrap_or(duration);
    if from < 0.0 || to <= from {
        return Err(CliError::new(ExitCode::Usage, format!("the range --from {from} --to {to} is empty"), "use --from smaller than --to, both in seconds"));
    }
    let first_frame = (from * opts.fps).round() as u64;
    let frames = ((to * opts.fps).round() as u64).saturating_sub(first_frame).max(1);
    let workers = opts.workers.unwrap_or_else(|| auto_workers(frames));
    Ok(RenderPlan { fps: opts.fps, first_frame, frames, size: opts.size, blur: opts.blur, workers })
}

pub fn run_render(path: &Path, opts: &RenderOpts, out: &Path) -> Result<(), CliError> {
    let page = PageSource::load(path)?;
    let plan = plan_for(&page, opts)?;
    let mut sink = FfmpegSink::spawn(&EncodeConfig {
        width: plan.size.0,
        height: plan.size.1,
        fps: plan.fps,
        format: PixelFormat::Rgba8,
        quality: opts.quality,
        videotoolbox: opts.videotoolbox,
        audio: None,
        out: out.to_path_buf(),
    })?;
    let start = Instant::now();
    let size = plan.size;
    let fake = opts.fake;
    let factory = move || -> Result<Box<dyn Renderer>, CliError> {
        if fake {
            return Ok(Box::new(FakeRenderer::new(size)));
        }
        Ok(Box::new(FrameRenderer::new(&PageSource::load(path)?, size)))
    };
    let n = render_frames(&plan, &factory, &mut sink)?;
    let secs = start.elapsed().as_secs_f64();
    write_meta(out, &render_meta(path, &plan, opts, out, n, secs)?)?;
    println!("rendered {n} frames in {secs:.2} s on {} worker(s): {}", plan.workers, out.display());
    Ok(())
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

pub fn run_still(path: &Path, t_secs: f64, size: (u32, u32), out: &Path) -> Result<(), CliError> {
    let page = PageSource::load(path)?;
    let frame = FrameRenderer::new(&page, size).frame_at(t_secs * 1000.0)?;
    ve_encode::write_png(&frame, out)?;
    println!("still at {t_secs} s: {}", out.display());
    Ok(())
}

pub fn run_bench(path: &Path, frames: u64, size: (u32, u32)) -> Result<(), CliError> {
    let page = PageSource::load(path)?;
    let mut renderer = FrameRenderer::new(&page, size);
    let start = Instant::now();
    for i in 0..frames {
        renderer.frame_at(i as f64 * 1000.0 / 60.0)?;
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / frames.max(1) as f64;
    println!("bench: {frames} frames at {}x{}: {ms:.3} ms per frame", size.0, size.1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_encode::MemorySink;

    const PAGE: &str = "<meta name=duration content=0.5><style>body{background:#336699}</style><body>";

    fn opts(workers: usize) -> RenderOpts {
        RenderOpts { fps: 10.0, duration: None, from: None, to: None, size: (4, 2), quality: Quality::Draft, blur: 1, workers: Some(workers), videotoolbox: false, fake: false }
    }

    #[test]
    fn renders_meta_duration_in_body_colour() {
        let page = PageSource::from_html(PAGE, Path::new("."));
        let plan = plan_for(&page, &opts(1)).unwrap();
        let factory = || -> Result<Box<dyn Renderer>, CliError> { Ok(Box::new(FrameRenderer::new(&PageSource::from_html(PAGE, Path::new(".")), (4, 2)))) };
        let mut sink = MemorySink::default();
        assert_eq!(render_frames(&plan, &factory, &mut sink).unwrap(), 5);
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
}
