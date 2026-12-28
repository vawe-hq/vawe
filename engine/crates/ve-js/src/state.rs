//! The Rust side of one page: document, animation timeline, host, and the bookkeeping the ops share.

use crate::host::{FontFaceDecl, PageHost};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::path::PathBuf;
use ve_anim::{AnimatedValue, AnimationTimeline, SampleContext};
use ve_dom::{Document, NodeId};
use ve_style::registered::RegisteredProperty;

use crate::video::VideoInfo;

#[derive(Clone, Debug)]
pub struct PageEnv {
    /// Folder of the page file: relative urls resolve here.
    pub base_dir: PathBuf,
    /// Folder that `/absolute` urls resolve against (the repo root the Chrome pipeline serves).
    pub root_dir: PathBuf,
    /// `file://` url of the page.
    pub page_url: String,
    /// The query string `location.search` reports, with its `?`, or empty.
    pub search: String,
    pub width: u32,
    pub height: u32,
    pub device_scale: f64,
}

struct SampleCache {
    timeline_version: u64,
    document_version: u64,
    by_node: HashMap<NodeId, BTreeMap<String, String>>,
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
    pub canvases: BTreeMap<u32, ve_canvas::Canvas>,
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
    sample_cache: Option<SampleCache>,
    /// The timeline and document versions the host's animated custom properties were sampled at.
    custom_synced: Option<(u64, u64)>,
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
            canvas_frames: BTreeMap::new(),
            images: HashMap::new(),
            html_images: Default::default(),
            video_times: BTreeMap::new(),
            video_probes: HashMap::new(),
            css_synced: None,
            styles_prepared: None,
            css_nodes: BTreeSet::new(),
            sample_cache: None,
            custom_synced: None,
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
            (None, Some(src)) if src.contains("://") || src.starts_with("data:") => return Err(format!("an <iframe> src of {src} is not supported by vawe-engine yet: use a page file or srcdoc")),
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
        self.video_probes.entry(path.clone()).or_insert_with(|| crate::video::probe(&path).map(Arc::new).map_err(|e| format!("{}: {e}", path.display()))).clone()
    }

    /// Lets the host take in style sheets a script wrote, which can call for new pseudo-element nodes.
    pub fn prepare_styles(&mut self) {
        if self.styles_prepared != Some(self.document.version()) {
            self.host.prepare(&mut self.document);
            self.styles_prepared = Some(self.document.version());
        }
    }

    /// Starts, retimes and cancels the CSS animations the style sheets and inline styles ask for.
    pub fn sync_css_animations(&mut self) {
        self.prepare_styles();
        if self.css_synced == Some(self.document.version()) {
            return;
        }
        let PageState { document, timeline, host, css_nodes, .. } = self;
        timeline.set_css_keyframes(host.keyframes(document));
        let mut nodes: BTreeSet<NodeId> = host.css_animation_nodes(document).into_iter().collect();
        nodes.extend(css_nodes.iter().copied());
        css_nodes.clear();
        for node in nodes {
            let specs = host.css_animations(document, node);
            if !specs.is_empty() {
                css_nodes.insert(node);
            }
            timeline.sync_css_animations(node, &specs);
        }
        self.css_synced = Some(self.document.version());
    }

    /// Hands the host the animated custom properties of the current time, which its computed styles then read through `var()`.
    pub fn sync_custom(&mut self) {
        let now = (self.timeline.version(), self.document.version());
        if self.custom_synced == Some(now) {
            return;
        }
        let PageState { document, timeline, host, .. } = self;
        host.animate_custom(Vec::new());
        let values = timeline.sample_custom(&Ctx { doc: document, host: RefCell::new(&mut **host) });
        for v in values.iter().filter(|v| v.reads_page && values.len() > 1) {
            host.animate_custom(values.iter().filter(|o| *o != v).cloned().collect());
            let again = timeline.sample_custom(&Ctx { doc: document, host: RefCell::new(&mut **host) });
            if !again.contains(v) {
                ve_dom::diag::unsupported(&v.name, &v.value, "a custom property keyframe that reads another animated custom property");
            }
        }
        host.animate_custom(values);
        self.custom_synced = Some(now);
    }

    /// Animated values of one node (property name to css text) at the current timeline time.
    pub fn animated_values(&mut self, node: NodeId) -> BTreeMap<String, String> {
        self.sync_css_animations();
        self.sync_custom();
        let stale = self.sample_cache.as_ref().is_none_or(|c| c.timeline_version != self.timeline.version() || c.document_version != self.document.version());
        if stale {
            let PageState { document, timeline, host, .. } = self;
            let ctx = Ctx { doc: document, host: RefCell::new(&mut **host) };
            let samples: Vec<AnimatedValue> = timeline.sample(&ctx);
            let mut by_node: HashMap<NodeId, BTreeMap<String, String>> = HashMap::new();
            for s in samples {
                by_node.entry(s.node).or_default().insert(s.property, s.value.css());
            }
            self.sample_cache = Some(SampleCache { timeline_version: self.timeline.version(), document_version: self.document.version(), by_node });
        }
        self.sample_cache.as_ref().and_then(|c| c.by_node.get(&node)).map_or_else(BTreeMap::new, Clone::clone)
    }

    /// Every animated value at the current time, for the style stage to lay over the computed styles.
    pub fn sample(&mut self) -> Vec<AnimatedValue> {
        self.sync_css_animations();
        self.sync_custom();
        let PageState { document, timeline, host, .. } = self;
        let ctx = Ctx { doc: document, host: RefCell::new(&mut **host) };
        timeline.sample(&ctx)
    }
}
