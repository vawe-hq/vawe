//! One V8 isolate (deno_core) per page, bound to one `Document` and one `AnimationTimeline`.
//! The isolate is not Send: the thread that creates a `JsPage` owns it for life.
//!
//! `JsPage::open` runs a vawe page the way render-page.mjs's `openPage` does: the page clock, frame facts and ready
//! tracker from `core/engine`, then the page's scripts and modules, then `DOMContentLoaded` and `load`.
//! `JsPage::seek` mirrors `seekAll`: the timeline moves to `t`, then the page's own `window.__pageSeek(t)` runs to the end.

#[cfg(feature = "webgpu")]
mod deno_sources;
mod host;
mod imagesize;
mod loader;
mod ops;
mod state;
pub mod video;
#[cfg(feature = "webgl")]
mod webgl;
#[cfg(feature = "webgpu")]
mod webgpu;

pub use host::{BasicHost, FontFaceDecl, PageHost, Rect, animated_by_node, animation_nodes, font_decls, keyframe_inputs, style_base, style_property};
pub use loader::module_path;
pub use ops::serialize as serialize_html;
pub use state::{CanvasFrame, PageEnv, PageState};

use deno_core::v8;
use deno_core::{JsRuntime, ModuleSpecifier, PollEventLoopOptions, RuntimeOptions};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use ve_anim::AnimatedValue;
use ve_dom::{Document, NodeId};

#[derive(Debug, thiserror::Error)]
pub enum JsError {
    #[error("script {name} failed: {message}")]
    Script { name: String, message: String },
    #[error("cannot read {path}: {message}")]
    Io { path: String, message: String },
}

/// Ceilings for one page isolate. A page past one gets a render error, never a hang or a crash.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub script_timeout: Duration,
    pub seek_timeout: Duration,
    pub heap_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { script_timeout: Duration::from_secs(10), seek_timeout: Duration::from_secs(10), heap_bytes: 1 << 30 }
    }
}

#[derive(Default)]
struct Tripped {
    timeout: AtomicBool,
    heap: AtomicBool,
}

/// Ends the watchdog thread when dropped.
struct Watchdog {
    _stop: mpsc::Sender<()>,
}

fn watchdog(handle: v8::IsolateHandle, limit: Duration, tripped: Arc<Tripped>) -> Watchdog {
    let (stop, wait) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        if wait.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
            tripped.timeout.store(true, Ordering::SeqCst);
            handle.terminate_execution();
        }
    });
    Watchdog { _stop: stop }
}

/// What a page is told about the frame it renders into.
pub struct PageOptions {
    pub width: u32,
    pub height: u32,
    /// Output pixels per CSS px, as Chrome's `deviceScaleFactor` (0.25 when a 1920x1080 page renders at 480x270).
    pub device_scale: f64,
    /// The fps of the render, as `vawe.renderFps`.
    pub render_fps: f64,
    /// Folder that `/core/...` style urls resolve against, and the only tree a page can read from.
    /// `None` takes `$VAWE_ROOT`, then the page folder.
    pub root_dir: Option<PathBuf>,
    pub aspect: String,
    /// The measured length of an `auto` page, in seconds.
    pub duration: Option<f64>,
    pub host: Option<Box<dyn PageHost>>,
    /// The query string `location.search` reports, with its `?`, or empty.
    pub search: String,
    /// A script run after the page contract and before every script of the page, or empty.
    pub init: String,
    pub limits: Limits,
}

impl Default for PageOptions {
    fn default() -> Self {
        PageOptions {
            width: 1920,
            height: 1080,
            device_scale: 1.0,
            render_fps: 60.0,
            root_dir: None,
            aspect: "16:9".into(),
            duration: None,
            host: None,
            search: String::new(),
            init: String::new(),
            limits: Limits::default(),
        }
    }
}

pub struct JsPage {
    runtime: JsRuntime,
    rt: tokio::runtime::Runtime,
    facts: PageFacts,
    limits: Limits,
    handle: v8::IsolateHandle,
    tripped: Arc<Tripped>,
}

struct PageFacts {
    aspect: String,
    width: u32,
    height: u32,
    duration: Option<f64>,
    render_fps: f64,
}

