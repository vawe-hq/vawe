//! Animated custom properties: typed by `@property`, read by descendants through `var()`.

use std::path::Path;
use ve_render::{FrameSource, PageRenderer};

fn page(css: &str, body: &str, script: &str) -> PageRenderer {
    let html = format!(
        r#"<!DOCTYPE html><html><head><meta name="duration" content="1"><style>*{{margin:0}}html,body{{background:#000}}{css}</style></head><body>{body}<script>{script}</script></body></html>"#
    );
    PageRenderer::from_html(&html, Path::new("custom.html"), (1920, 1080)).unwrap()
}

fn read(r: &mut PageRenderer, ms: f64, expression: &str) -> String {
    r.frame_at(ms).unwrap();
    r.check_faithful().unwrap();
    r.eval_json(expression).unwrap()
}

fn pixel(r: &mut PageRenderer, ms: f64, x: usize, y: usize) -> [u8; 3] {
    let f = r.frame_at(ms).unwrap();
    r.check_faithful().unwrap();
    let i = (y * f.width as usize + x) * 4;
    [f.data[i], f.data[i + 1], f.data[i + 2]]
}

const LIT: &str = "@property --lit{syntax:'<number>';inherits:true;initial-value:0}#in{width:480px;height:270px;background:#fff;opacity:var(--lit)}";
const LINEAR: &str = "{duration:1000,fill:'both',easing:'linear'}";

#[test]
fn a_registered_number_reaches_a_descendant_through_var() {
    let mut r =
        page(LIT, "<div id=world><p><div id=in></div></div>", &format!("document.getElementById('world').animate([{{'--lit':0}},{{'--lit':1}}],{LINEAR})"));
    assert_eq!(pixel(&mut r, 0.0, 100, 100), [0; 3]);
    assert_eq!(pixel(&mut r, 1000.0, 100, 100), [255; 3]);
    let half = pixel(&mut r, 500.0, 100, 100);
    assert!((127..=128).contains(&half[0]), "{half:?}");
    assert_eq!(pixel(&mut r, 0.0, 100, 100), [0; 3], "a seek back forgets the later value");
}

