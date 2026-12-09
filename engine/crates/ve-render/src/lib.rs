//! `PageRenderer`: page.html in, RGBA frame out. The page scripts and animations run in ve-js, the styles come from ve-style,
//! the boxes from ve-layout, the display list from ve-paint and the pixels from the GPU (or the CPU when there is no adapter).

mod host;

use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use ve_comp::CompError;
#[cfg(feature = "cpu")]
use ve_comp::CpuCompositor;
#[cfg(feature = "gpu")]
use ve_comp::GpuCompositor;
use ve_dom::Document;
use ve_encode::{Frame, PixelFormat};
use ve_js::{JsError, JsPage, PageOptions};
use ve_layout::load_font_registry;
use ve_paint::{DisplayItem, DisplayList};
use ve_style::{StyleEngine, collect_style_sources};

pub use host::Timings;
use host::{EngineHost, SharedRef, Shared};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("io: {0}")]
    Io(String),
    #[error("page script: {0}")]
    Js(#[from] JsError),
    #[error("layout failed")]
    Layout,
    #[error(transparent)]
    Comp(#[from] CompError),
}

/// The shape of `ve-cli`'s `Renderer`: a frame is a pure function of `t_ms`.
pub trait FrameSource {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, RenderError>;

    /// Pixels the fastest moving box travels between `t_ms` and `next_ms`.
    fn travel_px(&mut self, _t_ms: f64, _next_ms: f64) -> Result<f64, RenderError> {
        Ok(0.0)
    }
}

enum Backend {
    #[cfg(feature = "gpu")]
    Gpu(Box<GpuCompositor>),
    #[cfg(feature = "cpu")]
    Cpu(Box<CpuCompositor>),
}

impl Backend {
    /// The GPU when it exists and `VE_BACKEND` is not `cpu`; the CPU path otherwise.
    fn new() -> Backend {
        #[cfg(feature = "gpu")]
        if std::env::var("VE_BACKEND").map_or(true, |v| v != "cpu")
            && let Ok(g) = GpuCompositor::new()
        {
            return Backend::Gpu(Box::new(g));
        }
        #[cfg(feature = "cpu")]
        return Backend::Cpu(Box::new(CpuCompositor::new()));
        #[cfg(not(feature = "cpu"))]
        panic!("no usable backend: the GPU is missing and the cpu feature is off")
    }

    fn insert_font(&mut self, id: u64, data: std::sync::Arc<Vec<u8>>) {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.builder_mut().fonts.insert(id, data, 0),
            #[cfg(feature = "cpu")]
            Backend::Cpu(c) => c.insert_font(id, data, 0),
        }
    }

    fn render_into(&mut self, list: &DisplayList, out: &mut Frame) -> Result<(), CompError> {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.render_into(list, out),
            #[cfg(feature = "cpu")]
            Backend::Cpu(c) => c.render_into(list, out),
        }
    }
}

pub struct PageRenderer {
    js: JsPage,
    shared: SharedRef,
    backend: Backend,
    registered: HashSet<u64>,
    size: (u32, u32),
    out: Frame,
    pub missing_fonts: Vec<String>,
    pub timings: Timings,
    /// The lists of the last few seeks, newest last: motion blur asks for the same `t` again as the next frame's start.
    recent: Vec<(u64, Rc<DisplayList>, Rc<ve_layout::LayoutTree>)>,
}

const RECENT_LISTS: usize = 4;

impl PageRenderer {
    /// Run on the thread that renders: the V8 isolate inside cannot move between threads.
    pub fn open(path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let html = std::fs::read_to_string(path).map_err(|e| RenderError::Io(format!("{}: {e}", path.display())))?;
        Self::from_html(&html, path, size)
    }

    /// `path` names the page for relative urls; it need not exist when the page has none.
    pub fn from_html(html: &str, path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let doc = Document::parse(html);
        let mut style = StyleEngine::new(collect_style_sources(&doc, &base));
        style.set_viewport(size.0 as f32, size.1 as f32);
        let (fonts, missing_fonts) = load_font_registry(style.font_faces(), &base);
        let shared = Shared::new(style, fonts, size);
        let host = EngineHost::new(base, size, shared.clone());
        let options = PageOptions { width: size.0, height: size.1, host: Some(Box::new(host)), ..Default::default() };
        let js = JsPage::from_html(html, &path, options)?;
        Ok(PageRenderer {
            js,
            shared,
            backend: Backend::new(),
            registered: HashSet::new(),
            size,
            out: Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() },
            missing_fonts,
            timings: Timings::default(),
            recent: Vec::new(),
        })
    }

    pub fn page_errors(&mut self) -> Vec<String> {
        self.js.errors()
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    fn list_at(&mut self, t_ms: f64) -> Result<(Rc<DisplayList>, Rc<ve_layout::LayoutTree>), RenderError> {
        if let Some((_, l, tree)) = self.recent.iter().find(|(k, ..)| *k == t_ms.to_bits()) {
            return Ok((l.clone(), tree.clone()));
        }
        let t = Instant::now();
        self.js.seek(t_ms)?;
        let shared = self.shared.clone();
        let made = self.js.with_state(|s| {
            let samples = s.sample();
            shared.borrow_mut().list(&s.document, &samples)
        });
        self.shared.borrow_mut().timings.js += t.elapsed();
        let (list, tree) = made.ok_or(RenderError::Layout)?;
        let list = Rc::new(list);
        if self.recent.len() == RECENT_LISTS {
            self.recent.remove(0);
        }
        self.recent.push((t_ms.to_bits(), list.clone(), tree.clone()));
        Ok((list, tree))
    }
}

impl FrameSource for PageRenderer {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, RenderError> {
        self.shared.borrow_mut().timings = Timings::default();
        let (list, tree) = self.list_at(t_ms)?;
        for (id, bytes) in &tree.font_data {
            if self.registered.insert(*id) {
                self.backend.insert_font(*id, bytes.clone());
            }
        }
        let t = Instant::now();
        self.backend.render_into(&list, &mut self.out)?;
        let mut timings = self.shared.borrow().timings;
        timings.gpu = t.elapsed();
        #[cfg(feature = "gpu")]
        if let Backend::Gpu(g) = &self.backend {
            (timings.gpu, timings.readback) = g.last_split;
        }
        timings.js = timings.js.saturating_sub(timings.style + timings.layout + timings.paint);
        self.timings = timings;
        Ok(self.out.clone())
    }

    fn travel_px(&mut self, t_ms: f64, next_ms: f64) -> Result<f64, RenderError> {
        let (a, _) = self.list_at(t_ms)?;
        let (b, _) = self.list_at(next_ms)?;
        Ok(travel(&a, &b))
    }
}

/// The largest move of any layer origin between two lists of the same page.
fn travel(a: &DisplayList, b: &DisplayList) -> f64 {
    let layers = |l: &DisplayList| -> Vec<(f64, f64)> {
        l.items
            .iter()
            .filter_map(|i| match i {
                DisplayItem::PushLayer(p) => Some((p.transform.0[4], p.transform.0[5])),
                _ => None,
            })
            .collect()
    };
    let (la, lb) = (layers(a), layers(b));
    if la.len() != lb.len() {
        return 0.0;
    }
    la.iter().zip(&lb).map(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1)).fold(0.0, f64::max)
}
