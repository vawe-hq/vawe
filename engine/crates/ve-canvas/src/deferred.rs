//! A canvas that keeps its calls and draws them when somebody reads the pixels. What a full wipe covers is never drawn.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value;
use tiny_skia::Pixmap;

use crate::exec::image_ref;
use crate::{Canvas, Env, FontSpec, ImageRef, Saved, ShapedText, TextShaper, read_pixels, write_pixels};

/// Calls that may wait, the ones of the pictures they draw included; past this the canvas draws.
const CALLS_KEPT: usize = 50_000;
/// What one waiting picture adds to that count, so a long chain of canvases that draw each other stays short.
const PICTURE_COST: usize = 1_000;

/// The pixels a canvas had at one moment, drawn at the first read.
#[derive(Clone)]
pub struct Picture(Rc<RefCell<Content>>);

enum Content {
    Blank { size: (u32, u32), end: Saved },
    Drawn { pixels: Arc<Pixmap>, end: Saved },
    Waiting(Recipe),
}

struct Recipe {
    canvas: u32,
    below: Picture,
    calls: Vec<Call>,
    cost: usize,
}

struct Call {
    cmd: Value,
    image: Option<Picture>,
}

/// What a canvas asks of the page while a script draws on it.
pub trait Page: TextShaper {
    fn picture(&mut self, src: &ImageRef) -> Option<Picture>;
}

struct CallEnv<'a, S: ?Sized> {
    text: &'a mut S,
    image: Option<Arc<Pixmap>>,
}

impl<S: TextShaper + ?Sized> TextShaper for CallEnv<'_, S> {
    fn shape(&mut self, text: &str, font: &FontSpec) -> Option<ShapedText> {
        self.text.shape(text, font)
    }
}

impl<S: TextShaper + ?Sized> Env for CallEnv<'_, S> {
    fn image(&mut self, _: &ImageRef) -> Option<Arc<Pixmap>> {
        self.image.clone()
    }
}

impl Picture {
    fn new(content: Content) -> Picture {
        Picture(Rc::new(RefCell::new(content)))
    }

    pub fn from_pixels(pixels: Arc<Pixmap>) -> Picture {
        Picture::new(Content::Drawn { pixels, end: Saved::default() })
    }

    fn blank(size: (u32, u32), end: Saved) -> Picture {
        Picture::new(Content::Blank { size, end })
    }

    fn cost(&self) -> usize {
        match &*self.0.borrow() {
            Content::Waiting(r) => r.cost,
            _ => 0,
        }
    }

    pub fn pixels<S: TextShaper + ?Sized>(&self, text: &mut S) -> Arc<Pixmap> {
        self.clone().into_drawn(text).0
    }

    /// The pixels and the drawing state after the last call; the pixels are not copied when nobody else holds the picture.
    fn into_drawn<S: TextShaper + ?Sized>(self, text: &mut S) -> (Arc<Pixmap>, Saved) {
        let content = match Rc::try_unwrap(self.0) {
            Ok(own) => return own.into_inner().draw(text),
            Err(shared) => shared,
        };
        let waiting = std::mem::replace(&mut *content.borrow_mut(), Content::Blank { size: (1, 1), end: Saved::default() });
        let (pixels, end) = waiting.draw(text);
        *content.borrow_mut() = Content::Drawn { pixels: pixels.clone(), end: end.clone() };
        (pixels, end)
    }
}

impl Content {
    fn draw<S: TextShaper + ?Sized>(self, text: &mut S) -> (Arc<Pixmap>, Saved) {
        match self {
            Content::Blank { size: (w, h), end } => (Arc::new(Pixmap::new(w, h).expect("canvas size")), end),
            Content::Drawn { pixels, end } => (pixels, end),
            Content::Waiting(Recipe { canvas, below, calls, .. }) => {
                let (pixels, start) = below.into_drawn(text);
                let mut painter = Canvas::resume(canvas, Arc::unwrap_or_clone(pixels), start);
                for Call { cmd, image } in calls {
                    let image = image.map(|p| p.into_drawn(text).0);
                    painter.exec(&cmd, &mut CallEnv { text: &mut *text, image });
                }
                painter.finish()
            }
        }
    }
}

pub struct DeferredCanvas {
    id: u32,
    size: (u32, u32),
    below: Picture,
    calls: Vec<Call>,
    /// The waiting pictures the calls draw, by address, each counted once in `drawn_cost`.
    drawn: HashSet<usize>,
    drawn_cost: usize,
    /// Follows the state (transform, font, path, clip or none) through every call and draws nothing.
    now: Canvas,
    /// Counts changes of the pixels, so a reader can tell a redraw from a repeat.
    pub version: u64,
}

