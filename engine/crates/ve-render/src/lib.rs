//! `PageRenderer`: page.html in, RGBA frame out. The page scripts and animations run in ve-js, the styles come from ve-style,
//! the boxes from ve-layout, the display list from ve-paint and the pixels from the GPU (or the CPU when there is no adapter).

mod design;
mod host;
pub mod snapshot;
mod video;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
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
use ve_paint::{DisplayItem, DisplayList, RasterImage};
use ve_style::collect_style_sources;

use design::{Design, fit_list};
pub use host::Timings;
use host::{EngineHost, Shared, SharedRef};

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

    /// The rounded mean of the frames at `times`, as `ve_comp::accumulate` of them.
    fn frame_blurred(&mut self, times: &[f64]) -> Result<Frame, RenderError> {
        let mut frames = Vec::with_capacity(times.len());
        for t in times {
            frames.push(self.frame_at(*t)?);
        }
        ve_comp::accumulate(&frames).ok_or_else(|| RenderError::Comp(CompError::Render("no subframes".into())))
    }
}

enum Backend {
    #[cfg(feature = "gpu")]
    Gpu(Box<GpuCompositor>),
    #[cfg(feature = "cpu")]
    Cpu(Box<CpuCompositor>),
}

impl Backend {
    /// The GPU when it exists, the CPU path otherwise or when `VE_BACKEND=cpu`; `VE_BACKEND=gpu` fails without a GPU.
    fn new() -> Result<Backend, CompError> {
        let wanted = std::env::var("VE_BACKEND").unwrap_or_else(|_| String::new());
        if !matches!(wanted.as_str(), "" | "cpu" | "gpu") {
            return Err(CompError::Render(format!("VE_BACKEND={wanted} is not gpu or cpu")));
        }
        #[cfg(feature = "gpu")]
        if wanted != "cpu" {
            match GpuCompositor::new() {
                Ok(g) => return Ok(Backend::Gpu(Box::new(g))),
                Err(e) if wanted == "gpu" => return Err(e),
                Err(_) => {}
            }
        }
        #[cfg(feature = "cpu")]
        return Ok(Backend::Cpu(Box::new(CpuCompositor::new())));
        #[cfg(not(feature = "cpu"))]
        Err(CompError::Render("no usable backend: the GPU is missing and the cpu feature is off".into()))
    }

    fn on_gpu(&self) -> bool {
        #[cfg(feature = "gpu")]
        if let Backend::Gpu(_) = self {
            return true;
        }
        false
    }

    fn insert_font(&mut self, id: u64, data: std::sync::Arc<Vec<u8>>) {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.builder_mut().fonts.insert(id, data, 0),
            #[cfg(feature = "cpu")]
            Backend::Cpu(c) => c.insert_font(id, data, 0),
        }
    }

    fn take_filter_time(&mut self) -> std::time::Duration {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.take_filter_time(),
            #[cfg(feature = "cpu")]
            Backend::Cpu(_) => std::time::Duration::ZERO,
        }
    }

    /// Starts one frame. The GPU only submits it; the CPU draws it now and hands it back.
    fn submit_one(&mut self, list: &Rc<DisplayList>) -> Result<Option<Frame>, CompError> {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.submit_frame(list).map(|()| None),
            #[cfg(feature = "cpu")]
            Backend::Cpu(c) => {
                let mut out = empty_frame();
                c.render_into(list, &mut out)?;
                Ok(Some(out))
            }
        }
    }

    fn begin_blurred(&mut self) {
        #[cfg(feature = "gpu")]
        if let Backend::Gpu(g) = self {
            g.begin_accumulation();
        }
    }

    /// Drawn and summed on the GPU while the next subframe's list is built; the CPU path draws each into `frames`.
    fn add_subframe(&mut self, list: &Rc<DisplayList>, frames: &mut Vec<Frame>) -> Result<(), CompError> {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.add_subframe(list),
            #[cfg(feature = "cpu")]
            Backend::Cpu(c) => {
                let mut out = empty_frame();
                c.render_into(list, &mut out)?;
                frames.push(out);
                Ok(())
            }
        }
    }

    fn submit_blurred(&mut self, frames: &[Frame]) -> Result<Option<Frame>, CompError> {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.submit_accumulation().map(|()| None),
            #[cfg(feature = "cpu")]
            Backend::Cpu(_) => ve_comp::accumulate(frames).map(Some).ok_or_else(|| CompError::Render("no subframes".into())),
        }
    }

    /// The oldest frame the GPU was given; the CPU path never has one waiting.
    fn collect(&mut self, out: &mut Frame) -> Result<(), CompError> {
        match self {
            #[cfg(feature = "gpu")]
            Backend::Gpu(g) => g.collect(out),
            #[cfg(feature = "cpu")]
            Backend::Cpu(_) => Err(CompError::Render("the CPU path has no frame in flight".into())),
        }
    }
}

