use std::sync::Arc;

use serde_json::{Value, json};
use ve_canvas::{Canvas, Env, FontSpec, ImageRef, ShapedText, TextShaper};

struct NoEnv;

impl TextShaper for NoEnv {
    fn shape(&mut self, _: &str, _: &FontSpec) -> Option<ShapedText> {
        None
    }
}

impl Env for NoEnv {
    fn image(&mut self, _: &ImageRef) -> Option<Arc<ve_canvas::Bitmap>> {
        None
    }
}

fn run(c: &mut Canvas, cmds: Value) {
    for cmd in cmds.as_array().unwrap() {
        c.exec(cmd, &mut NoEnv);
    }
}

fn px(c: &Canvas, x: i32, y: i32) -> [u8; 4] {
    let d = c.get_image_data(x, y, 1, 1);
    [d[0], d[1], d[2], d[3]]
}

#[test]
fn fill_rect_covers_exactly_its_pixels() {
    let mut c = Canvas::new(1, 20, 20);
    run(&mut c, json!([["fillStyle", "#ff0000"], ["fillRect", 5, 5, 10, 10]]));
    assert_eq!(px(&c, 5, 5), [255, 0, 0, 255]);
    assert_eq!(px(&c, 14, 14), [255, 0, 0, 255]);
    assert_eq!(px(&c, 15, 15), [0, 0, 0, 0]);
    assert_eq!(px(&c, 4, 5), [0, 0, 0, 0]);
}

#[test]
fn clear_rect_and_global_alpha() {
    let mut c = Canvas::new(1, 10, 10);
    run(&mut c, json!([["fillStyle", "#00ff00"], ["globalAlpha", 0.5], ["fillRect", 0, 0, 10, 10]]));
    let p = px(&c, 3, 3);
    assert!((p[3] as i32 - 128).abs() <= 1 && p[1] >= 254, "{p:?}");
    run(&mut c, json!([["clearRect", 0, 0, 5, 10]]));
    assert_eq!(px(&c, 2, 2), [0, 0, 0, 0]);
    assert_ne!(px(&c, 7, 2)[3], 0);
}