const BOOTSTRAP: [(&str, &str); 9] = [
    ("ve:web", include_str!("../js/web.js")),
    ("ve:dom", include_str!("../js/dom.js")),
    ("ve:traverse", include_str!("../js/traverse.js")),
    ("ve:range", include_str!("../js/range.js")),
    ("ve:geometry", include_str!("../js/geometry.js")),
    ("ve:anim", include_str!("../js/anim.js")),
    ("ve:canvas", include_str!("../js/canvas.js")),
    ("ve:webgpu", include_str!("../js/webgpu.js")),
    ("ve:webgl", include_str!("../js/webgl.js")),
];
/// The page contract: the copy under the page's root, else the copy built in.
const CONTRACT_SCRIPTS: [(&str, &str); 2] =
    [("page-clock.js", include_str!("../../../../core/engine/page-clock.js")), ("page-seek.js", include_str!("../../../../core/engine/page-seek.js"))];

/// Ends the thread's WebGL session when a JS turn ends, so another worker's page can draw.
struct GlTurn;

impl Drop for GlTurn {
    fn drop(&mut self) {
        #[cfg(feature = "webgl")]
        webgl::release();
    }
}

fn script_error(name: &str, e: impl std::fmt::Display) -> JsError {
    JsError::Script { name: name.to_string(), message: e.to_string() }
}

/// The folder `/core/...` urls resolve against: `given`, else `$VAWE_ROOT`, else the page folder. Absolute, since a file url needs it.
pub fn contract_root(page: &Path, given: Option<PathBuf>) -> PathBuf {
    let root = given
        .or_else(|| std::env::var_os("VAWE_ROOT").filter(|v| !v.is_empty()).map(PathBuf::from))
        .unwrap_or_else(|| page.parent().unwrap_or(Path::new("/")).to_path_buf());
    std::path::absolute(&root).unwrap_or(root)
}

/// The page-contract files are `export function` modules; as classic scripts the exports are dropped.
fn strip_exports(source: &str) -> String {
    source.replace("\nexport async function ", "\nasync function ").replace("\nexport function ", "\nfunction ")
}

impl JsPage {
    /// A page with an empty environment and no page scripts run: the shims only.
    pub fn new(document: Document) -> Result<JsPage, JsError> {
        let env = PageEnv {
            base_dir: PathBuf::from("/"),
            root_dir: PathBuf::from("/"),
            page_url: "file:///page.html".into(),
            search: String::new(),
            width: 1920,
            height: 1080,
            device_scale: 1.0,
        };
        let host = Box::new(BasicHost::new(&env.base_dir, (1920.0, 1080.0)));
        JsPage::with_document(
            document,
            host,
            env,
            PageFacts { aspect: "16:9".into(), width: 1920, height: 1080, duration: None, render_fps: 60.0 },
            Limits::default(),
        )
    }

    fn with_document(document: Document, host: Box<dyn PageHost>, env: PageEnv, facts: PageFacts, limits: Limits) -> Result<JsPage, JsError> {
        let maps: Vec<String> = document
            .descendants(document.root())
            .into_iter()
            .filter(|&n| document.tag(n) == Some("script") && document.get_attribute(n, "type").is_some_and(|t| t.trim().eq_ignore_ascii_case("importmap")))
            .map(|n| document.text_content(n))
            .collect();
        let loader =
            Rc::new(loader::FsLoader::new(env.root_dir.clone(), env.base_dir.clone(), ModuleSpecifier::parse(&env.page_url).ok(), loader::import_map(&maps)));
        let rt = tokio::runtime::Builder::new_current_thread().enable_time().build().map_err(|e| script_error("tokio", e))?;
        let runtime = {
            let _entered = rt.enter();
            let create_params = v8::CreateParams::default().heap_limits(0, limits.heap_bytes);
            let mut extensions = Vec::new();
            #[cfg(feature = "webgpu")]
            extensions.extend(webgpu::extensions());
            #[cfg(feature = "webgl")]
            extensions.push(webgl::ve_webgl::init());
            extensions.push(ops::ve_page::init());
            JsRuntime::new(RuntimeOptions { extensions, module_loader: Some(loader), create_params: Some(create_params), ..Default::default() })
        };
        let mut runtime = runtime;
        let handle = runtime.v8_isolate().thread_safe_handle();
        let tripped = Arc::new(Tripped::default());
        {
            let (handle, tripped) = (handle.clone(), tripped.clone());
            // V8 aborts the process when the callback cannot make room, so it gets headroom while the terminate lands.
            runtime.add_near_heap_limit_callback(move |current, _initial| {
                tripped.heap.store(true, Ordering::SeqCst);
                handle.terminate_execution();
                current + (64 << 20)
            });
        }
        runtime.op_state().borrow_mut().put(PageState::new(document, host, env));
        let mut page = JsPage { runtime, rt, facts, limits, handle, tripped };
        for (name, source) in BOOTSTRAP {
            page.run_script(name, source)?;
        }
        page.run_script("ve:seal", "delete globalThis.Deno;")?;
        Ok(page)
    }