fn empty_frame() -> Frame {
    Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() }
}

/// A submitted frame: its stage times so far, and the pixels when the backend drew it at once.
struct InFlight {
    timings: Timings,
    drawn: Option<Frame>,
}

/// The fps `bin/vawe frame` tells a page it renders at (`resolveFrame` with `final`).
pub const STILL_FPS: f64 = 60.0;

/// What a page is opened with besides its html and its size.
#[derive(Clone, Debug)]
pub struct PageSetup {
    /// The query string with its `?`, read as `location.search`.
    pub search: String,
    /// The folder `/core/...` urls resolve against.
    pub root: Option<PathBuf>,
    /// The aspect the page reads, when it is not the one of its `<meta name="aspect">`.
    pub aspect: Option<String>,
    pub render_fps: f64,
    /// The length of an `auto` page in seconds, read as `vawe.duration`.
    pub duration: Option<f64>,
    /// A script run before the page's own scripts, or empty.
    pub init: String,
    pub limits: ve_js::Limits,
    /// Keep the alpha of the page's ground instead of painting it over white.
    pub clear: bool,
}

impl Default for PageSetup {
    fn default() -> Self {
        PageSetup {
            search: String::new(),
            root: None,
            aspect: None,
            render_fps: STILL_FPS,
            duration: None,
            init: String::new(),
            limits: ve_js::Limits::default(),
            clear: false,
        }
    }
}

pub struct PageRenderer {
    js: JsPage,
    shared: SharedRef,
    backend: Backend,
    registered: HashSet<u64>,
    rasters: HashMap<u32, (u64, Arc<RasterImage>)>,
    videos: video::Videos,
    size: (u32, u32),
    design: Design,
    out: Frame,
    clear: bool,
    pub missing_fonts: Vec<String>,
    files: std::sync::Arc<ve_paint::ImageCache>,
    recorded: Vec<ve_dom::diag::Unsupported>,
    pub timings: Timings,
    in_flight: std::collections::VecDeque<InFlight>,
    /// The lists of the last few seeks, newest last: motion blur asks for the same `t` again as the next frame's start.
    recent: Vec<(u64, Rc<DisplayList>, Rc<ve_layout::LayoutTree>)>,
}

/// Holds a frame's 16 motion-blur subframes and the travel probe's list at the next frame's start, which that frame draws.
const RECENT_LISTS: usize = 20;

impl PageRenderer {
    /// Run on the thread that renders: the V8 isolate inside cannot move between threads.
    pub fn open(path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        let html = std::fs::read_to_string(path).map_err(|e| RenderError::Io(format!("{}: {e}", path.display())))?;
        Self::from_html(&html, path, size)
    }

    /// `path` names the page for relative urls; it need not exist when the page has none.
    pub fn from_html(html: &str, path: &Path, size: (u32, u32)) -> Result<Self, RenderError> {
        Self::from_html_with(html, path, size, PageSetup::default())
    }

