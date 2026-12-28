//! `<video>` frames: ffmpeg decodes one file in order into raw rgba, and the frame shown at time `t` is the last one with a
//! presentation time at or before `t`, which is what a paused browser video shows after a seek.

use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Arc;

use ve_dom::{Document, NodeId};
use ve_js::PageState;
use ve_js::video::VideoInfo;
use ve_paint::RasterImage;

/// Frames kept per file: a frame is asked for again by the travel probe and by the subframes of a motion-blurred frame.
const WINDOW: usize = 4;
/// A seek further ahead than this restarts ffmpeg at the frame instead of decoding up to it.
const MAX_SKIP: usize = 120;
const EPS: f64 = 1e-6;

#[derive(Default)]
pub struct Videos {
    /// One decoder per element: two elements on one file ask for different times, so they cannot share a stream.
    sources: HashMap<NodeId, Source>,
    scanned: Option<u64>,
}

struct Source {
    path: PathBuf,
    info: Arc<VideoInfo>,
    stream: Option<Stream>,
    window: VecDeque<(usize, Arc<RasterImage>)>,
}

struct Stream {
    child: Child,
    out: ChildStdout,
    next: usize,
}

impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn video_src(doc: &Document, node: NodeId) -> Option<String> {
    let own = doc.get_attribute(node, "src").filter(|s| !s.is_empty());
    let src = own.or_else(|| doc.children(node).iter().find(|&&c| doc.tag(c) == Some("source")).and_then(|&c| doc.get_attribute(c, "src")));
    src.map(str::to_string)
}

fn connected(doc: &Document, mut node: NodeId) -> bool {
    while node != doc.root() {
        match doc.parent(node) {
            Some(p) => node = p,
            None => return false,
        }
    }
    true
}

impl Videos {
    /// The frame of every connected `<video>` at the time its script last seeked it. Also gives each video its stream size for layout.
    pub fn images(&mut self, s: &mut PageState, out: &mut HashMap<NodeId, Arc<RasterImage>>) {
        if self.scanned != Some(s.document.version()) {
            let nodes: Vec<NodeId> = s.document.descendants(s.document.root()).into_iter().filter(|&n| s.document.tag(n) == Some("video")).collect();
            for n in nodes {
                if s.document.intrinsic_size(n).is_some() || !connected(&s.document, n) {
                    continue;
                }
                check_attributes(&s.document, n);
                let Some(src) = video_src(&s.document, n) else { continue };
                match s.video_info(&src) {
                    Ok(info) => s.document.set_intrinsic_size(n, (info.width as f32, info.height as f32)),
                    Err(e) => ve_dom::diag::problem(format!("video not readable: {e}")),
                }
            }
            self.scanned = Some(s.document.version());
        }
        let nodes: Vec<NodeId> = s.document.descendants(s.document.root()).into_iter().filter(|&n| s.document.tag(n) == Some("video")).collect();
        for n in nodes {
            let Some(src) = video_src(&s.document, n) else { continue };
            let Ok(info) = s.video_info(&src) else { continue };
            let Ok(path) = s.video_path(&src) else { continue };
            let t = s.video_times.get(&n.0).copied().unwrap_or(0.0);
            match self.frame(n, &path, &info, t) {
                Ok(image) => {
                    out.insert(n, image);
                }
                Err(e) => ve_dom::diag::problem(format!("video {}: {e}", path.display())),
            }
        }
    }

    fn frame(&mut self, node: NodeId, path: &Path, info: &Arc<VideoInfo>, t: f64) -> Result<Arc<RasterImage>, String> {
        if info.has_alpha {
            return Err("a video with an alpha channel is not supported".into());
        }
        let source = self.sources.entry(node).or_insert_with(|| Source { path: path.to_path_buf(), info: info.clone(), stream: None, window: VecDeque::new() });
        if source.path != path {
            *source = Source { path: path.to_path_buf(), info: info.clone(), stream: None, window: VecDeque::new() };
        }
        let index = info.frame_times.partition_point(|&p| p <= t + EPS).saturating_sub(1);
        source.frame(path, index)
    }
}

fn check_attributes(doc: &Document, node: NodeId) {
    if doc.get_attribute(node, "controls").is_some() {
        ve_dom::diag::unsupported("controls", "", "the browser's video controls are not drawn");
    }
}

impl Source {
    fn frame(&mut self, path: &Path, index: usize) -> Result<Arc<RasterImage>, String> {
        if let Some((_, image)) = self.window.iter().find(|(i, _)| *i == index) {
            return Ok(image.clone());
        }
        let reusable = self.stream.as_ref().is_some_and(|s| index >= s.next && index - s.next <= MAX_SKIP);
        if !reusable {
            self.stream = Some(self.start(path, index)?);
        }
        let (w, h) = (self.info.width as usize, self.info.height as usize);
        let key = serial_key(path);
        let stream = self.stream.as_mut().expect("a stream is open after start");
        let mut scratch = vec![0u8; w * h * 4];
        while stream.next <= index {
            let at = stream.next;
            stream.out.read_exact(&mut scratch).map_err(|_| format!("the stream ended at frame {at} of {}", self.info.frame_times.len()))?;
            stream.next += 1;
            if at + WINDOW > index {
                let image = Arc::new(RasterImage { width: w as u32, height: h as u32, serial: key | at as u64, rgba: scratch.clone() });
                if self.window.len() == WINDOW {
                    self.window.pop_front();
                }
                self.window.push_back((at, image));
            }
        }
        self.window.iter().find(|(i, _)| *i == index).map(|(_, f)| f.clone()).ok_or_else(|| "frame missing after decode".into())
    }

    fn start(&self, path: &Path, index: usize) -> Result<Stream, String> {
        let info = &self.info;
        let times = &info.frame_times;
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-v", "error", "-nostdin", "-threads", "2"]);
        if index > 0 {
            let seek = times[index] - (times[index] - times[index - 1]) / 2.0;
            cmd.arg("-ss").arg(format!("{seek:.6}"));
        }
        let limited = info.jpeg_range_format.as_ref().map_or_else(String::new, |f| format!("format={f},"));
        let filter = format!(
            "{limited}scale={}:{}:in_color_matrix={}:in_range=limited:out_range=full:flags=bilinear,format=rgba",
            info.width,
            info.height,
            info.matrix.ffmpeg_name()
        );
        cmd.arg("-i").arg(path).args(["-map", "0:v:0", "-an", "-sn", "-dn", "-vf", &filter, "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1"]);
        let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| format!("ffmpeg did not start: {e}"))?;
        let out = child.stdout.take().ok_or("ffmpeg has no output pipe")?;
        Ok(Stream { child, out, next: index })
    }
}

/// Names the file in the high bits of a frame serial so two files never share one.
fn serial_key(path: &Path) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    (1 << 63) | ((h & 0x7fff_ffff) << 24)
}
