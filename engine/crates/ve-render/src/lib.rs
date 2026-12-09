//! `PageRenderer`: page.html in, RGBA frame out, through ve-style, ve-layout, ve-paint and the GPU compositor.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ve_comp::{CompError, GpuCompositor};
use ve_dom::Document;
use ve_encode::{Frame, PixelFormat};
use ve_layout::{FontRegistry, LayoutEngine, LayoutError, TaffyLayout, Viewport, load_font_registry};
use ve_paint::build_display_list_with_doc;
use ve_style::{StyleEngine, collect_style_sources};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("io: {0}")]
    Io(String),
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error(transparent)]
    Comp(#[from] CompError),
}

/// The shape `ve-cli`'s `FrameRenderer` has: one frame per call, a pure function of `t_ms`.
pub trait FrameSource {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, RenderError>;
}

/// Wall time of each stage of the last frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timings {
    pub style: Duration,
    pub layout: Duration,
    pub paint: Duration,
    pub gpu: Duration,
}

pub struct PageRenderer {
    doc: Document,
    style: StyleEngine,
    fonts: FontRegistry,
    layout: TaffyLayout,
    gpu: GpuCompositor,
    registered: std::collections::HashSet<u64>,
    size: (u32, u32),
    out: Frame,
    pub missing_fonts: Vec<String>,
    pub timings: Timings,
}

impl PageRenderer {
    pub fn open(path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let html = std::fs::read_to_string(path).map_err(|e| RenderError::Io(format!("{}: {e}", path.display())))?;
        let base: PathBuf = path.parent().map(Path::to_path_buf).unwrap_or_default();
        Self::from_html(&html, &base, size)
    }

    pub fn from_html(html: &str, base_dir: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let doc = Document::parse(html);
        let mut style = StyleEngine::new(collect_style_sources(&doc, base_dir));
        style.set_viewport(size.0 as f32, size.1 as f32);
        let (fonts, missing_fonts) = load_font_registry(style.font_faces(), base_dir);
        Ok(PageRenderer {
            doc,
            style,
            fonts,
            layout: TaffyLayout::new(),
            gpu: GpuCompositor::new()?,
            registered: Default::default(),
            size,
            out: Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() },
            missing_fonts,
            timings: Timings::default(),
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }
}

impl FrameSource for PageRenderer {
    /// `t_ms` is ignored until ve-anim is wired in.
    fn frame_at(&mut self, _t_ms: f64) -> Result<Frame, RenderError> {
        let t0 = Instant::now();
        let styles = self.style.resolve(&self.doc);
        let t1 = Instant::now();
        let viewport = Viewport { width: self.size.0 as f32, height: self.size.1 as f32, scale: 1.0 };
        let tree = self.layout.layout(&self.doc, &styles, &self.fonts, viewport)?;
        let t2 = Instant::now();
        for (id, bytes) in &tree.font_data {
            if self.registered.insert(*id) {
                self.gpu.builder_mut().fonts.insert(*id, bytes.clone(), 0);
            }
        }
        let list = build_display_list_with_doc(&self.doc, &tree, &styles, self.size.0, self.size.1);
        let t3 = Instant::now();
        self.gpu.render_into(&list, &mut self.out)?;
        let t4 = Instant::now();
        self.timings = Timings { style: t1 - t0, layout: t2 - t1, paint: t3 - t2, gpu: t4 - t3 };
        Ok(self.out.clone())
    }
}