#[test]
fn a_registered_colour_blends_and_a_script_reads_it_as_rgb() {
    let css = "@property --c{syntax:'<color>';inherits:true;initial-value:#ff0000}#a{color:var(--c)}";
    let mut r =
        page(css, "<div id=a><b id=b>x</b></div>", &format!("document.getElementById('a').animate([{{'--c':'#000000'}},{{'--c':'#c86432'}}],{LINEAR})"));
    let read_both = "[getComputedStyle(document.getElementById('b')).getPropertyValue('--c'),getComputedStyle(document.getElementById('b')).color]";
    assert_eq!(read(&mut r, 500.0, read_both), r#"["rgb(100, 50, 25)","rgb(100, 50, 25)"]"#);
}

#[test]
fn an_unregistered_property_flips_halfway() {
    let mut r = page(
        "#a{width:var(--w);height:270px;background:#fff}",
        "<div id=a></div>",
        &format!("document.getElementById('a').animate([{{'--w':'100px'}},{{'--w':'300px'}}],{LINEAR})"),
    );
    assert_eq!(pixel(&mut r, 499.0, 200, 100), [0; 3]);
    assert_eq!(pixel(&mut r, 501.0, 200, 100), [255; 3]);
}

#[test]
fn a_css_animation_of_a_length_moves_the_layout() {
    let css = "@property --w{syntax:'<length>';inherits:false;initial-value:0px}@keyframes g{to{--w:400px}}#a{animation:g 1s linear both;width:calc(var(--w) / 2);height:270px;background:#fff}";
    let mut r = page(css, "<div id=a></div>", "");
    assert_eq!(pixel(&mut r, 500.0, 90, 100), [255; 3]);
    assert_eq!(pixel(&mut r, 500.0, 110, 100), [0; 3]);
    assert_eq!(read(&mut r, 1000.0, "document.getElementById('a').getBoundingClientRect().width"), "200");
}

#[test]
fn the_rule_gives_the_initial_value_and_stops_inheritance() {
    let css = "@property --n{syntax:'<number>';inherits:false;initial-value:7}#a{--n:3}#c{--n:red}";
    let mut r = page(css, "<div id=a><div id=b></div><div id=c></div></div>", "");
    let all = "['a','b','c'].map(i=>getComputedStyle(document.getElementById(i)).getPropertyValue('--n').trim())";
    assert_eq!(read(&mut r, 0.0, all), r#"["3","7","7"]"#);
}

#[test]
fn an_important_declaration_wins_over_the_animation() {
    let mut r = page(
        &format!("{LIT}#world{{--lit:0!important}}"),
        "<div id=world><div id=in></div></div>",
        &format!("document.getElementById('world').animate([{{'--lit':1}},{{'--lit':1}}],{LINEAR})"),
    );
    assert_eq!(pixel(&mut r, 500.0, 100, 100), [0; 3]);
}

#[test]
fn another_keyframe_reads_the_animated_value() {
    let script = format!(
        "const a=document.getElementById('in');a.animate([{{'--lit':0}},{{'--lit':1}}],{LINEAR});a.animate([{{width:'calc(var(--lit) * 400px)'}},{{width:'calc(var(--lit) * 400px)'}}],{LINEAR})"
    );
    let mut r = page("@property --lit{syntax:'<number>';inherits:true;initial-value:0}#in{height:270px;background:#fff}", "<div id=in></div>", &script);
    assert_eq!(pixel(&mut r, 500.0, 190, 100), [255; 3]);
    assert_eq!(pixel(&mut r, 500.0, 210, 100), [0; 3]);
}

#[test]
fn a_keyframe_that_breaks_the_syntax_fails_the_render() {
    let mut r = page(LIT, "<div id=in></div>", &format!("document.getElementById('in').animate([{{'--lit':'red'}},{{'--lit':1}}],{LINEAR})"));
    let _ = r.frame_at(500.0);
    assert!(r.check_faithful().unwrap_err().to_string().contains("--lit"));
}

fn refusal(css: &str, body: &str, script: &str) -> String {
    let mut r = page(css, body, script);
    let _ = r.frame_at(750.0);
    r.check_faithful().err().map_or_else(String::new, |e| e.to_string())
}

const W: &str = "@property --w{syntax:'<length>';inherits:true;initial-value:0px}#a{width:var(--w);height:50px;background:#fff}";

#[test]
fn what_would_draw_wrong_is_refused() {
    let animate = |frames: &str| format!("document.getElementById('a').animate([{frames}],{LINEAR})");
    let cases = [
        (W.to_string(), "CSS.registerProperty({name:'--x',syntax:'<length>',inherits:false,initialValue:'0px'})".to_string(), "registerProperty"),
        (W.to_string(), animate("{'--w':'2em'},{'--w':'4em'}"), "font units"),
        (W.to_string(), animate("{'--w':'min(100px,5vw)'},{'--w':'500px'}"), "blended"),
        ("@property --n{syntax:'<integer>';inherits:false;initial-value:1}#a{--n:calc(2*3);width:calc(var(--n)*50px)}".into(), String::new(), "math function"),
        (
            "#a{--b:var(--c);--c:0px;width:var(--d,0px)}".into(),
            format!("{};{}", animate("{'--c':'0px'},{'--c':'400px'}"), animate("{'--d':'var(--b)'},{'--d':'var(--b)'}")),
            "reads another",
        ),
    ];
    for (css, script, want) in cases {
        let got = refusal(&css, "<div id=a></div>", &script);
        assert!(got.contains(want), "{want}: {got:?}");
    }
}

#[test]
fn a_keyframe_may_read_a_property_that_no_animation_changes() {
    let script = format!(
        "const a=document.getElementById('a');a.animate([{{'--w':'var(--to)'}},{{'--w':'var(--to)'}}],{LINEAR});a.animate([{{'--z':'1'}},{{'--z':'2'}}],{LINEAR})"
    );
    assert_eq!(refusal(&format!("{W}#a{{--to:300px}}"), "<div id=a></div>", &script), "");
}

#[test]
fn an_initial_value_in_font_units_drops_the_rule() {
    let mut r = page("@property --q{syntax:'<length>';inherits:false;initial-value:2em}#a{width:var(--q,5px)}", "<div id=a></div>", "");
    assert_eq!(read(&mut r, 0.0, "getComputedStyle(document.getElementById('a')).width"), r#""5px""#);
}

#[test]
fn offset_width_follows_the_animated_property() {
    let mut r = page(W, "<div id=a></div>", &format!("document.getElementById('a').animate([{{'--w':'0px'}},{{'--w':'400px'}}],{LINEAR})"));
    assert_eq!(read(&mut r, 500.0, "document.getElementById('a').offsetWidth"), "200");
    assert_eq!(read(&mut r, 250.0, "document.getElementById('a').offsetWidth"), "100");
}
