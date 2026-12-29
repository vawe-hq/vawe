//! The Rust side of one page: document, animation timeline, host, and the bookkeeping the ops share.

use crate::host::{FontFaceDecl, PageHost, animated_by_node};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use ve_anim::{AnimatedValue, AnimationId, AnimationSource, AnimationTimeline, Keyframe, SampleContext};
use ve_dom::{Document, NodeId};
use ve_style::registered::RegisteredProperty;
use ve_style::typed::{Animated, css::Property};

use crate::video::VideoInfo;

#[derive(Clone, Debug)]
pub struct PageEnv {
    /// Folder of the page file: relative urls resolve here.
    pub base_dir: PathBuf,
    /// Folder that `/absolute` urls resolve against (the repo root).
    pub root_dir: PathBuf,
    /// `file://` url of the page.
    pub page_url: String,
    /// The query string `location.search` reports, with its `?`, or empty.
    pub search: String,
    pub width: u32,
    pub height: u32,
    pub device_scale: f64,
}

/// What a page rendered into a WebGPU canvas: premultiplied RGBA8, and a number that changes with every frame.
#[derive(Clone, Debug)]
pub struct CanvasFrame {
    pub width: u32,
    pub height: u32,
    pub version: u64,
    pub rgba: std::sync::Arc<[u8]>,
}

pub struct PageState {
    pub document: Document,
    pub timeline: AnimationTimeline,
    pub host: Box<dyn PageHost>,
    pub env: PageEnv,
    pub console: Vec<(String, String)>,
    pub errors: Vec<String>,
    pub loaded_fonts: Vec<FontFaceDecl>,
    pub eval_result: Option<String>,
    /// The 2d canvases a script drew on, by the node id of their `<canvas>`.
    pub canvases: BTreeMap<u32, ve_canvas::DeferredCanvas>,
    /// The pixels a pattern or an `ImageBitmap` took from a canvas, by the key the script holds.
    pub kept_pictures: BTreeMap<u32, ve_canvas::Picture>,
    pub canvas_frames: BTreeMap<NodeId, CanvasFrame>,
    pub images: HashMap<String, Option<Arc<ve_canvas::Bitmap>>>,
    /// The urls of the SVG images with HTML in `images`, oldest first: a page that redraws its HTML each frame makes a new one each time.
    pub html_images: std::collections::VecDeque<String>,
    /// The `currentTime` a script last set on each `<video>`, by node id, in seconds.
    pub video_times: BTreeMap<u32, f64>,
    video_probes: HashMap<PathBuf, Result<Arc<VideoInfo>, String>>,
    css_synced: Option<u64>,
    styles_prepared: Option<u64>,
    css_nodes: BTreeSet<NodeId>,
    /// The timeline and document versions the host's animated values were sampled at.
    animated_at: Option<(u64, u64)>,
}

struct Ctx<'a> {
    doc: &'a Document,
    host: RefCell<&'a mut dyn PageHost>,
}

impl SampleContext for Ctx<'_> {
    fn custom_property(&self, node: NodeId, name: &str) -> Option<String> {
        self.host.borrow_mut().animation_base(self.doc, node, name)
    }

    fn underlying(&self, node: NodeId, prop: &str) -> Option<String> {
        self.host.borrow_mut().animation_base(self.doc, node, prop)
    }

    fn computed(&self, node: NodeId, value: &Property<'static>) -> Option<String> {
        self.host.borrow_mut().computed_value(self.doc, node, value)
    }

    fn registered(&self, name: &str) -> Option<Arc<RegisteredProperty>> {
        self.host.borrow_mut().registered(self.doc, name)
    }

    fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.doc.parent(node).filter(|&p| self.doc.element(p).is_some())
    }
}

impl PageState {
    pub fn new(document: Document, host: Box<dyn PageHost>, env: PageEnv) -> PageState {
        PageState {
            document,
            timeline: AnimationTimeline::new(),
            host,
            env,
            console: Vec::new(),
            errors: Vec::new(),
            loaded_fonts: Vec::new(),
            eval_result: None,
            canvases: BTreeMap::new(),
            kept_pictures: BTreeMap::new(),
            canvas_frames: BTreeMap::new(),
            images: HashMap::new(),
            html_images: Default::default(),
            video_times: BTreeMap::new(),
            video_probes: HashMap::new(),
            css_synced: None,
            styles_prepared: None,
            css_nodes: BTreeSet::new(),
            animated_at: None,
        }
    }

    /// The document of `iframe`, made from its `srcdoc`, else the page file its `src` names (under the root), else
    /// `about:blank` the first time it is asked for. `None` while the iframe is not in the page.
    pub fn frame_document(&mut self, iframe: ve_dom::NodeId) -> Result<Option<ve_dom::NodeId>, String> {
        let d = &self.document;
        if let Some(f) = d.frame_document(iframe) {
            return Ok(Some(f));
        }
        if d.tag(iframe) != Some("iframe") || std::iter::successors(Some(iframe), |&n| d.parent(n)).last() != Some(d.root()) {
            return Ok(None);
        }
        let html = match (d.get_attribute(iframe, "srcdoc"), d.get_attribute(iframe, "src").map(str::trim).filter(|s| !s.is_empty() && *s != "about:blank")) {
            (Some(doc), _) => doc.to_string(),
            (None, Some(src)) if ve_dom::contain::is_remote(src) || src.starts_with("data:") => {
                return Err(format!("an <iframe> src of {src} is not supported by vawe-engine yet: use a page file or srcdoc"));
            }
            (None, Some(src)) => {
                let path = crate::ops::resolve_path(&self.env.base_dir, &self.env.root_dir, src).map_err(|e| format!("{src}: {e}"))?;
                std::fs::read_to_string(&path).map_err(|e| format!("{src}: {e}"))?
            }
            (None, None) => String::new(),
        };
        let parsed = ve_dom::Document::parse(&html);
        if parsed.descendants(parsed.root()).into_iter().any(|n| parsed.tag(n) == Some("script")) {
            return Err("scripts in an <iframe> document are not run by vawe-engine yet".into());
        }
        Ok(Some(self.document.create_frame_document(iframe, &html)))
    }

