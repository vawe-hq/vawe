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
    assert_eq!(got, r#"["10px","20px","rgb(12, 26, 20)","-2px","700","700 20px serif","1.5s"]"#);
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
fn a_3d_transform_renders_flat_and_in_a_preserve_3d_context() {
    let html = r#"<!DOCTYPE html><html><head><style>*{margin:0}body{background:#fff}#p{position:absolute;left:660px;top:240px;width:600px;height:600px;perspective:500px}
#a{width:600px;height:600px;background:#f00;transform:rotateY(40deg)}</style></head><body><div id="p"><div id="a"></div></div></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("t3d.html"), (480, 270)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert!(r.problems().is_empty(), "{:?}", r.problems());
    assert_eq!(pixel(&frame.data, 480, 240, 135), [0xff, 0, 0]);
    assert_eq!(pixel(&frame.data, 480, 158, 135), [0xff, 0, 0], "the near side grows past the box");
    assert_eq!(pixel(&frame.data, 480, 300, 135), [0xff, 0xff, 0xff], "the far side moves in");
    let deep = html.replace("#p{", "#p{transform-style:preserve-3d;");
    let mut r = PageRenderer::from_html(&deep, Path::new("t3d-deep.html"), (480, 270)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert!(r.problems().is_empty(), "{:?}", r.problems());
    assert_eq!(pixel(&frame.data, 480, 158, 135), [0xff, 0, 0], "one plane in a preserve-3d context draws as in a flat one");
}

#[test]
fn a_first_frame_at_t_matches_the_frame_at_t_after_earlier_frames() {
    let html = r#"<!DOCTYPE html><html><head><style>*{margin:0}body{background:#fff}#a{position:absolute;left:100px;top:100px;width:200px;height:200px;background:#f00;animation:m 2s linear both}
@keyframes m{from{transform:translateX(0)}to{transform:translateX(400px)}}</style></head><body><div id="a"></div></body></html>"#;
    let mut still = PageRenderer::from_html(html, Path::new("still.html"), (480, 270)).unwrap();
    let alone = still.frame_at(1000.0).unwrap();
    let mut run = PageRenderer::from_html(html, Path::new("run.html"), (480, 270)).unwrap();
    run.frame_at(0.0).unwrap();
    let after = run.frame_at(1000.0).unwrap();
    assert!(alone.data == after.data, "a still at 1 s draws the animation at 1 s, not at its start");
    assert_ne!(pixel(&alone.data, 480, 60, 100), [0xff, 0, 0], "the box has moved off its start");
}

#[test]
fn offset_left_and_top_are_from_the_offset_parent_padding_edge() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0;padding-left:8px} #a{position:absolute;left:100px;top:50px;border:5px solid}
    #b{margin-left:20px} #c{position:relative;margin-left:7px} #d{display:inline-block;width:0;height:0} #hidden{display:none}</style></head>
    <body><div id="a"><div id="b">x <span id="c">y<i id="d"></i></span></div></div><div id="s">z</div><div id="hidden"><p id="h"></p></div></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("offsets.html"), (1920, 1080)).unwrap();
    let got = r
        .eval_json("(() => { const $ = (id) => document.getElementById(id); return [$('a').offsetLeft, $('a').offsetTop, $('a').offsetParent.tagName, $('b').offsetLeft, $('b').offsetTop, $('b').offsetParent.id, $('c').offsetParent.id, $('d').offsetParent.id, $('d').offsetLeft > 0, $('s').offsetLeft, $('s').offsetParent.tagName, $('h').offsetParent, document.body.offsetParent]; })()")
        .unwrap();
    assert_eq!(got, r#"[100,50,"BODY",20,0,"a","a","c",true,8,"BODY",null,null]"#);
}