impl DeferredCanvas {
    pub fn new(id: u32, width: u32, height: u32) -> DeferredCanvas {
        let size = (width.max(1), height.max(1));
        DeferredCanvas {
            id,
            size,
            below: Picture::blank(size, Saved::default()),
            calls: Vec::new(),
            drawn: HashSet::new(),
            drawn_cost: 0,
            now: Canvas::state_only(id),
            version: 0,
        }
    }

    /// Setting `width` or `height` clears the bitmap and resets the state.
    pub fn reset(&mut self, width: u32, height: u32) {
        *self = DeferredCanvas { version: self.version + 1, ..DeferredCanvas::new(self.id, width, height) };
    }

    /// Takes a batch of calls and returns the answer of the last one, `null` when it asks nothing.
    pub fn queue(&mut self, cmds: Vec<Value>, page: &mut dyn Page) -> Value {
        let mut last = Value::Null;
        for cmd in cmds {
            last = self.queue_one(cmd, page);
        }
        if self.cost() > CALLS_KEPT {
            self.pixels(page);
        }
        last
    }

    fn queue_one(&mut self, cmd: Value, page: &mut dyn Page) -> Value {
        let name = cmd.get(0).and_then(Value::as_str).unwrap_or("");
        if matches!(name, "measureText" | "getTransform" | "isPointInPath") {
            return self.now.exec(&cmd, &mut CallEnv { text: page, image: None });
        }
        let mut image = None;
        match name {
            "drawImage" => {
                let Some(src) = cmd.get(1).and_then(image_ref) else { return Value::Null };
                if src != ImageRef::Canvas(self.id) {
                    image = page.picture(&src);
                    if image.is_none() {
                        return Value::Null;
                    }
                }
            }
            "fillStyle" | "strokeStyle" => {
                if let Some(src) = cmd.get(1).and_then(|v| v.get("i")).and_then(image_ref) {
                    image = page.picture(&src);
                }
            }
            _ => {}
        }
        // A pattern joins the state, which outlives the calls that made it: it needs its pixels now.
        let pattern = if name == "drawImage" { None } else { image.as_ref().map(|p| p.pixels(page)) };
        if self.now.wiped_by(&cmd, self.size) {
            self.drop_calls();
            if name == "clearRect" {
                self.version += 1;
                return Value::Null;
            }
        }
        self.now.exec(&cmd, &mut CallEnv { text: page, image: pattern });
        if self.now.version != 0 {
            self.now.version = 0;
            self.version += 1;
        }
        if let Some(picture) = &image {
            let cost = picture.cost();
            if cost > 0 && self.drawn.insert(Rc::as_ptr(&picture.0) as usize) {
                self.drawn_cost += cost;
            }
        }
        self.calls.push(Call { cmd, image });
        Value::Null
    }

    fn drop_calls(&mut self) {
        self.below = Picture::blank(self.size, self.now.saved());
        self.calls.clear();
        self.drawn.clear();
        self.drawn_cost = 0;
    }

    fn cost(&self) -> usize {
        self.below.cost() + self.calls.len() + self.drawn_cost
    }

    /// The canvas as it is now; later calls do not change it.
    pub fn picture(&mut self) -> Picture {
        if !self.calls.is_empty() {
            let cost = self.cost() + PICTURE_COST;
            let calls = std::mem::take(&mut self.calls);
            self.drawn.clear();
            self.drawn_cost = 0;
            let below = self.below.clone();
            self.below = Picture::blank(self.size, Saved::default());
            self.below = Picture::new(Content::Waiting(Recipe { canvas: self.id, below, calls, cost }));
        }
        self.below.clone()
    }

    pub fn pixels<S: TextShaper + ?Sized>(&mut self, text: &mut S) -> Arc<Pixmap> {
        self.picture().pixels(text)
    }

    pub fn put_image_data(&mut self, text: &mut dyn TextShaper, data: &[u8], (w, h): (u32, u32), (dx, dy): (i32, i32)) {
        self.picture();
        let below = std::mem::replace(&mut self.below, Picture::blank(self.size, Saved::default()));
        let (pixels, end) = below.into_drawn(text);
        let mut pixels = Arc::unwrap_or_clone(pixels);
        write_pixels(&mut pixels, data, (w, h), (dx, dy));
        self.below = Picture::new(Content::Drawn { pixels: Arc::new(pixels), end });
        self.version += 1;
    }

    /// Straight (not premultiplied) RGBA of a rectangle; pixels outside the canvas are transparent black.
    pub fn get_image_data(&mut self, text: &mut dyn TextShaper, (x, y): (i32, i32), (w, h): (u32, u32)) -> Vec<u8> {
        read_pixels(&self.pixels(text), (x, y), (w, h))
    }
}