    /// The file a `<video src>` names.
    pub fn video_path(&self, url: &str) -> Result<PathBuf, String> {
        crate::ops::resolve_path(&self.env.base_dir, &self.env.root_dir, url).map_err(|e| format!("{url}: {e}"))
    }

    /// The probe of a video file, run once per file.
    pub fn video_info(&mut self, url: &str) -> Result<Arc<VideoInfo>, String> {
        let path = self.video_path(url)?;
        self.video_probes
            .entry(path.clone())
            .or_insert_with(|| crate::video::probe(&path).map(Arc::new).map_err(|e| format!("{}: {e}", path.display())))
            .clone()
    }

    /// Lets the host take in style sheets a script wrote, which can call for new pseudo-element nodes.
    pub fn prepare_styles(&mut self) {
        if self.styles_prepared != Some(self.document.version()) {
            self.host.prepare(&mut self.document);
            self.styles_prepared = Some(self.document.version());
        }
    }

    /// CSS animations start when their style is first resolved: on load, at time 0, not at the first frame a worker seeks.
    pub fn seek_timeline(&mut self, t_ms: f64) {
        self.sync_css_animations();
        self.timeline.seek(t_ms);
    }

    /// Starts, retimes and cancels the CSS animations the style sheets and inline styles ask for.
    pub fn sync_css_animations(&mut self) {
        self.prepare_styles();
        if self.css_synced == Some(self.document.version()) {
            return;
        }
        let PageState { document, timeline, host, css_nodes, .. } = self;
        let rules = host.keyframes(document);
        timeline.set_css_keyframes(rules, &Ctx { doc: document, host: RefCell::new(&mut **host) });
        let mut nodes: BTreeSet<NodeId> = host.css_animation_nodes(document).into_iter().collect();
        nodes.extend(css_nodes.iter().copied());
        css_nodes.clear();
        for node in nodes {
            let specs = host.css_animations(document, node);
            if !specs.is_empty() {
                css_nodes.insert(node);
            }
            timeline.sync_css_animations(node, &specs, &Ctx { doc: document, host: RefCell::new(&mut **host) });
        }
        self.css_synced = Some(self.document.version());
    }

    /// The keyframes `getKeyframes()` gives: as written for a script's animation, computed for a CSS one.
    pub fn keyframes_of(&mut self, id: AnimationId) -> Vec<Keyframe> {
        let PageState { document, timeline, host, .. } = self;
        let Some(a) = timeline.get(id) else { return Vec::new() };
        match a.source {
            AnimationSource::Waapi => a.effect.keyframes().to_vec(),
            AnimationSource::Css { .. } => a.effect.computed_keyframes(&Ctx { doc: document, host: RefCell::new(&mut **host) }),
        }
    }

    /// Hands the host the animated values of the current time, which its styles and boxes then answer with.
    pub fn sync_animations(&mut self) {
        self.sync_css_animations();
        if self.animated_at != Some((self.timeline.version(), self.document.version())) {
            self.sample();
        }
    }

    /// The pixels of 2d canvas `id`, drawn now if its calls still wait; `None` when no script drew on it.
    pub fn canvas_pixels(&mut self, id: u32) -> Option<Arc<ve_canvas::Bitmap>> {
        let PageState { host, canvases, .. } = self;
        canvases.get_mut(&id).map(|c| c.pixels(&mut crate::ops::HostText(&mut **host)))
    }

    /// Every animated value at the current time, handed to the host.
    pub fn sample(&mut self) -> Vec<AnimatedValue> {
        self.sync_css_animations();
        let PageState { document, timeline, host, .. } = self;
        host.animate(Animated::default());
        let custom = timeline.sample_custom(&Ctx { doc: document, host: RefCell::new(&mut **host) });
        for v in custom.iter().filter(|v| v.reads_page && custom.len() > 1) {
            let others = custom.iter().filter(|o| *o != v).cloned().collect();
            host.animate(animated_by_node(others, &[]));
            let again = timeline.sample_custom(&Ctx { doc: document, host: RefCell::new(&mut **host) });
            if !again.contains(v) {
                ve_dom::diag::unsupported(&v.name, &v.value, "a custom property keyframe that reads another animated custom property");
            }
        }
        host.animate(animated_by_node(custom.clone(), &[]));
        let samples = timeline.sample(&Ctx { doc: document, host: RefCell::new(&mut **host) });
        host.animate(Animated { targets: timeline.targets(), ..animated_by_node(custom, &samples) });
        self.animated_at = Some((self.timeline.version(), self.document.version()));
        samples
    }
}