#[test]
fn an_svg_image_draws_its_foreign_object_html_with_the_engine() {
    let html = r#"<!DOCTYPE html><html><body><script>
    window.draw = async (inner) => {
      const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 20 10"><style>.r{background:#ff0000}</style><foreignObject width="20" height="10">${inner}</foreignObject></svg>`;
      const img = new Image(); img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
      try { await img.decode(); } catch (e) { return e.message; }
      const c = document.createElement('canvas'); c.width = 40; c.height = 20;
      const x = c.getContext('2d'); x.drawImage(img, 0, 0, 40, 20);
      const px = (a, b) => [...x.getImageData(a, b, 1, 1).data];
      return [img.naturalWidth, img.naturalHeight, px(5, 5), px(19, 19), px(25, 5)];
    };
    </script></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("fo.html"), (480, 270)).unwrap();
    let got = r.eval_json(r#"draw('<div xmlns="http://www.w3.org/1999/xhtml" class="r" style="width:10px;height:10px"></div>')"#).unwrap();
    assert_eq!(got, "[40,20,[255,0,0,255],[255,0,0,255],[0,0,0,0]]", "the 10px box covers 20 image px at the viewBox scale");
    let got = r.eval_json(r#"draw('<p>x</p></foreignObject><rect width="5" height="5"/><foreignObject>')"#).unwrap();
    assert_eq!(got, r#""SVG <rect> beside <foreignObject> in an image is not supported by vawe-engine yet""#);
}

#[test]
fn an_iframe_document_is_styled_by_its_own_sheets_and_drawn_in_its_box() {
    let html = r#"<!DOCTYPE html><html><head><style>html,body{margin:0} p{color:blue} iframe[srcdoc]{border:0;display:block;width:40px;height:20px}</style></head><body>
    <iframe srcdoc="<style>body{margin:0;background:#00ff00}</style><div id=d style='width:10px;height:10px;background:#ff0000'></div><p id=p>x</p>"></iframe>
    <script>
      const f = document.querySelector('iframe'), d = f.contentDocument;
      const blank = document.createElement('iframe'); document.body.appendChild(blank);
      const q = blank.contentDocument.createElement('p'); blank.contentDocument.body.appendChild(q);
      window.out = [getComputedStyle(d.getElementById('p')).color, getComputedStyle(d.body).backgroundColor, d.defaultView.getComputedStyle(q).color, getComputedStyle(blank.contentDocument.body).marginTop, getComputedStyle(blank).borderTopStyle];
      blank.remove();
    </script></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("frame.html"), (1920, 1080)).unwrap();
    assert_eq!(
        r.eval_json("window.out").unwrap(),
        r#"["rgb(0, 0, 0)","rgb(0, 255, 0)","rgb(0, 0, 0)","8px","inset"]"#,
        "the page sheet does not reach into a frame"
    );
    let frame = r.frame_at(0.0).unwrap();
    assert_eq!(pixel(&frame.data, frame.width, 5, 5), [255, 0, 0]);
    assert_eq!(pixel(&frame.data, frame.width, 30, 5), [0, 255, 0]);
    assert_eq!(pixel(&frame.data, frame.width, 30, 30), [255, 255, 255], "the frame stays inside its 40x20 box");
}

#[test]
fn text_measured_before_its_web_font_loads_measures_the_fallback_as_chrome_does() {
    let font = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages");
    let file = std::fs::read_dir(&font)
        .unwrap()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "woff2" || x == "ttf"));
    let Some(file) = file else { return };
    let dir = std::env::temp_dir().join(format!("ve-webfont-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&file, dir.join(format!("f.{}", file.extension().unwrap().to_str().unwrap()))).unwrap();
    let ext = file.extension().unwrap().to_str().unwrap().to_string();
    let html = format!(
        r#"<!DOCTYPE html><html><head><style>@font-face{{font-family:Web;src:url(f.{ext})}} body{{margin:0}} span{{font:40px Web, monospace}}</style></head><body><script type="module">
        await document.fonts.ready;
        const s = document.createElement('span'); s.textContent = 'iiiii'; document.body.appendChild(s);
        const early = s.offsetWidth;
        const status = [...document.fonts].map((f) => f.status);
        await document.fonts.ready;
        window.result = [early, s.offsetWidth !== early, status, [...document.fonts].map((f) => f.status)];
        </script></body></html>"#
    );
    let mut r = PageRenderer::from_html(&html, &dir.join("page.html"), (1920, 1080)).unwrap();
    let got = r.eval_json("window.result").unwrap();
    assert!(got.starts_with("[120,true,"), "five monospace i at 40px are 120px wide until the web font loads: {got}");
    assert!(got.ends_with(r#"["unloaded"],["loaded"]]"#), "{got}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_web_font_first_asked_for_in_a_seek_gives_the_same_frame_fresh_or_after_other_frames() {
    let Some(file) = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages/text"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "woff2"))
    else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("ve-webfont-seek-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&file, dir.join("f.woff2")).unwrap();
    let html = r#"<!DOCTYPE html><html><head><meta name="duration" content="2"><style>@font-face{font-family:Web;src:url(f.woff2)} body{margin:0} span{font:60px Web, monospace} #bar{height:20px;background:#000}</style></head><body><div id=bar></div><script>
      window.__pageSeek = (t) => {
        const s = document.querySelector('span') || document.body.appendChild(document.createElement('span'));
        s.textContent = t < 1 ? '' : 'wide text';
        document.getElementById('bar').style.width = s.offsetWidth + 'px';
      };
    </script></body></html>"#;
    let render = |times: &[f64]| {
        let mut r = PageRenderer::from_html(html, &dir.join("page.html"), (480, 270)).unwrap();
        times.iter().map(|t| r.frame_at(*t).unwrap().data).last().unwrap()
    };
    assert!(render(&[1500.0]) == render(&[1200.0, 1500.0]), "the bar measures the web font either way");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn get_bounding_client_rect_maps_through_transforms_and_offset_sizes_do_not() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0} #a{position:absolute;left:100px;top:100px;width:200px;height:100px;transform:translateX(50px)} #b{width:100px;height:40px;transform:scale(2);transform-origin:0 0}</style></head><body><div id=a><div id=b></div></div></body></html>"#;
    let mut r = PageRenderer::from_html(html, std::path::Path::new("/tmp/page.html"), (1920, 1080)).unwrap();
    let got = r.eval_json("(() => { const b = document.getElementById('b').getBoundingClientRect(); const e = document.getElementById('b'); return [b.x, b.y, b.width, b.height, e.offsetWidth, e.offsetLeft]; })()").unwrap();
    assert_eq!(got, "[150,100,200,80,100,0]");
}

#[test]
fn a_rect_read_sees_the_transform_an_animation_holds_at_that_time() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0}@keyframes push{from{scale:2}to{scale:1}}
    #w{width:400px;transform-origin:0 0;animation:push 1s 5s both}#a{width:100px;height:10px}</style></head><body><div id="w"><div id="a"></div></div></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("rects.html"), (1920, 1080)).unwrap();
    let got = r
        .eval_json("(() => { const a = document.getElementById('a'); const css = a.getBoundingClientRect().width; document.getElementById('w').animate([{ translate: '7px 0' }, { translate: '0 0' }], { delay: 1000, duration: 100, fill: 'both' }); return [css, a.getBoundingClientRect().x, a.offsetWidth]; })()")
        .unwrap();
    assert_eq!(got, "[200,7,100]");
}

#[test]
fn ch_is_measured_in_the_web_font_once_it_is_in_hand() {
    let html = r#"<!DOCTYPE html><html><head><style>@font-face{font-family:W;src:url("Archivo.woff2")}*{margin:0}body{font:200px W}
    #a{width:4ch}span{font-variant-ligatures:none}</style></head><body><div id="a"></div><span id="z">0000</span><script>document.getElementById("a").offsetWidth</script></body></html>"#;
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages/text/ch-web-font.html");
    let mut r = PageRenderer::from_html(html, &page, (1920, 1080)).unwrap();
    r.frame_at(0.5).unwrap();
    let got = r.eval_json("Math.abs(document.getElementById('a').offsetWidth - document.getElementById('z').offsetWidth)").unwrap();
    assert!(got.parse::<f64>().unwrap() <= 1.0, "{got}");
}

#[test]
fn an_animation_in_ch_draws_the_same_on_a_workers_first_frame() {
    let html = r#"<!DOCTYPE html><html><head><style>@font-face{font-family:W;src:url("Archivo.woff2")}*{margin:0}body{background:#fff;font:200px W}
    @keyframes grow{to{width:12ch}}#a{width:4ch;height:100px;background:#000;animation:grow 1s linear both}p{font-size:40px}</style></head><body><div id="a"></div><p>x</p></body></html>"#;
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages/text/ch-anim.html");
    let draw = |before: &[f64]| {
        let mut r = PageRenderer::from_html(html, &page, (1920, 1080)).unwrap();
        for t in before {
            r.frame_at(*t).unwrap();
        }
        r.frame_at(0.25).unwrap().data
    };
    assert!(draw(&[]) == draw(&[0.0]));
}

#[test]
fn a_canvas_draws_every_image_format_an_img_does_and_names_one_it_cannot_read() {
    let page = |src: &str| {
        format!(
            "<!DOCTYPE html><html><body><script>window.px = () => {{ const i = new Image(); i.src = '{src}'; const c = document.createElement('canvas'); c.width = c.height = 2; const x = c.getContext('2d'); x.drawImage(i, 0, 0, 2, 2); return [...x.getImageData(1, 1, 1, 1).data]; }};</script></body></html>"
        )
    };
    let mut webp =
        PageRenderer::from_html(&page("data:image/webp;base64,UklGRh4AAABXRUJQVlA4TBEAAAAvAUAAAAdQs8p0uf+BiOh/AAA="), Path::new("webp.html"), (480, 270))
            .unwrap();
    assert_eq!(webp.eval_json("px()").unwrap(), "[50,102,203,255]");
    let mut bad = PageRenderer::from_html(&page("data:image/avif;base64,AAAA"), Path::new("bad.html"), (480, 270)).unwrap();
    assert_eq!(bad.eval_json("px()").unwrap(), "[0,0,0,0]");
    assert!(bad.problems().iter().any(|p| p.contains("drawImage: cannot read the image data:image/avif")), "{:?}", bad.problems());
}

#[test]
fn a_style_sheet_a_script_writes_is_drawn() {
    let html = r#"<!DOCTYPE html><html><head><style>*{margin:0}body{background:#fff}#a,#b{width:100px;height:100px}</style></head><body><div id="a"></div><div id="b"></div>
    <script>const s = document.createElement('style'); s.textContent = '#a{background:#f00}'; document.head.appendChild(s);
    s.sheet.insertRule('@keyframes k{from{width:100px}to{width:300px}}', 1); s.sheet.insertRule('#b{background:#00f;animation:k 1s linear both}', 2);
    s.sheet.insertRule('#a::after{content:"";display:block;width:10px;height:10px;margin-left:200px;background:#0f0}', 3);</script></body></html>"#;
    let mut r = PageRenderer::from_html(html, Path::new("ss.html"), (1920, 1080)).unwrap();
    let frame = r.frame_at(500.0).unwrap();
    assert_eq!(pixel(&frame.data, 1920, 50, 50), [0xff, 0, 0]);
    assert_eq!(pixel(&frame.data, 1920, 205, 5), [0, 0xff, 0]);
    assert_eq!(pixel(&frame.data, 1920, 195, 150), [0, 0, 0xff]);
    assert_eq!(r.eval_json("(() => { const s = document.querySelectorAll('style')[1].sheet; s.deleteRule(0); return [s.cssRules.length, getComputedStyle(document.getElementById('a')).backgroundColor]; })()").unwrap(), r#"[3,"rgba(0, 0, 0, 0)"]"#);
}

#[test]
fn what_is_off_the_frame_still_blurs_into_it() {
    let html = r#"<!DOCTYPE html><style>*{margin:0}body{background:#fff}div{position:absolute;left:-200px;top:-200px;width:600px;height:600px;background:#000;filter:blur(30px)}</style><div></div>"#;
    let mut r = PageRenderer::from_html(html, Path::new("edge.html"), (1920, 1080)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert_eq!(pixel(&frame.data, 1920, 0, 0), [0, 0, 0]);
}

#[test]
fn a_shadow_under_a_tilted_box_is_not_cut_at_the_layer_edge() {
    let html = r#"<!DOCTYPE html><style>*{margin:0}body{background:#fff}div{position:absolute;left:760px;top:240px;width:400px;height:200px;background:#fff;transform:perspective(2000px) rotateX(30deg);box-shadow:0 300px 80px #000}</style><div></div>"#;
    let mut r = PageRenderer::from_html(html, Path::new("tilt.html"), (1920, 1080)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert!(pixel(&frame.data, 1920, 960, 600)[0] < 40);
}

#[test]
fn a_box_scaled_to_nothing_draws_no_outer_or_inset_shadow() {
    let html = r#"<!DOCTYPE html><style>*{margin:0}body{background:#fff}div{position:absolute;left:860px;top:440px;width:200px;height:200px;transform:scale(0);box-shadow:0 0 40px #000, inset 0 0 40px #000}</style><div></div>"#;
    let mut r = PageRenderer::from_html(html, Path::new("zero.html"), (1920, 1080)).unwrap();
    let frame = r.frame_at(0.0).unwrap();
    assert_eq!(pixel(&frame.data, 1920, 960, 540), [0xff, 0xff, 0xff]);
}
