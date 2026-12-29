use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};
use ve_canvas::{Bitmap, Canvas, DeferredCanvas, Env, FontSpec, ImageRef, Page, Picture, ShapedText, TextShaper};

/// Counts the texts it shapes: a call that was dropped shapes nothing.
#[derive(Default)]
struct TestPage {
    canvases: BTreeMap<u32, Picture>,
    shaped: Cell<usize>,
}

impl TextShaper for TestPage {
    fn shape(&mut self, _: &str, _: &FontSpec) -> Option<ShapedText> {
        self.shaped.set(self.shaped.get() + 1);
        Some(ShapedText { runs: Vec::new(), width: 7.0, ascent: 8.0, descent: 2.0 })
    }
}

impl Page for TestPage {
    fn picture(&mut self, src: &ImageRef) -> Option<Picture> {
        match src {
            ImageRef::Canvas(id) | ImageRef::Kept(id) => self.canvases.get(id).cloned(),
            ImageRef::Url(_) => None,
        }
    }
}

struct Direct(Option<Arc<Bitmap>>);

impl TextShaper for Direct {
    fn shape(&mut self, _: &str, _: &FontSpec) -> Option<ShapedText> {
        None
    }
}

impl Env for Direct {
    fn image(&mut self, _: &ImageRef) -> Option<Arc<Bitmap>> {
        self.0.clone()
    }
}

fn queue(c: &mut DeferredCanvas, page: &mut TestPage, cmds: Value) -> Value {
    let Value::Array(cmds) = cmds else { panic!("a batch is a list") };
    c.queue(cmds, page)
}

fn px(c: &mut DeferredCanvas, page: &mut TestPage, x: i32, y: i32) -> [u8; 4] {
    let d = c.get_image_data(page, (x, y), (1, 1));
    [d[0], d[1], d[2], d[3]]
}

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % sides
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.roll(from.len() as u32) as usize]
    }
}

fn random_call(d: &mut Dice) -> Value {
    let colours = ["#ff0000", "#00ff0080", "rgba(0, 0, 255, 0.3)", "#ffffff"];
    let (x, y, w, h) = (d.roll(24) as i32 - 4, d.roll(24) as i32 - 4, d.roll(24), d.roll(24));
    match d.roll(17) {
        0 => json!(["save"]),
        1 | 2 => json!(["restore"]),
        3 => json!(["translate", x, y]),
        4 => json!(["rotate", d.roll(6) as f64 * 0.3]),
        5 => json!(["setTransform", 1, 0, 0, 1, 0, 0]),
        6 => json!(["fillStyle", d.pick(&colours)]),
        7 => json!(["globalAlpha", d.pick(&[1.0, 0.5])]),
        8 => json!(["globalCompositeOperation", d.pick(&["source-over", "destination-out", "copy", "multiply"])]),
        9 => json!(["shadowBlur", d.roll(3)]),
        10 => json!(["shadowColor", d.pick(&["#00000000", "#000000"])]),
        11 => json!(["beginPath"]),
        12 => json!(["rect", x, y, w, h]),
        13 => json!([d.pick(&["fill", "stroke", "clip"]), "nonzero"]),
        14 => json!(["fillRect", x, y, w, h]),
        15 => json!(["clearRect", 0, 0, 16, 16]),
        _ => json!(["fillRect", 0, 0, 16, 16]),
    }
}

#[test]
fn waiting_and_drawing_at_once_give_the_same_pixels() {
    for seed in 0..300 {
        let mut dice = Dice(seed);
        let mut page = TestPage::default();
        let (mut now, mut later) = (Canvas::new(1, 16, 16), DeferredCanvas::new(1, 16, 16));
        for step in 0..60 {
            let call = random_call(&mut dice);
            now.exec(&call, &mut Direct(None));
            queue(&mut later, &mut page, json!([call]));
            if dice.roll(12) == 0 || step == 59 {
                assert_eq!(later.pixels(&mut page).data(), now.pixmap().data(), "seed {seed}, step {step}");
            }
        }
    }
}

#[test]
fn a_full_wipe_drops_what_it_covers_and_keeps_the_state() {
    let mut page = TestPage::default();
    let mut c = DeferredCanvas::new(1, 10, 10);
    for wipe in [json!(["clearRect", 0, 0, 10, 10]), json!(["fillRect", -1, -1, 12, 12])] {
        queue(&mut c, &mut page, json!([["fillStyle", "blue"], ["fillText", "dropped", 0, 0], wipe, ["fillRect", 2, 2, 2, 2]]));
        assert_eq!(px(&mut c, &mut page, 3, 3), BLUE);
        assert_eq!(page.shaped.get(), 0, "the text under the wipe was drawn");
    }
}

#[test]
fn a_wipe_that_leaves_something_drops_nothing() {
    for (setup, wipe) in [
        (json!(["globalAlpha", 0.5]), json!(["fillRect", 0, 0, 10, 10])),
        (json!(["fillStyle", "#00ff0080"]), json!(["fillRect", 0, 0, 10, 10])),
        (json!(["globalCompositeOperation", "destination-over"]), json!(["fillRect", 0, 0, 10, 10])),
        (json!(["rotate", 0.1]), json!(["clearRect", 0, 0, 10, 10])),
        (json!(["fillStyle", "red"]), json!(["clearRect", 0, 0, 10, 9])),
    ] {
        let mut page = TestPage::default();
        let mut c = DeferredCanvas::new(1, 10, 10);
        queue(&mut c, &mut page, json!([["fillText", "kept", 0, 0], setup, wipe]));
        c.pixels(&mut page);
        assert_eq!(page.shaped.get(), 1, "{setup} {wipe} does not cover the text");
    }
}

