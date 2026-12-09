//! `PageRenderer`: page.html in, RGBA frame out. The page scripts and animations run in ve-js, the styles come from ve-style,
//! the boxes from ve-layout, the display list from ve-paint and the pixels from the GPU (or the CPU when there is no adapter).

mod computed;
mod design;
mod host;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::path::Path;
use std::time::Instant;

use ve_comp::{CompError, CpuCompositor, GpuCompositor};
use ve_dom::Document;
use ve_encode::{Frame, PixelFormat};
use ve_js::{JsError, JsPage, PageOptions};
use ve_layout::load_font_registry;
use ve_paint::{DisplayItem, DisplayList, RasterImage};
use ve_style::{StyleEngine, collect_style_sources};

pub use host::Timings;
use design::{Design, fit_list};
use host::{EngineHost, SharedRef, Shared};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("io: {0}")]
    Io(String),
    #[error("page script: {0}")]
    Js(#[from] JsError),
    #[error("layout failed")]
    Layout,
    #[error("the page cannot be drawn faithfully:\n{0}")]
    Unfaithful(String),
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
    Gpu(Box<GpuCompositor>),
    Cpu(Box<CpuCompositor>),
}

impl Backend {
    /// The CPU path is the default: the GPU blur pass gives different pixels from run to run (`determinism` shows it), so `VE_BACKEND=gpu` opts in.
    fn new() -> Result<Backend, CompError> {
        match std::env::var("VE_BACKEND").as_deref() {
            Ok("gpu") => Ok(Backend::Gpu(Box::new(GpuCompositor::new()?))),
            Ok("cpu") | Ok("") | Err(_) => Ok(Backend::Cpu(Box::new(CpuCompositor::new()))),
            Ok(other) => Err(CompError::Render(format!("VE_BACKEND={other} is not gpu or cpu"))),
        }
    }

    fn insert_font(&mut self, id: u64, data: std::sync::Arc<Vec<u8>>) {
        match self {
            Backend::Gpu(g) => g.builder_mut().fonts.insert(id, data, 0),
            Backend::Cpu(c) => c.insert_font(id, data, 0),
        }
    }

    fn render_into(&mut self, list: &DisplayList, out: &mut Frame) -> Result<(), CompError> {
        match self {
            Backend::Gpu(g) => g.render_into(list, out),
            Backend::Cpu(c) => c.render_into(list, out),
        }
    }
}

pub struct PageRenderer {
    js: JsPage,
    shared: SharedRef,
    backend: Backend,
    registered: HashSet<u64>,
    rasters: HashMap<u32, (u64, Arc<RasterImage>)>,
    size: (u32, u32),
    design: Design,
    out: Frame,
    pub missing_fonts: Vec<String>,
    recorded: Vec<String>,
    pub timings: Timings,
}

impl PageRenderer {
    /// Run on the thread that renders: the V8 isolate inside cannot move between threads.
    pub fn open(path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let html = std::fs::read_to_string(path).map_err(|e| RenderError::Io(format!("{}: {e}", path.display())))?;
        Self::from_html(&html, path, size)
    }

