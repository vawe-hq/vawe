use std::path::Path;
use ve_render::{FrameSource, PageRenderer};

const PX_PAGE: &str = r#"<!DOCTYPE html><html><head><meta name="duration" content="1"><meta name="aspect" content="16:9">
<style>*{margin:0}html,body{background:#101820}
#fixed{position:absolute;left:1500px;top:100px;width:240px;height:240px;background:#ffd400}</style></head><body><div id="fixed"></div></body></html>"#;

fn pixel(data: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let i = ((y * width + x) * 4) as usize;
    [data[i], data[i + 1], data[i + 2]]
}

#[test]
fn a_px_page_lays_out_at_the_aspect_size_whatever_the_frame_size() {
    let mut r = PageRenderer::from_html(PX_PAGE, Path::new("px.html"), (480, 270)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert_eq!((frame.width, frame.height), (480, 270));
    assert_eq!(pixel(&frame.data, 480, 390, 40), [0xff, 0xd4, 0x00]);
    assert_eq!(pixel(&frame.data, 480, 300, 40), [0x10, 0x18, 0x20]);
}

#[test]
fn the_page_sees_the_aspect_size_as_its_viewport() {
    let mut r = PageRenderer::from_html(PX_PAGE, Path::new("px.html"), (480, 270)).unwrap();
    assert_eq!(r.eval_json("[innerWidth, innerHeight]").unwrap(), "[1920,1080]");
}

#[test]
fn a_full_size_frame_is_not_scaled() {
    let mut r = PageRenderer::from_html(PX_PAGE, Path::new("px.html"), (1920, 1080)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert_eq!(pixel(&frame.data, 1920, 1500, 100), [0xff, 0xd4, 0x00]);
    assert_eq!(pixel(&frame.data, 1920, 1499, 100), [0x10, 0x18, 0x20]);
}

#[test]
fn get_computed_style_answers_in_the_values_chrome_gives() {
    let html = r#"<!DOCTYPE html><html><head><style>:root{--beat-1:1.5s}
    .row{font-size:20px;gap:0.5em;color:#0c1a14;letter-spacing:-0.1em;font-weight:700}</style></head><body><div class="row">x</div></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("cs.html"), (480, 270)).unwrap();
    let got = r
        .eval_json("(() => { const s = getComputedStyle(document.querySelector('.row')); return [s.columnGap, s.fontSize, s.color, s.letterSpacing, s.getPropertyValue('font-weight'), s.font, getComputedStyle(document.documentElement).getPropertyValue('--beat-1')]; })()")
        .unwrap();
    assert_eq!(got, r#"["10px","20px","rgb(12, 26, 20)","-2px","700","700 20px sans-serif","1.5s"]"#);
}

#[test]
fn a_range_over_an_element_measures_its_text_not_the_box() {
    let html = r#"<!DOCTYPE html><html><body style="margin:0"><b id="a" style="display:block;font-size:40px">iiii</b><b id="b" style="display:block;font-size:40px">WWWW</b></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("range.html"), (480, 270)).unwrap();
    let got = r
        .eval_json("(() => { const w = (id) => { const g = document.createRange(); g.selectNodeContents(document.getElementById(id)); return g.getBoundingClientRect().width; }; return [w('a'), w('b'), document.getElementById('a').getBoundingClientRect().width]; })()")
        .unwrap();
    let widths: Vec<f64> = got.trim_matches(['[', ']']).split(',').map(|v| v.parse().unwrap()).collect();
    assert!(widths[0] > 10.0 && widths[0] < widths[1] && widths[1] < 400.0, "{widths:?}");
    assert_eq!(widths[2], 1920.0);
}

#[test]
fn overflow_hidden_clips_a_child_that_sticks_out_of_its_box() {
    let html = r#"<!DOCTYPE html><html><head><meta name="aspect" content="16:9"><style>*{margin:0}html,body{background:#101820}
    #clip{position:absolute;left:100px;top:100px;width:200px;height:200px;overflow:hidden}
    #big{width:800px;height:800px;background:#ffd400}</style></head><body><div id="clip"><div id="big"></div></div></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("clip.html"), (1920, 1080)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert_eq!(pixel(&frame.data, 1920, 200, 200), [0xff, 0xd4, 0x00]);
    assert_eq!(pixel(&frame.data, 1920, 400, 200), [0x10, 0x18, 0x20]);
    assert_eq!(pixel(&frame.data, 1920, 200, 400), [0x10, 0x18, 0x20]);
}

#[test]
fn a_3d_transform_fails_the_render_instead_of_drawing_flat() {
    let css = r#"<!DOCTYPE html><html><head><style>#a{width:100px;height:100px;background:red;transform:perspective(400px) rotateY(30deg)}</style></head><body><div id="a"></div></body></html>"#;
    let mut r = PageRenderer::from_html(css, Path::new("t3d.html"), (480, 270)).unwrap();
    let _ = r.frame_at(0.0);
    assert!(r.problems().iter().any(|p| p.contains("transform")), "{:?}", r.problems());
    let js = r#"<!DOCTYPE html><html><head><style>#a{width:100px;height:100px;background:red}</style></head><body><div id="a"></div>
<script>document.getElementById('a').animate([{transform:'rotateY(0deg)'},{transform:'rotateY(80deg)'}],{duration:1000,fill:'both'})</script></body></html>"#;
    let mut r = PageRenderer::from_html(js, Path::new("t3d-anim.html"), (480, 270)).unwrap();
    let _ = r.frame_at(500.0);
    assert!(r.problems().iter().any(|p| p.contains("transform")), "{:?}", r.problems());
}