#[test]
fn save_restore_and_transform() {
    let mut c = Canvas::new(1, 20, 20);
    run(&mut c, json!([["save"], ["translate", 10, 10], ["fillStyle", "#0000ff"], ["fillRect", 0, 0, 5, 5], ["restore"], ["fillRect", 0, 0, 2, 2]]));
    assert_eq!(px(&c, 11, 11), [0, 0, 255, 255]);
    assert_eq!(px(&c, 0, 0), [0, 0, 0, 255]);
    assert_eq!(c.exec(&json!(["getTransform"]), &mut NoEnv), json!([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
}

#[test]
fn arc_fills_a_disc() {
    let mut c = Canvas::new(1, 40, 40);
    run(&mut c, json!([["fillStyle", "white"], ["beginPath"], ["arc", 20, 20, 10, 0, std::f64::consts::TAU, false], ["fill", "nonzero"]]));
    assert_eq!(px(&c, 20, 20), [255, 255, 255, 255]);
    assert_eq!(px(&c, 20, 12), [255, 255, 255, 255]);
    assert_eq!(px(&c, 20, 5), [0, 0, 0, 0]);
    assert_eq!(px(&c, 2, 2), [0, 0, 0, 0]);
}

#[test]
fn linear_gradient_runs_from_one_stop_to_the_other() {
    let mut c = Canvas::new(1, 100, 4);
    run(&mut c, json!([["fillStyle", {"t": "lin", "c": [0, 0, 100, 0], "s": [[0, "#000000"], [1, "#ffffff"]]}], ["fillRect", 0, 0, 100, 4]]));
    let (a, b, z) = (px(&c, 2, 1)[0], px(&c, 50, 1)[0], px(&c, 97, 1)[0]);
    assert!(a < 15 && (b as i32 - 128).abs() < 8 && z > 240, "{a} {b} {z}");
}

#[test]
fn clip_limits_later_drawing() {
    let mut c = Canvas::new(1, 20, 20);
    run(&mut c, json!([["beginPath"], ["rect", 0, 0, 10, 20], ["clip", "nonzero"], ["fillStyle", "red"], ["fillRect", 0, 0, 20, 20]]));
    assert_eq!(px(&c, 5, 5), [255, 0, 0, 255]);
    assert_eq!(px(&c, 15, 5), [0, 0, 0, 0]);
}

#[test]
fn destination_out_erases_and_source_in_keeps_only_the_overlap() {
    let mut c = Canvas::new(1, 20, 20);
    run(&mut c, json!([["fillStyle", "red"], ["fillRect", 0, 0, 20, 20], ["globalCompositeOperation", "destination-out"], ["fillRect", 5, 5, 5, 5]]));
    assert_eq!(px(&c, 7, 7)[3], 0);
    assert_eq!(px(&c, 1, 1)[3], 255);
    run(&mut c, json!([["globalCompositeOperation", "source-in"], ["fillStyle", "blue"], ["fillRect", 0, 0, 3, 3]]));
    assert_eq!(px(&c, 1, 1), [0, 0, 255, 255]);
    assert_eq!(px(&c, 10, 10), [0, 0, 0, 0]);
}

#[test]
fn shadow_lands_offset_from_the_shape() {
    let mut c = Canvas::new(1, 40, 40);
    run(&mut c, json!([["shadowColor", "#000000"], ["shadowOffsetX", 10], ["shadowOffsetY", 0], ["fillStyle", "red"], ["fillRect", 5, 15, 8, 8]]));
    assert_eq!(px(&c, 8, 18), [255, 0, 0, 255]);
    assert_eq!(px(&c, 20, 18), [0, 0, 0, 255]);
}

#[test]
fn filter_blur_spreads_ink() {
    let mut c = Canvas::new(1, 40, 40);
    run(&mut c, json!([["filter", "blur(3px)"], ["fillStyle", "white"], ["fillRect", 15, 15, 10, 10]]));
    assert!(px(&c, 13, 20)[3] > 10);
    assert!(px(&c, 20, 20)[3] > 200);
}

#[test]
fn image_data_round_trips() {
    let mut c = Canvas::new(1, 4, 4);
    let data: Vec<u8> = (0..16).flat_map(|i| [i * 10, 200, 100, 255]).collect();
    c.put_image_data(&data, 4, 4, 0, 0);
    assert_eq!(c.get_image_data(0, 0, 4, 4), data);
    assert_eq!(c.get_image_data(-1, 0, 1, 1), vec![0, 0, 0, 0]);
}

struct Src(Arc<ve_canvas::Bitmap>);

impl TextShaper for Src {
    fn shape(&mut self, _: &str, _: &FontSpec) -> Option<ShapedText> {
        None
    }
}

impl Env for Src {
    fn image(&mut self, _: &ImageRef) -> Option<Arc<ve_canvas::Bitmap>> {
        Some(self.0.clone())
    }
}

#[test]
fn draw_image_copies_another_canvas_scaled() {
    let mut a = Canvas::new(1, 2, 2);
    run(&mut a, json!([["fillStyle", "#336699"], ["fillRect", 0, 0, 2, 2]]));
    let mut env = Src(Arc::new(a.pixmap().clone()));
    let mut b = Canvas::new(2, 20, 20);
    b.exec(&json!(["drawImage", {"c": 1}, 0, 0, 20, 20]), &mut env);
    assert_eq!(px(&b, 10, 10), [0x33, 0x66, 0x99, 255]);
}

#[test]
fn font_shorthand() {
    let f = ve_canvas::parse_font("italic 700 24px/1.2 'Anybody', sans-serif", &FontSpec::default()).unwrap();
    assert_eq!((f.size, f.weight, f.italic), (24.0, 700.0, true));
    assert_eq!(f.family, "'Anybody', sans-serif");
    assert!(ve_canvas::parse_font("bogus", &FontSpec::default()).is_none());
}

#[test]
fn a_minified_draw_image_reads_a_mip_level_at_medium_and_high_quality_only() {
    let mut stripes = Canvas::new(1, 64, 64);
    run(&mut stripes, json!([["fillStyle", "#000000"], ["fillRect", 0, 0, 64, 64], ["fillStyle", "#ffffff"]]));
    for x in (2..64).step_by(8) {
        run(&mut stripes, json!([["fillRect", x, 0, 4, 64]]));
    }
    let mut env = Src(Arc::new(stripes.pixmap().clone()));
    let draw = |quality: &str, env: &mut Src| {
        let mut c = Canvas::new(2, 8, 8);
        c.exec(&json!(["imageSmoothingQuality", quality]), env);
        c.exec(&json!(["drawImage", {"c": 1}, 0, 0, 8, 8]), env);
        px(&c, 3, 3)[0]
    };
    let grey = |v: u8| v.abs_diff(127) <= 1;
    assert!(grey(draw("medium", &mut env)), "the mip level averages the stripes");
    assert!(grey(draw("high", &mut env)));
    assert!(!grey(draw("low", &mut env)), "low is bilinear without mips, as Chrome's default");
}