    pub fn from_html_with(html: &str, path: &Path, size: (u32, u32), setup: PageSetup) -> Result<Self, RenderError> {
        let _ = ve_dom::diag::take_problems();
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let base = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        let doc = Document::parse(html);
        let design = Design::for_output(setup.aspect.as_deref().or(doc.meta_content("aspect")), size);
        let sources = collect_style_sources(&doc, &base);
        let mut style = ve_style::typed::StyleEngine::new(sources);
        style.set_viewport(design.size.0 as f32, design.size.1 as f32);
        let contract_root = ve_js::contract_root(&path, setup.root.clone());
        let (fonts, missing_fonts) = load_font_registry(style.font_faces(), &base, &contract_root);
        let files = ve_paint::ImageCache::new(&base, &contract_root);
        let shared = Shared::new(style, fonts, design.size, files.clone());
        shared.borrow_mut().set_device_scale(design.scale(size) as f32);
        shared.borrow_mut().set_dirs(base.clone(), contract_root.clone());
        let host = EngineHost::new(base, contract_root, design.size, shared.clone());
        let options = PageOptions {
            width: design.size.0,
            height: design.size.1,
            device_scale: design.scale(size),
            render_fps: setup.render_fps,
            aspect: design.aspect.clone(),
            duration: setup.duration,
            host: Some(Box::new(host)),
            search: setup.search,
            init: setup.init,
            root_dir: setup.root,
            limits: setup.limits,
        };
        let js = JsPage::from_html(html, &path, options)?;
        shared.borrow_mut().end_page_load();
        Ok(PageRenderer {
            js,
            shared,
            backend: Backend::new()?,
            registered: HashSet::new(),
            rasters: HashMap::new(),
            videos: video::Videos::default(),
            size,
            design,
            out: empty_frame(),
            clear: setup.clear,
            missing_fonts,
            files,
            recorded: Vec::new(),
            timings: Timings::default(),
            in_flight: Default::default(),
            recent: Vec::new(),
        })
    }

    /// Evaluates an expression in the page (a promise is awaited) and returns it as JSON text.
    pub fn eval_json(&mut self, expression: &str) -> Result<String, RenderError> {
        self.recent.clear();
        Ok(self.js.eval_json(expression)?)
    }

    pub fn page_errors(&mut self) -> Vec<String> {
        self.js.errors()
    }

    /// `(level, text)` of every console call of the page.
    pub fn console(&mut self) -> Vec<(String, String)> {
        self.js.console()
    }

    pub fn own_page_seeks(&mut self) -> Result<(), RenderError> {
        Ok(self.js.own_page_seeks()?)
    }

    /// Everything that makes the frames differ from what the page asks for: `@font-face` sources and images that did not load,
    /// uncaught page errors, and css or layout input the engine did not understand. Empty means the render is faithful so far.
    pub fn problems(&mut self) -> Vec<String> {
        for p in ve_dom::diag::take() {
            if !self.recorded.contains(&p) {
                self.recorded.push(p);
            }
        }
        let mut out: Vec<String> = self.missing_fonts.iter().map(|f| format!("font not loaded: {f}")).collect();
        out.extend(self.files.failures());
        out.extend(self.js.errors().into_iter().map(|e| format!("page script error: {e}")));
        out.extend(self.recorded.iter().map(ToString::to_string));
        out
    }

    /// `Err(Unfaithful)` when `problems` holds anything but warnings.
    pub fn check_faithful(&mut self) -> Result<(), RenderError> {
        let fatal: Vec<String> = self.problems().into_iter().filter(|p| !p.starts_with("warning: ")).collect();
        if fatal.is_empty() { Ok(()) } else { Err(RenderError::Unfaithful(fatal.join("\n"))) }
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
        let seek = t.elapsed();
        let (list, tree) = self.list_now()?;
        self.shared.borrow_mut().timings.js += seek;
        if self.recent.len() == RECENT_LISTS {
            self.recent.remove(0);
        }
        self.recent.push((t_ms.to_bits(), list.clone(), tree.clone()));
        Ok((list, tree))
    }