    /// Reads `path`, parses it, runs the page contract and every script. Page errors are collected, see `errors`.
    pub fn open(path: &Path, options: PageOptions) -> Result<JsPage, JsError> {
        let html = std::fs::read_to_string(path).map_err(|e| JsError::Io { path: path.display().to_string(), message: e.to_string() })?;
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        JsPage::from_html(&html, &path, options)
    }

    pub fn from_html(html: &str, page_path: &Path, options: PageOptions) -> Result<JsPage, JsError> {
        let base_dir = page_path.parent().unwrap_or(Path::new("/")).to_path_buf();
        let root_dir = contract_root(page_path, options.root_dir.clone());
        let page_url = ModuleSpecifier::from_file_path(page_path).map(|u| u.to_string()).unwrap_or_else(|_| "file:///page.html".into());
        let env = PageEnv {
            base_dir: base_dir.clone(),
            root_dir,
            page_url,
            search: options.search.clone(),
            width: options.width,
            height: options.height,
            device_scale: options.device_scale,
        };
        let host = options.host.unwrap_or_else(|| Box::new(BasicHost::new(&base_dir, (options.width as f64, options.height as f64))));
        let facts =
            PageFacts { aspect: options.aspect, width: options.width, height: options.height, duration: options.duration, render_fps: options.render_fps };
        let mut host = host;
        let mut document = Document::parse(html);
        host.prepare(&mut document);
        let mut page = JsPage::with_document(document, host, env, facts, options.limits)?;
        page.run_page(&options.init)?;
        Ok(page)
    }

    fn env(&mut self) -> PageEnv {
        self.with_state(|s| s.env.clone())
    }

    fn record_error(&mut self, what: &str, e: impl std::fmt::Display) {
        let text = format!("{what}: {e}");
        self.with_state(|s| s.errors.push(text));
    }

