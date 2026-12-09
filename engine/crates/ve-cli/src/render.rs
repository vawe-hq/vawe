use std::path::{Path, PathBuf};
use std::time::Instant;

use ve_anim::AnimationTimeline;
use ve_comp::{Compositor, CpuSolidCompositor};
use ve_dom::Document;
use ve_encode::{EncodeConfig, FfmpegSink, Frame, FrameSink, PixelFormat};
use ve_layout::{FontRegistry, LayoutEngine, ViewportOnlyLayout, Viewport};
use ve_paint::build_display_list;
use ve_style::{StyleEngine, StyleSources, collect_style_sources};

use crate::exit::{CliError, ExitCode};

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

#[derive(Clone, Debug)]
pub struct RenderOpts {
    pub fps: f64,
    pub duration: Option<f64>,
    pub size: (u32, u32),
}

pub fn frame_count(page: &PageSource, opts: &RenderOpts) -> Result<u64, CliError> {
    let duration = match opts.duration {
        Some(d) => d,
        None => page.meta_duration()?,
    };
    Ok((duration * opts.fps).round().max(1.0) as u64)
}

/// Renders every frame in order into `sink`; returns the frame count.
pub fn render_to_sink(page: &PageSource, opts: &RenderOpts, sink: &mut dyn FrameSink) -> Result<u64, CliError> {
    let n = frame_count(page, opts)?;
    let mut renderer = FrameRenderer::new(page, opts.size);
    for i in 0..n {
        let frame = renderer.frame_at(i as f64 * 1000.0 / opts.fps)?;
        sink.write_frame(&frame)?;
    }
    sink.finish()?;
    Ok(n)
}

pub fn run_render(path: &Path, opts: &RenderOpts, out: &Path) -> Result<(), CliError> {
    let page = PageSource::load(path)?;
    let mut sink = FfmpegSink::spawn(&EncodeConfig { width: opts.size.0, height: opts.size.1, fps: opts.fps, format: PixelFormat::Rgba8, crf: 18, out: out.to_path_buf() })?;
    let start = Instant::now();
    let n = render_to_sink(&page, opts, &mut sink)?;
    println!("rendered {n} frames in {:.2} s: {}", start.elapsed().as_secs_f64(), out.display());
    Ok(())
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

    #[test]
    fn renders_meta_duration_in_body_colour() {
        let page = PageSource::from_html("<meta name=duration content=0.5><style>body{background:#336699}</style><body>", Path::new("."));
        let mut sink = MemorySink::default();
        let opts = RenderOpts { fps: 10.0, duration: None, size: (4, 2) };
        assert_eq!(render_to_sink(&page, &opts, &mut sink).unwrap(), 5);
        assert_eq!(&sink.frames[0].data[..4], &[0x33, 0x66, 0x99, 255]);
    }

    #[test]
    fn size_parse_rejects_junk() {
        assert_eq!(parse_size("1920x1080").unwrap(), (1920, 1080));
        assert!(parse_size("1920").is_err());
        assert!(parse_size("0x5").is_err());
    }
}