    /// The display list of the page as it stands, with no seek.
    fn list_now(&mut self) -> Result<(Rc<DisplayList>, Rc<ve_layout::LayoutTree>), RenderError> {
        let t = Instant::now();
        let shared = self.shared.clone();
        let rasters = &mut self.rasters;
        let videos = &mut self.videos;
        let made = self.js.with_state(|s| {
            make_frame_documents(s);
            let mut images = canvas_images(s, rasters);
            videos.images(s, &mut images);
            s.sync_animations();
            shared.borrow_mut().list(&s.document, &images)
        });
        self.shared.borrow_mut().timings.js += t.elapsed();
        let (list, tree) = made.ok_or_else(|| match self.check_faithful() {
            Err(e) => e,
            Ok(()) => RenderError::Layout,
        })?;
        Ok((Rc::new(fit_list(list, &self.design, self.size, self.clear)), tree))
    }
}

impl PageRenderer {
    fn register_fonts(&mut self, tree: &ve_layout::LayoutTree) {
        for (id, bytes) in &tree.font_data {
            if self.registered.insert(*id) {
                self.backend.insert_font(*id, bytes.clone());
            }
        }
    }
}

impl PageRenderer {
    /// Starts the frame that is the mean of the frames at `times` (one time: a sharp frame) and returns before the GPU is
    /// done; `collect` returns frames in submit order. At most `MAX_IN_FLIGHT` frames wait at once.
    pub fn submit(&mut self, times: &[f64]) -> Result<(), RenderError> {
        if self.in_flight.len() >= MAX_IN_FLIGHT {
            return Err(RenderError::Comp(CompError::Render(format!("{MAX_IN_FLIGHT} frames are in flight: collect one first"))));
        }
        self.shared.borrow_mut().timings = Timings::default();
        let mut draw = std::time::Duration::ZERO;
        let drawn = if let [t] = times {
            let (list, tree) = self.list_at(*t)?;
            self.register_fonts(&tree);
            let start = Instant::now();
            let drawn = self.backend.submit_one(&list)?;
            draw = start.elapsed();
            drawn
        } else {
            let mut frames = Vec::new();
            self.backend.begin_blurred();
            for t in times {
                let (list, tree) = self.list_at(*t)?;
                self.register_fonts(&tree);
                let start = Instant::now();
                self.backend.add_subframe(&list, &mut frames)?;
                draw += start.elapsed();
            }
            let start = Instant::now();
            let drawn = self.backend.submit_blurred(&frames)?;
            draw += start.elapsed();
            drawn
        };
        let mut timings = self.shared.borrow().timings;
        timings.gpu = draw;
        timings.filter = self.backend.take_filter_time();
        timings.js = timings.js.saturating_sub(timings.style + timings.layout + timings.paint);
        if self.js.draws_webgl() {
            timings.webgl = timings.js;
        }
        self.in_flight.push_back(InFlight { timings, drawn });
        Ok(())
    }

    /// Moves the page to `t_ms` and draws nothing; `layout` tells the page that only its boxes and text are read.
    pub fn seek(&mut self, t_ms: f64, layout: bool) -> Result<(), RenderError> {
        self.recent.clear();
        Ok(self.js.seek_as(t_ms, layout)?)
    }

    /// The page as it stands, with no seek: what a script changed after the last one shows.
    pub fn frame_now(&mut self, clear: bool) -> Result<Frame, RenderError> {
        self.js.flush_canvases()?;
        let kept = std::mem::replace(&mut self.clear, clear);
        let made = self.list_now();
        self.clear = kept;
        let (list, tree) = made?;
        self.register_fonts(&tree);
        let drawn = self.backend.submit_one(&list)?;
        self.in_flight.push_back(InFlight { timings: Timings::default(), drawn });
        self.collect()
    }

