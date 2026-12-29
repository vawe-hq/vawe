use std::path::Path;
use ve_render::{FrameSource, PageRenderer};

fn open(html: &str) -> PageRenderer {
    PageRenderer::from_html(html, Path::new("typed.html"), (480, 270)).unwrap()
}

#[test]
fn an_animated_value_the_typed_style_rejects_fails_the_render() {
    let html = r#"<!DOCTYPE html><html><body><div id="a" style="width:100px;height:100px;background:red"></div><script>
    document.getElementById('a').animate([{ backdropFilter: 'drop-shadow(0px 0px 1px red)' }, { backdropFilter: 'drop-shadow(0px 0px 4px red)' }], { duration: 1000, fill: 'both' });</script></body></html>"#;
    let mut r = open(html);
    r.frame_at(500.0).unwrap();
    let err = r.check_faithful().unwrap_err().to_string();
    assert!(err.contains("filter") && !err.contains("warning: "), "{err}");
}

#[test]
fn a_rule_the_engine_cannot_read_fails_the_render() {
    for (css, want) in [
        ("@scope (body) { div { color: red } }", "`@scope (body)` is not supported"),
        ("div:lang(en) { color: red }", "the selector `div:lang(en)` is not supported"),
    ] {
        let framed = format!("<iframe srcdoc='<style>{css}</style><div>x</div>'></iframe>");
        for body in [format!("<style>{css}</style><div>x</div>"), framed] {
            let mut r = open(&format!("<!DOCTYPE html><html><body>{body}</body></html>"));
            r.frame_at(0.0).unwrap();
            let err = r.check_faithful().unwrap_err().to_string();
            assert!(err.contains(want), "{body}: {err}");
        }
    }
}

#[test]
fn an_elliptical_corner_and_its_shadow_are_not_a_warning() {
    let html = r#"<!DOCTYPE html><html><body style="margin:0"><div style="width:200px;height:100px;background:red;border-radius:50% / 20%;box-shadow:0 4px 8px #000"></div></body></html>"#;
    let mut r = open(html);
    r.frame_at(0.0).unwrap();
    assert_eq!(r.problems(), Vec::<String>::new());
}

#[test]
fn get_computed_style_prints_typed_values_the_way_chrome_does() {
    let html = r#"<!DOCTYPE html><html><head><style>#a{transform:translate(10px,20px) scale(2);margin:1em 2em;line-height:1.5;font-size:20px;opacity:.5;border-radius:4px 8px;background:#102030}
    @keyframes k{from{opacity:0}to{opacity:1}}</style></head><body><div id="a">x</div></body></html>"#;
    let mut r = open(html);
    let got = r
        .eval_json("(() => { const s = getComputedStyle(document.getElementById('a')); return [s.transform, s.margin, s.lineHeight, s.opacity, s.borderRadius, s.backgroundColor, s.display, s.getPropertyValue('width'), 'translate' in s, s.length > 50]; })()")
        .unwrap();
    assert_eq!(got, r#"["matrix(2, 0, 0, 2, 10, 20)","20px 40px","30px","0.5","4px 8px","rgb(16, 32, 48)","block","1824px",true,true]"#);
}

#[test]
fn style_reads_and_writes_go_through_the_inline_attribute() {
    let html = r#"<!DOCTYPE html><html><body><div id="a" style="color: red"></div></body></html>"#;
    let mut r = open(html);
    let got = r
        .eval_json("(() => { const a = document.getElementById('a'); a.style.opacity = '.5'; a.style.setProperty('width', '10px', 'important'); return [a.getAttribute('style'), a.style.getPropertyPriority('width'), a.style.length, getComputedStyle(a).opacity]; })()")
        .unwrap();
    assert_eq!(got, r#"["color: red; opacity: .5; width: 10px !important;","important",3,"0.5"]"#);
}