    fn install_contract(&mut self) -> Result<(), JsError> {
        let env = self.env();
        for (file, built_in) in CONTRACT_SCRIPTS {
            let path = env.root_dir.join("core/engine").join(file);
            let source = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => built_in.to_string(),
                Err(e) => return Err(JsError::Io { path: path.display().to_string(), message: e.to_string() }),
            };
            self.run_script(file, &strip_exports(&source))?;
        }
        if env.root_dir.join("core/motion/presets.js").is_file() {
            let spec = ModuleSpecifier::parse("ve://internal/eases.js").expect("static url");
            let probe = "import * as presets from '/core/motion/presets.js'; globalThis.__EASE_VARS = presets.PAGE_EASE_VARS ?? presets.EASE_VARS;";
            self.run_module(&spec, Some(probe.to_string()));
        }
        let duration = self.facts.duration.map_or("null".to_string(), |d| d.to_string());
        let install = format!(
            "installPageClock(); installPageFrame({{ aspect: {:?}, width: {}, height: {}, eases: globalThis.__EASE_VARS || {{}}, duration: {}, renderFps: {} }}); installPageReady();\n\
             window.__pageFonts = awaitFonts; window.__pageReady = awaitReady; window.__pageSeek = seekTo;",
            self.facts.aspect, self.facts.width, self.facts.height, duration, self.facts.render_fps
        );
        self.run_script("ve:contract", &install)
    }

    fn run_page(&mut self, init: &str) -> Result<(), JsError> {
        self.install_contract()?;
        if !init.is_empty() {
            self.run_script("ve:init", init)?;
        }
        let env = self.env();
        let page_url = ModuleSpecifier::parse(&env.page_url).expect("page url");
        let scripts = self.page_scripts();
        for script in scripts.iter().filter(|s| s.is_classic()) {
            self.run_classic(script);
        }
        self.set_current_script(None);
        self.run_script("ve:ready", "__ve.readyState = 'interactive';")?;
        let mut inline = 0;
        for script in scripts.iter().filter(|s| s.kind == "module") {
            match &script.src {
                Some(src) => match self.module_url(&page_url, src) {
                    Ok(url) => self.run_module(&url, None),
                    Err(e) => self.record_error(src, e),
                },
                None => {
                    inline += 1;
                    let spec = ModuleSpecifier::parse(&format!("{page_url}#module-{inline}")).expect("module url");
                    self.run_module(&spec, Some(script.text.clone()));
                }
            }
        }
        self.run_script("ve:dcl", "document.dispatchEvent(new Event('DOMContentLoaded', { bubbles: true }));")?;
        self.pump("DOMContentLoaded");
        self.run_script("ve:load", "__ve.readyState = 'complete'; window.dispatchEvent(new Event('load'));")?;
        self.pump("load");
        Ok(())
    }

    fn page_scripts(&mut self) -> Vec<PageScript> {
        self.with_state(|s| {
            let d = &s.document;
            d.descendants(d.root())
                .into_iter()
                .filter(|&n| d.tag(n) == Some("script"))
                .map(|n| PageScript {
                    node: n,
                    src: d.get_attribute(n, "src").map(str::to_string),
                    kind: d.get_attribute(n, "type").unwrap_or("").trim().to_ascii_lowercase(),
                    text: d.text_content(n),
                })
                .collect()
        })
    }

    fn run_classic(&mut self, script: &PageScript) {
        let (name, code) = match &script.src {
            Some(src) => match self.read_text(src) {
                Ok(code) => (src.clone(), code),
                Err(e) => return self.record_error(src, e),
            },
            None => ("inline-script".to_string(), script.text.clone()),
        };
        self.set_current_script(Some(script.node));
        if let Err(e) = self.run_script(&name, &code) {
            self.record_error(&name, e);
        }
        self.pump(&name);
    }

    fn module_url(&mut self, page_url: &ModuleSpecifier, src: &str) -> Result<ModuleSpecifier, url_error::Error> {
        let env = self.env();
        if src.starts_with('/') && !src.starts_with("//") {
            return Ok(loader::root_url(&env.root_dir, src));
        }
        loader::relative_url(&env.root_dir, &env.base_dir, page_url, src).map_err(url_error::Error)
    }

    fn read_text(&mut self, src: &str) -> Result<String, String> {
        let env = self.env();
        let path = ops::resolve_path(&env.base_dir, &env.root_dir, src).map_err(|e| e.to_string())?;
        std::fs::read_to_string(&path).map_err(|_| "cannot read script".to_string())
    }

    fn set_current_script(&mut self, node: Option<NodeId>) {
        let id = node.map_or(-1, |n| n.0 as i64);
        if let Err(e) = self.run_script("ve:current", &format!("__ve.currentScript = {id};")) {
            self.record_error("ve:current", e);
        }
    }

    fn arm(&self, limit: Duration) -> Watchdog {
        self.tripped.timeout.store(false, Ordering::SeqCst);
        self.tripped.heap.store(false, Ordering::SeqCst);
        watchdog(self.handle.clone(), limit, self.tripped.clone())
    }

    /// The message for a limit that stopped the last guarded call, after the isolate is usable again.
    fn limit_hit(&mut self, limit: Duration) -> Option<String> {
        let message = if self.tripped.heap.load(Ordering::SeqCst) {
            format!("JS heap limit of {} MB exceeded", self.limits.heap_bytes >> 20)
        } else if self.tripped.timeout.load(Ordering::SeqCst) {
            format!("JS ran longer than {:.1} s and was stopped", limit.as_secs_f64())
        } else {
            return None;
        };
        self.runtime.v8_isolate().cancel_terminate_execution();
        Some(message)
    }

    fn run_module(&mut self, spec: &ModuleSpecifier, code: Option<String>) {
        let _gl = GlTurn;
        let limit = self.limits.script_timeout;
        let _dog = self.arm(limit);
        let name = spec.to_string();
        let loaded = self.rt.block_on(async {
            match code {
                Some(code) => self.runtime.load_side_es_module_from_code(spec, code).await,
                None => self.runtime.load_side_es_module(spec).await,
            }
        });
        let id = match loaded {
            Ok(id) => id,
            Err(e) => return self.record_module_error(&name, e, limit),
        };
        let _entered = self.rt.enter();
        let evaluation = self.runtime.mod_evaluate(id);
        let result = self.rt.block_on(self.runtime.with_event_loop_promise(Box::pin(evaluation), PollEventLoopOptions::default()));
        if let Err(e) = result {
            self.record_module_error(&name, e, limit);
        }
    }

    fn record_module_error(&mut self, name: &str, e: impl std::fmt::Display, limit: Duration) {
        match self.limit_hit(limit) {
            Some(message) => self.record_error(name, message),
            None => self.record_error(name, e),
        }
    }

    /// Whether the page draws with WebGL, which one worker does at a time.
    pub fn draws_webgl(&self) -> bool {
        #[cfg(feature = "webgl")]
        return webgl::used();
        #[cfg(not(feature = "webgl"))]
        false
    }

    /// Runs timers, promises and image loads to quiet.
    fn pump(&mut self, what: &str) {
        let _gl = GlTurn;
        let limit = self.limits.script_timeout;
        let _dog = self.arm(limit);
        if let Err(e) = self.rt.block_on(self.runtime.run_event_loop(PollEventLoopOptions::default())) {
            self.record_module_error(what, e, limit);
        }
    }

    pub fn run_script(&mut self, name: &str, source: &str) -> Result<(), JsError> {
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        let _gl = GlTurn;
        let _entered = self.rt.enter();
        let limit = self.limits.script_timeout;
        let _dog = self.arm(limit);
        let result = self.runtime.execute_script(name, source.to_string()).map(|_| ());
        result.map_err(|e| script_error(name, self.limit_hit(limit).unwrap_or_else(|| e.to_string())))
    }

    fn run_async(&mut self, name: &str, code: String, limit: Duration) -> Result<(), JsError> {
        let _gl = GlTurn;
        let _entered = self.rt.enter();
        let _dog = self.arm(limit);
        let result = self.run_async_inner(code);
        result.map_err(|e| script_error(name, self.limit_hit(limit).unwrap_or(e)))
    }

    fn run_async_inner(&mut self, code: String) -> Result<(), String> {
        let promise = self.runtime.execute_script("ve:async", code).map_err(|e| e.to_string())?;
        let resolved = self.runtime.resolve(promise);
        self.rt.block_on(self.runtime.with_event_loop_promise(Box::pin(resolved), PollEventLoopOptions::default())).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Evaluates an expression and returns it as JSON text. A promise is awaited.
    pub fn eval_json(&mut self, expression: &str) -> Result<String, JsError> {
        self.run_async("eval", format!("(async () => {{ __ve.ops.op_ve_eval_result(JSON.stringify(await ({expression}))); }})()"), self.limits.script_timeout)?;
        Ok(self.with_state(|s| s.eval_result.take().unwrap_or_else(|| "null".into())))
    }

    /// Moves the timeline to `t_ms`, then runs the page's `window.__pageSeek(t)` to the end, as `seekAll` does.
    pub fn seek(&mut self, t_ms: f64) -> Result<(), JsError> {
        self.seek_as(t_ms, false)
    }

    /// As `seek`; with `layout` the page is told that only its boxes and text are read (`vawe.layoutSeek`), so it may skip drawing pixels.
    pub fn seek_as(&mut self, t_ms: f64, layout: bool) -> Result<(), JsError> {
        self.with_state(|s| s.seek_timeline(t_ms));
        self.run_async("seek", format!("globalThis.__veSeek({}, {layout})", t_ms / 1000.0), self.limits.seek_timeout)?;
        self.run_queued_tasks();
        Ok(())
    }

    /// Hands the engine what the page drew on its canvases since the last seek.
    pub fn flush_canvases(&mut self) -> Result<(), JsError> {
        self.run_script("ve:flush", "__ve.flushCanvases(true)")
    }

    /// From here on a `window.__pageSeek(t)` that code in the page calls moves CSS animations as `seek` does.
    pub fn own_page_seeks(&mut self) -> Result<(), JsError> {
        self.run_script("ve:own-seeks", "__veOwnSeeks()")
    }

    /// One poll of the event loop, without waiting: WebGPU reports the errors of the seek's GPU calls from queued tasks.
    fn run_queued_tasks(&mut self) {
        let _entered = self.rt.enter();
        let runtime = &mut self.runtime;
        let polled = self.rt.block_on(std::future::poll_fn(|cx| std::task::Poll::Ready(runtime.poll_event_loop(cx, PollEventLoopOptions::default()))));
        if let std::task::Poll::Ready(Err(e)) = polled {
            self.record_error("seek", e);
        }
    }

    /// The animated value of every property of every animation at the current time.
    pub fn sample(&mut self) -> Vec<AnimatedValue> {
        self.with_state(|s| s.sample())
    }

    /// Uncaught page errors, in order.
    pub fn errors(&mut self) -> Vec<String> {
        self.with_state(|s| s.errors.clone())
    }

    /// `(level, text)` of every console call.
    pub fn console(&mut self) -> Vec<(String, String)> {
        self.with_state(|s| s.console.clone())
    }

    pub fn with_state<R>(&mut self, f: impl FnOnce(&mut PageState) -> R) -> R {
        let state = self.runtime.op_state();
        let mut state = state.borrow_mut();
        f(state.borrow_mut::<PageState>())
    }
}

struct PageScript {
    node: NodeId,
    src: Option<String>,
    kind: String,
    text: String,
}

impl PageScript {
    fn is_classic(&self) -> bool {
        matches!(self.kind.as_str(), "" | "text/javascript" | "application/javascript" | "text/ecmascript")
    }
}

mod url_error {
    #[derive(Debug)]
    pub struct Error(pub deno_core::url::ParseError);

    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.fmt(f)
        }
    }
}