    /// The oldest submitted frame; `timings` becomes its stage times, with the wait for the GPU as readback.
    pub fn collect(&mut self) -> Result<Frame, RenderError> {
        let f = self.in_flight.pop_front().ok_or_else(|| RenderError::Comp(CompError::Render("no frame was submitted".into())))?;
        let start = Instant::now();
        let frame = match f.drawn {
            Some(frame) => frame,
            None => {
                self.backend.collect(&mut self.out)?;
                self.out.clone()
            }
        };
        self.timings = Timings { readback: start.elapsed(), ..f.timings };
        Ok(frame)
    }

    pub fn on_gpu(&self) -> bool {
        self.backend.on_gpu()
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight.len()
    }
}

/// Frames a renderer may hold between `submit` and `collect`: one read back while the next is drawn.
pub const MAX_IN_FLIGHT: usize = 2;

impl FrameSource for PageRenderer {
    fn frame_blurred(&mut self, times: &[f64]) -> Result<Frame, RenderError> {
        if !self.in_flight.is_empty() {
            return Err(RenderError::Comp(CompError::Render("frames are in flight: collect them first".into())));
        }
        self.submit(times)?;
        self.collect()
    }

    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, RenderError> {
        self.frame_blurred(&[t_ms])
    }

    fn travel_px(&mut self, t_ms: f64, next_ms: f64) -> Result<f64, RenderError> {
        self.shared.borrow_mut().timings = Timings::default();
        let (a, _) = self.list_at(t_ms)?;
        let (b, _) = self.list_at(next_ms)?;
        let mut timings = self.shared.borrow().timings;
        timings.js = timings.js.saturating_sub(timings.style + timings.layout + timings.paint);
        self.timings = timings;
        Ok(travel(&a, &b))
    }
}

/// Gives each iframe of the page its document, so one the script never touched is drawn too.
fn make_frame_documents(s: &mut ve_js::PageState) {
    let iframes: Vec<_> = s.document.descendants(s.document.root()).into_iter().filter(|&n| s.document.tag(n) == Some("iframe")).collect();
    for iframe in iframes {
        if let Err(e) = s.frame_document(iframe) {
            ve_dom::diag::problem(e);
        }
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

/// Set in the serial of a WebGPU frame so it never equals the version of a 2d canvas.
const GPU_SERIAL: u64 = 1 << 39;

/// The pixels of every canvas in the page a script drew on, copied again only when the canvas changed since the last frame.
fn canvas_images(s: &mut ve_js::PageState, cache: &mut HashMap<u32, (u64, Arc<RasterImage>)>) -> HashMap<ve_dom::NodeId, Arc<RasterImage>> {
    let mut out = HashMap::new();
    let shown: Vec<(u32, u64)> = s.canvases.iter().filter(|(id, _)| connected(&s.document, ve_dom::NodeId(**id))).map(|(id, c)| (*id, c.version)).collect();
    for (id, version) in shown {
        if cache.get(&id).is_none_or(|(v, _)| *v != version) {
            let Some(pm) = s.canvas_pixels(id) else { continue };
            let image = RasterImage { width: pm.width(), height: pm.height(), serial: ((id as u64) << 40) | version, rgba: pm.data().to_vec() };
            cache.insert(id, (version, Arc::new(image)));
        }
        out.insert(ve_dom::NodeId(id), cache[&id].1.clone());
    }
    for (node, frame) in &s.canvas_frames {
        if !connected(&s.document, *node) {
            continue;
        }
        let fresh = cache.get(&node.0).is_some_and(|(v, _)| *v == frame.version | GPU_SERIAL);
        if !fresh {
            let image = RasterImage {
                width: frame.width,
                height: frame.height,
                serial: ((node.0 as u64) << 40) | frame.version | GPU_SERIAL,
                rgba: frame.rgba.to_vec(),
            };
            cache.insert(node.0, (frame.version | GPU_SERIAL, Arc::new(image)));
        }
        out.insert(*node, cache[&node.0].1.clone());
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