    /// `path` names the page for relative urls; it need not exist when the page has none.
    pub fn from_html(html: &str, path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let _ = ve_dom::diag::take_problems();
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let doc = Document::parse(html);
        let design = Design::for_output(doc.meta_content("aspect"), size);
        let mut style = StyleEngine::new(collect_style_sources(&doc, &base));
        style.set_viewport(design.size.0 as f32, design.size.1 as f32);
        let (fonts, missing_fonts) = load_font_registry(style.font_faces(), &base);
        let shared = Shared::new(style, fonts, design.size);
        let host = EngineHost::new(base, design.size, shared.clone());
        let options = PageOptions { width: design.size.0, height: design.size.1, aspect: design.aspect.clone(), host: Some(Box::new(host)), ..Default::default() };
        let js = JsPage::from_html(html, &path, options)?;
        Ok(PageRenderer {
            js,
            shared,
            backend: Backend::new()?,
            registered: HashSet::new(),
            rasters: HashMap::new(),
            size,
            design,
            out: Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() },
            missing_fonts,
            recorded: Vec::new(),
            timings: Timings::default(),
        })
    }

    /// Evaluates an expression in the page (a promise is awaited) and returns it as JSON text.
    pub fn eval_json(&mut self, expression: &str) -> Result<String, RenderError> {
        Ok(self.js.eval_json(expression)?)
    }

    pub fn page_errors(&mut self) -> Vec<String> {
        self.js.errors()
    }

    /// Everything that makes the frames differ from what the page asks for: `@font-face` sources that did not load,
    /// uncaught page errors, and css or layout input the engine did not understand. Empty means the render is faithful so far.
    pub fn problems(&mut self) -> Vec<String> {
        for p in ve_dom::diag::take_problems() {
            if !self.recorded.contains(&p) {
                self.recorded.push(p);
            }
        }
        let mut out: Vec<String> = self.missing_fonts.iter().map(|f| format!("font not loaded: {f}")).collect();
        out.extend(self.js.errors().into_iter().map(|e| format!("page script error: {e}")));
        out.extend(self.recorded.iter().cloned());
        out
    }

    /// `Err(Unfaithful)` when `problems` is not empty.
    pub fn check_faithful(&mut self) -> Result<(), RenderError> {
        let problems = self.problems();
        if problems.is_empty() { Ok(()) } else { Err(RenderError::Unfaithful(problems.join("\n"))) }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    fn list_at(&mut self, t_ms: f64) -> Result<(DisplayList, std::rc::Rc<ve_layout::LayoutTree>), RenderError> {
        let t = Instant::now();
        self.js.seek(t_ms)?;
        let shared = self.shared.clone();
        let rasters = &mut self.rasters;
        let made = self.js.with_state(|s| {
            let images = canvas_images(s, rasters);
            let samples = s.sample();
            if std::env::var("VE_DEBUG_S").is_ok() {
                eprintln!("T={t_ms}");
                for v in &samples {
                    eprintln!("S {:?} {} {}", v.node, v.property, v.value.css());
                }
            }
            shared.borrow_mut().list(&s.document, &samples, &images)
        });
        self.shared.borrow_mut().timings.js += t.elapsed();
        if std::env::var("VE_DEBUG").is_ok()
            && let Some((l, _)) = &made
        {
            eprintln!("list bg {:?} items {}", l.background, l.items.len());
        }
        let made = made.map(|(list, tree)| (fit_list(list, &self.design, self.size), tree));
        made.ok_or_else(|| match self.check_faithful() {
            Err(e) => e,
            Ok(()) => RenderError::Layout,
        })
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

fn connected(doc: &Document, mut node: ve_dom::NodeId) -> bool {
    while node != doc.root() {
        match doc.parent(node) {
            Some(p) => node = p,
            None => return false,
        }
    }
    true
}

/// The pixels of every canvas in the page a script drew on, copied again only when the canvas changed since the last frame.
fn canvas_images(s: &ve_js::PageState, cache: &mut HashMap<u32, (u64, Arc<RasterImage>)>) -> HashMap<ve_dom::NodeId, Arc<RasterImage>> {
    let mut out = HashMap::new();
    for (id, canvas) in &s.canvases {
        if !connected(&s.document, ve_dom::NodeId(*id)) {
            continue;
        }
        let fresh = cache.get(id).is_some_and(|(v, _)| *v == canvas.version);
        if !fresh {
            let pm = canvas.pixmap();
            let image = RasterImage { width: pm.width(), height: pm.height(), serial: ((*id as u64) << 40) | canvas.version, rgba: pm.data().to_vec() };
            cache.insert(*id, (canvas.version, Arc::new(image)));
        }
        out.insert(ve_dom::NodeId(*id), cache[id].1.clone());
    }
    out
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