#[test]
fn a_clip_that_restore_brings_back_survives_a_wipe() {
    let mut page = TestPage::default();
    let mut c = DeferredCanvas::new(1, 10, 10);
    queue(&mut c, &mut page, json!([["beginPath"], ["rect", 0, 0, 5, 10], ["clip", "nonzero"], ["save"], ["clearRect", 0, 0, 10, 10], ["restore"]]));
    queue(&mut c, &mut page, json!([["fillStyle", "red"], ["fillRect", 0, 0, 10, 10]]));
    assert_eq!(px(&mut c, &mut page, 2, 2), RED);
    assert_eq!(px(&mut c, &mut page, 7, 2), [0; 4]);
}

#[test]
fn questions_are_answered_without_drawing() {
    let mut page = TestPage::default();
    let mut c = DeferredCanvas::new(1, 10, 10);
    let moved = queue(&mut c, &mut page, json!([["fillText", "waits", 0, 0], ["translate", 3, 4], ["getTransform"]]));
    assert_eq!(moved, json!([1.0, 0.0, 0.0, 1.0, 3.0, 4.0]));
    assert_eq!(queue(&mut c, &mut page, json!([["beginPath"], ["rect", 0, 0, 2, 2], ["isPointInPath", 4, 5, "nonzero"]])), json!(true));
    assert_eq!(page.shaped.get(), 0);
    assert_eq!(queue(&mut c, &mut page, json!([["measureText", "x"]]))[0], json!(7.0));
}

#[test]
fn a_stamp_keeps_the_pixels_of_its_moment() {
    let mut page = TestPage::default();
    let (mut stamp, mut sheet) = (DeferredCanvas::new(1, 4, 4), DeferredCanvas::new(2, 8, 4));
    for (colour, x) in [("red", 0), ("blue", 4)] {
        queue(&mut stamp, &mut page, json!([["fillStyle", colour], ["fillRect", 0, 0, 4, 4]]));
        page.canvases.insert(1, stamp.picture());
        queue(&mut sheet, &mut page, json!([["drawImage", {"c": 1}, x, 0]]));
    }
    assert_eq!(px(&mut sheet, &mut page, 1, 1), RED);
    assert_eq!(px(&mut sheet, &mut page, 5, 1), BLUE);
}

#[test]
fn a_waiting_picture_drawn_in_many_slices_still_waits() {
    let mut page = TestPage::default();
    let mut source = DeferredCanvas::new(1, 8, 8);
    queue(&mut source, &mut page, json!([["fillText", "a", 0, 0]]));
    page.canvases.insert(1, source.picture());
    let mut c = DeferredCanvas::new(2, 8, 8);
    for y in 0..600 {
        queue(&mut c, &mut page, json!([["drawImage", { "c": 1 }, 0, y % 8]]));
    }
    assert_eq!(page.shaped.get(), 0);
}

#[test]
fn two_canvases_that_draw_each_other_for_long_stay_short_and_right() {
    let mut page = TestPage::default();
    let (mut a, mut b) = (DeferredCanvas::new(1, 200, 1), DeferredCanvas::new(2, 200, 1));
    queue(&mut a, &mut page, json!([["fillStyle", "red"], ["fillRect", 0, 0, 1, 1]]));
    for _ in 0..90 {
        page.canvases.insert(1, a.picture());
        queue(&mut b, &mut page, json!([["clearRect", 0, 0, 200, 1], ["drawImage", {"c": 1}, 1, 0]]));
        page.canvases.insert(2, b.picture());
        queue(&mut a, &mut page, json!([["clearRect", 0, 0, 200, 1], ["drawImage", {"c": 2}, 1, 0]]));
    }
    assert_eq!(px(&mut a, &mut page, 180, 0), RED);
    assert_eq!(px(&mut a, &mut page, 0, 0), [0; 4]);
}

#[test]
fn image_data_lands_on_the_calls_before_it_and_under_the_ones_after() {
    let mut page = TestPage::default();
    let mut c = DeferredCanvas::new(1, 3, 1);
    queue(&mut c, &mut page, json!([["fillStyle", "red"], ["fillRect", 0, 0, 3, 1]]));
    c.put_image_data(&mut page, &[0, 0, 255, 255, 0, 0, 255, 255], (2, 1), (1, 0));
    queue(&mut c, &mut page, json!([["fillRect", 2, 0, 1, 1]]));
    assert_eq!([0, 1, 2].map(|x| px(&mut c, &mut page, x, 0)), [RED, BLUE, RED]);
}

#[test]
fn a_reset_is_a_new_version_each_time() {
    let mut page = TestPage::default();
    let mut c = DeferredCanvas::new(1, 4, 4);
    let mut frame = |c: &mut DeferredCanvas| {
        c.reset(4, 4);
        queue(c, &mut page, json!([["fillRect", 0, 0, 1, 1]]));
        c.version
    };
    assert_ne!(frame(&mut c), frame(&mut c));
}
