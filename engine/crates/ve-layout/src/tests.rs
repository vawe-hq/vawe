use std::path::Path;

use ve_dom::Document;
use ve_style::typed::StyleEngine;
use ve_style::{collect_style_sources, inline};

use crate::{BoxKind, FontRegistry, LayoutEngine, LayoutTree, Rect, TaffyLayout, Viewport, load_font_registry};

const VIEWPORT: Viewport = Viewport { width: 1000.0, height: 600.0, scale: 1.0 };

fn lay_with(html: &str, base: &Path, vp: Viewport) -> (Document, LayoutTree) {
    let mut doc = Document::parse(html);
    let mut engine = StyleEngine::new(collect_style_sources(&doc, base));
    engine.set_viewport(vp.width, vp.height);
    if let Some(root) = doc.document_element() {
        inline::set_property(&mut doc, root, "--vw", &format!("{}px", vp.width));
        inline::set_property(&mut doc, root, "--vh", &format!("{}px", vp.height));
    }
    engine.prepare(&mut doc);
    let styles = engine.resolve(&doc);
    let (fonts, _missing) = load_font_registry(engine.font_faces(), base, base);
    let tree = TaffyLayout::new().layout(&doc, &styles, &fonts, vp).unwrap();
    (doc, tree)
}

fn lay(html: &str) -> (Document, LayoutTree) {
    lay_with(html, Path::new("."), VIEWPORT)
}

fn rect(doc: &Document, tree: &LayoutTree, id: &str) -> Rect {
    tree.bounding_rect(doc.get_element_by_id(id).unwrap()).unwrap_or_else(|| panic!("no box for #{id}"))
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

#[test]
fn block_flow_margins_and_percent() {
    let (doc, tree) = lay(
        "<style>body{margin:0} #a{height:100px;margin:10px} #b{width:50%;height:30px;padding:5px;box-sizing:border-box}</style><body><div id=a></div><div id=b></div>",
    );
    let a = rect(&doc, &tree, "a");
    assert_eq!((a.x, a.y, a.w, a.h), (10.0, 10.0, 980.0, 100.0));
    let b = rect(&doc, &tree, "b");
    assert!(close(b.y, 120.0) && close(b.w, 500.0) && close(b.h, 30.0), "{b:?}");
    let body = rect(&doc, &tree, "a");
    let _ = body;
}

#[test]
fn flex_row_gap_and_centering() {
    let (doc, tree) = lay(
        "<style>body{margin:0} .r{display:flex;gap:10px;justify-content:center;align-items:center;height:100px} .r div{width:100px;height:40px} #c{height:80px}</style><body><div class=r><div id=a></div><div id=b></div><div id=c></div></div>",
    );
    let a = rect(&doc, &tree, "a");
    let b = rect(&doc, &tree, "b");
    let c = rect(&doc, &tree, "c");
    assert!(close(a.x, 340.0) && close(b.x, 450.0) && close(c.x, 560.0), "{a:?} {b:?} {c:?}");
    assert!(close(a.y, 30.0) && close(c.y, 10.0));
}

#[test]
fn absolute_inset_and_negative_inset() {
    let (doc, tree) = lay(
        "<style>body{margin:0;height:100%} .w{position:absolute;inset:0;overflow:hidden} .f{position:absolute;inset:-6% -10%} .g{position:absolute;left:50%;top:10px;width:20px;height:20px;translate:-50% 0}</style><body><div class=w id=w><div class=f id=f></div><div class=g id=g></div></div>",
    );
    let w = rect(&doc, &tree, "w");
    assert_eq!((w.x, w.y, w.w, w.h), (0.0, 0.0, 1000.0, 600.0));
    let f = rect(&doc, &tree, "f");
    assert!(close(f.x, -100.0) && close(f.w, 1200.0) && close(f.y, -36.0) && close(f.h, 672.0), "{f:?}");
    let g = rect(&doc, &tree, "g");
    assert!(close(g.x, 500.0) && close(g.y, 10.0), "{g:?}");
}

#[test]
fn grid_place_content_centres_one_cell() {
    let (doc, tree) = lay(
        "<style>body{margin:0} .h{position:absolute;inset:0;display:grid;place-content:center} .h div{width:100px;height:50px}</style><body><div class=h><div id=a></div></div>",
    );
    let a = rect(&doc, &tree, "a");
    assert!(close(a.x, 450.0) && close(a.y, 275.0), "{a:?}");
}

#[test]
fn text_has_glyphs_and_wraps() {
    let html = "<style>body{margin:0;font-family:sans-serif;font-size:20px} #p{width:100px}</style><body><div id=one style='white-space:nowrap'>Hello there world</div><div id=p>Hello there world and more words</div>";
    let (doc, tree) = lay(html);
    let one = rect(&doc, &tree, "one");
    let p = rect(&doc, &tree, "p");
    assert!(one.h > 15.0 && one.h < 40.0, "{one:?}");
    assert!(p.h > one.h * 2.0, "wrapped: {p:?} vs {one:?}");
    let text = doc.children(doc.get_element_by_id("one").unwrap())[0];
    let tb = tree.get(tree.box_of(text).unwrap());
    assert_eq!(tb.kind, BoxKind::Text);
    let runs = &tb.text.as_ref().unwrap().runs;
    let n: usize = runs.iter().map(|r| r.glyphs.len()).sum();
    assert_eq!(n, "Hello there world".chars().count());
    let first = runs[0].glyphs[0];
    assert!(first.x >= 0.0 && first.x < 3.0 && first.y > 10.0 && first.y < 30.0, "{first:?}");
    assert!(tree.font_bytes(runs[0].font).is_some());
}

#[test]
fn flex_items_with_text_size_to_content_and_align() {
    let html = "<style>body{margin:0;font-family:sans-serif;font-size:20px} .row{display:flex;white-space:nowrap;letter-spacing:0.2em} .ch{display:inline-block}</style><body><div class=row id=r><span class=ch id=a>S</span><span class=ch id=b>H</span><span class=ch id=c> </span><span class=ch id=d>IP</span></div>";
    let (doc, tree) = lay(html);
    let (a, b, d) = (rect(&doc, &tree, "a"), rect(&doc, &tree, "b"), rect(&doc, &tree, "d"));
    assert!(a.w > 5.0 && b.w > 5.0 && d.w > a.w, "{a:?} {b:?} {d:?}");
    assert!(close(b.x, a.x + a.w) && d.x > b.x);
    let r = rect(&doc, &tree, "r");
    assert!(r.h > 15.0 && r.h < 40.0);
}

#[test]
fn inline_text_with_span_and_inline_block() {
    let html = "<style>body{margin:0;font-family:sans-serif;font-size:20px;width:800px} .ib{display:inline-block;width:50px;height:30px}</style><body><p id=p style='margin:0'>Hello <b id=b>bold words</b> and <span id=x class=ib></span> end</p>";
    let (doc, tree) = lay(html);
    let b = rect(&doc, &tree, "b");
    let x = rect(&doc, &tree, "x");
    let p = rect(&doc, &tree, "p");
    assert!(b.w > 50.0 && b.x > 30.0, "{b:?}");
    assert!(close(x.w, 50.0) && close(x.h, 30.0) && x.x > b.x + b.w, "{x:?} {b:?}");
    assert!(p.h >= 30.0);
    assert_eq!(tree.get(tree.box_of(doc.get_element_by_id("b").unwrap()).unwrap()).kind, BoxKind::Inline);
}

#[test]
fn center_alignment_and_display_none() {
    let html = "<style>body{margin:0;font-family:sans-serif;font-size:20px} #c{text-align:center;width:400px} #n{display:none}</style><body><div id=c>mid</div><div id=n>hidden</div>";
    let (doc, tree) = lay(html);
    let c = rect(&doc, &tree, "c");
    let text = doc.children(doc.get_element_by_id("c").unwrap())[0];
    let tb = tree.get(tree.box_of(text).unwrap());
    let r = tb.rect;
    assert!(close(r.x + r.w / 2.0, c.x + c.w / 2.0), "{r:?} in {c:?}");
    assert!(tree.bounding_rect(doc.get_element_by_id("n").unwrap()).is_none());
}

#[test]
fn fixture_pages_lay_out_without_error() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/pages");
    let rd = std::fs::read_dir(&dir).unwrap();
    let vp = Viewport { width: 1920.0, height: 1080.0, scale: 1.0 };
    let mut n = 0;
    for e in rd.flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "html") {
            continue;
        }
        let html = std::fs::read_to_string(&path).unwrap();
        let (doc, tree) = lay_with(&html, &dir, vp);
        let root = tree.root.map(|r| tree.get(r).rect).expect("a root box");
        assert_eq!(root.w, 1920.0, "{}", path.display());
        let body = doc.body().and_then(|b| tree.bounding_rect(b));
        assert!(body.is_some(), "{}", path.display());
        n += 1;
    }
    assert!(n > 20);
}

#[test]
fn empty_registry_and_missing_fonts_are_fine() {
    let (reg, missing) = load_font_registry(&[], Path::new("."), Path::new("."));
    assert!(reg.faces().is_empty() && missing.is_empty());
    let _ = FontRegistry::default();
}

#[test]
fn img_size_comes_from_the_file_then_attributes_and_css() {
    let svg = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='60' height='30'><rect width='60' height='30'/></svg>";
    let html = format!(
        "<style>body{{margin:0}}img{{display:block}}</style><body><img id=a src=\"{svg}\"><img id=b src=\"{svg}\" width=120><img id=c src=\"{svg}\" style=\"height:15px\"><img id=d src=missing.png><img id=e src=\"{svg}\" width=30 height=30 style=\"width:120px;height:auto\">"
    );
    let doc = Document::parse(&html);
    let mut engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    engine.set_viewport(1000.0, 600.0);
    let styles = engine.resolve(&doc);
    let (fonts, _) = load_font_registry(engine.font_faces(), Path::new("."), Path::new("."));
    let mut layout = TaffyLayout::new();
    layout.set_images(ve_image::ImageCache::without_files());
    let tree = layout.layout(&doc, &styles, &fonts, VIEWPORT).unwrap();
    let size = |id: &str| {
        let r = rect(&doc, &tree, id);
        (r.w, r.h)
    };
    assert_eq!(size("a"), (60.0, 30.0));
    assert_eq!(size("b"), (120.0, 60.0));
    assert_eq!(size("c"), (30.0, 15.0));
    assert_eq!(size("d"), (0.0, 0.0));
    assert_eq!(size("e"), (120.0, 60.0));
}

#[test]
fn an_svg_is_sized_as_in_chrome() {
    // (container style, svg attributes, the size Chrome 159 gives it)
    let cases = [
        ("", "viewBox='0 0 40 20'", (500.0, 250.0)),
        ("", "viewBox='0 0 40 20' style='display:block'", (500.0, 250.0)),
        ("", "viewBox='0 0 40 20' style='height:60px'", (120.0, 60.0)),
        ("", "viewBox='0 0 40 20' style='width:60px'", (60.0, 30.0)),
        ("", "viewBox='0 0 40 20' style='max-width:60px'", (60.0, 30.0)),
        ("", "viewBox='0 0 40 20' style='max-height:60px'", (120.0, 60.0)),
        ("display:flex", "viewBox='0 0 40 20'", (500.0, 250.0)),
        ("display:flex", "viewBox='0 0 40 20' style='height:60px'", (120.0, 60.0)),
        ("display:flex;align-items:center", "viewBox='0 0 40 20'", (500.0, 250.0)),
        ("display:flex;flex-direction:column;align-items:flex-start", "viewBox='0 0 40 20'", (500.0, 250.0)),
        ("display:grid;grid-template-columns:1fr 1fr", "viewBox='0 0 40 20'", (250.0, 125.0)),
        ("position:absolute;height:300px", "viewBox='0 0 40 20' style='position:absolute'", (500.0, 250.0)),
        ("position:absolute;height:300px", "viewBox='0 0 40 20' style='position:absolute;height:60px'", (120.0, 60.0)),
        ("", "", (300.0, 150.0)),
        ("", "style='height:60px'", (300.0, 60.0)),
        ("", "viewBox='0 0 40 20' height=60", (120.0, 60.0)),
        ("", "viewBox='0 0 40 20' width=60", (60.0, 30.0)),
        ("", "viewBox='0 0 40 20' width='100%'", (500.0, 250.0)),
        ("", "viewBox='0 0 40 20' width=60 height=60 style='height:30px'", (60.0, 30.0)),
        ("", "viewBox='0 0 40 20' width=60 height=60 style='height:30px;width:auto'", (30.0, 30.0)),
        ("", "viewBox='0 0 10 10' width=60 height=30 style='width:90px;height:auto'", (90.0, 45.0)),
        ("", "width=60 height=30 style='width:90px;height:auto'", (90.0, 45.0)),
    ];
    let boxes: Vec<String> =
        cases.iter().enumerate().map(|(i, (style, svg, _))| format!("<div style='width:500px;{style}'><svg id=s{i} {svg}></svg></div>")).collect();
    let (doc, tree) = lay(&format!("<style>*{{margin:0;box-sizing:border-box}}</style><body>{}", boxes.concat()));
    for (i, (style, svg, want)) in cases.iter().enumerate() {
        let r = rect(&doc, &tree, &format!("s{i}"));
        assert!(close(r.w, want.0) && close(r.h, want.1), "<div style='{style}'><svg {svg}>: {}x{}, Chrome {want:?}", r.w, r.h);
    }
}

#[test]
fn ascii_text_breaks_where_chrome_breaks_it() {
    // (text, lines in a box 0 px wide in Chrome 159)
    let cases = [("+$3,200", 1), ("-$1,840", 1), ("a/b", 1), ("a-b", 2), ("a-1", 2), ("-1", 1), ("a?b", 2), ("a|b", 1), ("$(x)", 1), ("50%(a)", 2)];
    let html: String = cases.iter().enumerate().map(|(i, (text, _))| format!("<div id=t{i} style='width:0;line-height:20px'>{text}</div>")).collect();
    let (doc, tree) = lay(&html);
    for (i, (text, lines)) in cases.iter().enumerate() {
        assert_eq!(rect(&doc, &tree, &format!("t{i}")).h, 20.0 * *lines as f32, "{text}");
    }
}

#[test]
fn an_inline_box_takes_its_percentage_size_from_the_block_around_its_line() {
    let img = |id: &str, w: u32, h: u32, style: &str| {
        format!("<img id={id} style=\"{style}\" src=\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}'></svg>\">")
    };
    let boxed = |inner: String| format!("<div class=box>{inner}</div>");
    let html = [
        "<style>body{margin:0}.box{width:320px;height:220px}.auto{width:320px}span{display:inline-block;height:10px}</style><body>".to_string(),
        boxed(img("both", 120, 80, "width:100%;height:100%")),
        boxed(img("wide", 120, 80, "width:100%")),
        boxed(img("tall", 120, 80, "height:100%")),
        boxed(img("half", 120, 80, "width:50%;height:50%")),
        boxed(img("max", 640, 320, "max-width:100%")),
        boxed(img("maxblock", 640, 320, "max-width:100%;display:block")),
        boxed(img("maxheight", 320, 640, "max-height:100%;display:block")),
        boxed("<span id=span style=width:50%></span>".to_string()),
        format!("<div class=auto>{}</div>", img("indefinite", 120, 80, "width:100%;height:100%")),
    ]
    .concat();
    let doc = Document::parse(&html);
    let mut engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    engine.set_viewport(VIEWPORT.width, VIEWPORT.height);
    let styles = engine.resolve(&doc);
    let (fonts, _) = load_font_registry(engine.font_faces(), Path::new("."), Path::new("."));
    let mut layout = TaffyLayout::new();
    layout.set_images(ve_image::ImageCache::without_files());
    let tree = layout.layout(&doc, &styles, &fonts, VIEWPORT).unwrap();
    for (id, w, h) in [
        ("both", 320.0, 220.0),
        ("wide", 320.0, 213.33),
        ("tall", 330.0, 220.0),
        ("half", 160.0, 110.0),
        ("max", 320.0, 160.0),
        ("maxblock", 320.0, 160.0),
        ("maxheight", 110.0, 220.0),
        ("span", 160.0, 10.0),
        ("indefinite", 320.0, 213.33),
    ] {
        let r = rect(&doc, &tree, id);
        assert!(close(r.w, w) && close(r.h, h), "{id}: {}x{}, want {w}x{h}", r.w, r.h);
    }
}

#[test]
fn skipped_font_sources_are_reported_with_the_reason() {
    let dir = std::env::temp_dir().join(format!("ve-fonts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("bad.woff2"), b"wOF2 not really a font").unwrap();
    let src = |url: &str| ve_style::FontSource { url: url.into(), format: None };
    let face = |family: &str, urls: &[&str]| ve_style::FontFaceRule {
        family: family.into(),
        sources: urls.iter().map(|u| src(u)).collect(),
        weight_min: 400,
        weight_max: 400,
        italic: false,
        stretch: None,
    };
    let faces = [face("A", &["data:font/woff2;base64,AAAA", "https://x.test/a.woff2", "gone.ttf"]), face("B", &["bad.woff2"]), face("C", &[])];
    let (reg, missing) = load_font_registry(&faces, &dir, &dir);
    assert!(reg.faces().is_empty());
    assert_eq!(missing.len(), 3);
    assert!(
        missing[0].starts_with("A: ") && missing[0].contains("too short") && missing[0].contains("remote urls") && missing[0].contains("gone.ttf"),
        "{}",
        missing[0]
    );
    assert!(missing[1].contains("woff2 decode failed"), "{}", missing[1]);
    assert!(missing[2].contains("no src"), "{}", missing[2]);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn calc_page(style: &str) -> (Document, LayoutTree) {
    lay(&format!("<style>html,body{{margin:0}}#p{{width:400px;height:300px;position:relative}}{style}</style><div id=p><div id=c></div></div>"))
}

#[test]
fn calc_with_percent_and_px_resolves_against_the_parent() {
    let (doc, tree) = calc_page("#c{width:calc(100% - 40px);height:calc(50% + 10px)}");
    let r = rect(&doc, &tree, "c");
    assert_eq!((r.w, r.h), (360.0, 160.0));
}

#[test]
fn calc_in_padding_margin_inset_gap_and_max_width() {
    let (doc, tree) = calc_page("#c{margin-left:calc(10% + 5px);width:calc(50% - 5px);height:20px}");
    let r = rect(&doc, &tree, "c");
    assert_eq!((r.x, r.w), (45.0, 195.0));
    let (doc, tree) = calc_page("#c{position:absolute;left:calc(50% + 10px);top:calc(100% - 30px);width:10px;height:10px}");
    let r = rect(&doc, &tree, "c");
    assert_eq!((r.x, r.y), (210.0, 270.0));
    let (doc, tree) = calc_page("#p{padding:calc(10% + 2px)}#c{height:10px}");
    let r = rect(&doc, &tree, "c");
    assert_eq!((r.x, r.y, r.w), (102.0, 102.0, 400.0));
    let (doc, tree) = calc_page("#c{max-width:calc(100% - 100px);height:10px;width:900px}");
    assert_eq!(rect(&doc, &tree, "c").w, 300.0);
}

#[test]
fn calc_with_percent_on_an_inline_block_resolves_against_the_parent() {
    let (doc, tree) = calc_page("#c{display:inline-block;width:calc(100% - 10px);height:5px}");
    assert_eq!(rect(&doc, &tree, "c").w, 390.0);
    let (doc, tree) = calc_page("#c{display:inline-block;width:10px;height:5px;margin-left:10%;padding-left:calc(10% + 5px)}");
    let r = rect(&doc, &tree, "c");
    assert_eq!((r.x, r.w), (40.0, 55.0));
}

#[test]
fn calc_against_a_height_that_insets_give() {
    let page = |style: &str| {
        lay(&format!("<style>html,body{{margin:0}}#p{{position:absolute;inset:0}}#c{{width:10px;{style}}}</style><div id=p><div id=c></div></div>"))
    };
    let (doc, tree) = page("position:absolute;top:calc(50% + 54px);height:10px");
    assert_eq!(rect(&doc, &tree, "c").y, 354.0);
    let (doc, tree) = page("height:calc(50% + 10px)");
    assert_eq!(rect(&doc, &tree, "c").h, 310.0);
    let (doc, tree) = lay(
        "<style>html,body{margin:0}#p{position:relative;width:400px;padding:20px}#f{height:100px}#c{position:absolute;top:calc(100% - 10px);width:10px;height:10px}</style><div id=p><div id=f></div><div id=c></div></div>",
    );
    assert_eq!(rect(&doc, &tree, "c").y, 130.0);
}

#[test]
fn calc_resolves_against_the_size_css_gives_the_containing_block() {
    let size = |style: &str| {
        let (doc, tree) = lay(&format!(
            "<style>html,body{{margin:0}}#p{{position:relative;width:400px;height:300px}}#c{{height:calc(100% - 20px)}}{style}</style><div id=p><div id=q><div id=c></div></div></div>"
        ));
        let r = rect(&doc, &tree, "c");
        (r.w, r.h)
    };
    assert_eq!(size("#q{position:absolute;inset:0}").1, 280.0, "a box sized by its insets");
    assert_eq!(
        size("#q{position:absolute;inset:10px;padding:30px}#c{position:absolute;width:calc(100% - 20px)}"),
        (360.0, 260.0),
        "the padding box, for an absolute child"
    );
    assert_eq!(size("#p{display:flex}#q{flex:1}").1, 280.0, "a stretched flex item");
    assert_eq!(size("#p{display:flex;flex-direction:column}#q{flex:1}").1, 280.0, "a grown flex item");
    assert_eq!(size("#p{display:grid;grid-template-columns:100px 300px}#q{grid-column:2}#c{width:calc(100% - 20px)}"), (280.0, 280.0), "a grid cell");
    assert_eq!(
        size(
            "#p{display:grid;grid-template-columns:100px 300px}#q{display:grid;grid-column:2;grid-template-columns:200px 100px}#c{grid-column:1;width:calc(100% - 20px)}"
        ),
        (180.0, 280.0),
        "a cell, not its grid"
    );
    assert_eq!(size("#p{height:auto}").1, 0.0, "an auto height, where the percentage is auto too");
}

#[test]
fn display_contents_drops_its_own_box_and_keeps_its_children() {
    let (doc, tree) = lay(
        "<style>html,body{margin:0}#p{display:grid;grid-template-columns:100px 300px;height:50px}#q{display:contents;padding:9px}</style><div id=p><div id=q><div id=a></div><div id=b></div></div></div>",
    );
    let (a, b) = (rect(&doc, &tree, "a"), rect(&doc, &tree, "b"));
    assert_eq!((a.x, a.y, a.w, a.h), (0.0, 0.0, 100.0, 50.0));
    assert_eq!((b.x, b.y, b.w, b.h), (100.0, 0.0, 300.0, 50.0));
    assert!(tree.bounding_rect(doc.get_element_by_id("q").unwrap()).is_none());
}

#[test]
fn calc_nested_in_two_levels_settles() {
    let (doc, tree) =
        lay("<style>html,body{margin:0}#a{width:calc(100% - 100px)}#b{width:calc(100% - 50px);height:5px}</style><div id=a><div id=b></div></div>");
    assert_eq!(rect(&doc, &tree, "b").w, 1000.0 - 100.0 - 50.0);
}

#[test]
fn bad_grid_and_align_values_are_recorded() {
    let _ = ve_dom::diag::take_problems();
    let _ = lay("<style>#g{display:grid;grid-template-columns:repeat(banana);align-items:wobble}</style><div id=g><i></i></div>");
    let problems = ve_dom::diag::take_problems();
    assert!(problems.iter().any(|p| p.contains("grid-template-columns") && p.contains("banana")), "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("align-items") && p.contains("wobble")), "{problems:?}");
}

fn font_problems(html: &str) -> Vec<String> {
    let _ = ve_dom::diag::take_problems();
    let _ = lay(html);
    ve_dom::diag::take_problems()
}

#[test]
fn generic_families_use_the_pinned_fonts_and_raise_no_problem() {
    assert_eq!(
        crate::fonts::pin_generics(&["Inter".to_string(), "system-ui".into(), "sans-serif".into(), "monospace".into()]),
        "\"Inter\", system-ui, \"VE Sans\", \"VE Mono\""
    );
    for stack in ["sans-serif", "serif", "ui-monospace"] {
        let p = font_problems(&format!("<p style='font-family:{stack}'>Hello</p>"));
        assert!(p.is_empty(), "{stack}: {p:?}");
    }
}

#[test]
fn a_letter_no_font_has_is_one_warning_that_names_it() {
    let said = font_problems("<p style='font-family:monospace'>two \u{378}\u{378} boxes</p><p style='font-family:monospace'>\u{378}</p>");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("warning: ") && said[0].contains("U+0378"), "{said:?}");
}

#[test]
fn characters_that_draw_nothing_are_not_missing_letters() {
    let said = font_problems("<p style='font-family:monospace'>a\u{200b}b\u{ad}c\u{a0}d\u{2009}e\u{fe0f}<br>f\u{200d}g</p><pre>x\n\ty</pre>");
    assert!(said.is_empty(), "{said:?}");
}

#[test]
fn generic_text_is_the_same_bytes_on_every_machine() {
    let (doc, tree) = lay("<p id=a style='font-family:sans-serif'>Hello</p>");
    let run = &tree.get(tree.box_of(doc.children(doc.get_element_by_id("a").unwrap())[0]).unwrap()).text.as_ref().unwrap().runs[0];
    let bytes = tree.font_bytes(run.font).unwrap();
    let pinned = crate::fonts::BUNDLED[0].sfnt();
    assert_eq!(**bytes, pinned);
}

#[test]
fn system_ui_is_the_system_ui_font_of_the_machine_with_a_warning() {
    let has_one = parley::FontContext::new().collection.generic_families(parley::GenericFamily::SystemUi).next().is_some();
    let p = font_problems("<p style='font-family:system-ui'>Hello</p>");
    assert!(p.len() == 1 && p[0].starts_with("warning: ") == has_one, "{p:?}");
    let p = font_problems("<p style='font-family:-apple-system, BlinkMacSystemFont, sans-serif'>Hello</p>");
    assert_eq!(p.len(), usize::from(has_one), "{p:?}");
    if has_one {
        let (doc, tree) = lay("<p id=a style='font-family:system-ui'>Hello</p>");
        let run = &runs_of(&doc, &tree, "a")[0];
        assert!(crate::fonts::BUNDLED.iter().all(|b| **tree.font_bytes(run.font).unwrap() != b.sfnt()));
    }
}

fn anybody_run(face_weight: &str, weight: u16) -> crate::GlyphRun {
    let base = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/pages/text"));
    let html = format!("<style>@font-face{{font-family:A;src:url(Anybody.woff2);font-weight:{face_weight}}}p{{font:{weight} 40px A}}</style><p id=a>Wave</p>");
    let (doc, tree) = lay_with(&html, base, VIEWPORT);
    runs_of(&doc, &tree, "a").remove(0)
}

#[test]
fn a_variable_face_takes_the_weight_clamped_to_its_range_and_is_emboldened_below_600_as_in_blink() {
    let regular = anybody_run("400", 400);
    let asked_bold = anybody_run("400", 700);
    assert_eq!(asked_bold.normalized_coords, regular.normalized_coords);
    assert!(asked_bold.embolden > 0.0 && regular.embolden == 0.0);
    let ranged = anybody_run("100 900", 700);
    assert_ne!(ranged.normalized_coords, regular.normalized_coords);
    assert_eq!(ranged.embolden, 0.0);
    let (light, light_asked_600) = (anybody_run("100 500", 500), anybody_run("100 500", 600));
    assert_eq!(light_asked_600.normalized_coords, light.normalized_coords);
    assert!(light_asked_600.embolden > 0.0);
}

#[test]
fn font_variation_settings_apply_after_font_weight() {
    let coords = |p: &str| {
        let base = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/pages/text"));
        let html = format!("<style>@font-face{{font-family:A;src:url(Anybody.woff2);font-weight:100 900}}p{{font:400 40px A;{p}}}</style><p id=a>Wave</p>");
        let (doc, tree) = lay_with(&html, base, VIEWPORT);
        runs_of(&doc, &tree, "a").remove(0).normalized_coords
    };
    let bold = coords("font-weight:700");
    assert_ne!(bold, coords(""));
    assert_eq!(coords("font-weight:300;font-variation-settings:'wght' 700"), bold, "the setting wins over font-weight");
    assert_eq!(coords("font-variation-settings:'wght' 700, 'XXXX' 3"), bold, "an axis the font lacks is ignored");
}

fn stretch_face(stretch: &str) -> Vec<u8> {
    let base = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/pages/text"));
    let html = format!(
        "<style>@font-face{{font-family:A;src:url(Archivo.woff2);font-stretch:100%}}@font-face{{font-family:A;src:url(Anybody.woff2);font-stretch:125%}}\
         p{{font:400 40px A;font-stretch:{stretch}}}</style><p id=a>Wave</p>"
    );
    let (doc, tree) = lay_with(&html, base, VIEWPORT);
    let run = runs_of(&doc, &tree, "a").remove(0);
    tree.font_bytes(run.font).unwrap().to_vec()
}

#[test]
fn font_stretch_picks_the_face_its_font_face_rule_declares() {
    let base = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/pages/text"));
    let anybody = crate::fonts::decode_sfnt(std::fs::read(base.join("Anybody.woff2")).unwrap()).unwrap();
    let archivo = crate::fonts::decode_sfnt(std::fs::read(base.join("Archivo.woff2")).unwrap()).unwrap();
    for (stretch, want, name) in [
        ("normal", &archivo, "Archivo"),
        ("125%", &anybody, "Anybody"),
        ("expanded", &anybody, "Anybody"),
        ("112.5%", &anybody, "Anybody"),
        ("condensed", &archivo, "Archivo"),
    ] {
        assert!(stretch_face(stretch) == **want, "font-stretch {stretch} draws {name}");
    }
}

#[test]
fn the_wdth_axis_takes_font_stretch_clamped_to_the_face_range_as_in_blink() {
    let sf = Path::new("/System/Library/Fonts/SFNS.ttf");
    if !sf.is_file() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("ve-layout-wdth-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(sf, dir.join("sf.ttf")).unwrap();
    let wdth = |face: &str, stretch: &str| {
        let html = format!("<style>@font-face{{font-family:S;src:url(sf.ttf);{face}}}p{{font:400 40px S;font-stretch:{stretch}}}</style><p id=a>Wave</p>");
        let (doc, tree) = lay_with(&html, &dir, VIEWPORT);
        runs_of(&doc, &tree, "a").remove(0).normalized_coords
    };
    assert_ne!(wdth("", "125%"), wdth("", "100%"), "no range: the axis takes the request");
    assert_eq!(wdth("", "expanded"), wdth("", "125%"));
    assert_eq!(wdth("font-stretch:75% 110%", "125%"), wdth("", "110%"), "clamped to the range");
    assert_eq!(wdth("font-stretch:100%", "60%"), wdth("", "100%"), "a single value pins the axis");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_opsz_axis_follows_the_font_size_as_in_blink() {
    if parley::FontContext::new().collection.generic_families(parley::GenericFamily::SystemUi).next().is_none() {
        return;
    }
    let coords = |size: u16| {
        let (doc, tree) = lay(&format!("<p id=a style='font:400 {size}px system-ui'>Wave</p>"));
        runs_of(&doc, &tree, "a").remove(0).normalized_coords
    };
    let (small, large) = (coords(14), coords(60));
    assert!(small.is_empty() || small != large, "{small:?}");
}

#[test]
fn an_unknown_family_alone_is_fatal_and_a_system_family_only_warns() {
    let p = font_problems("<p style='font-family:\"No Such Face 9\"'>Hello</p>");
    assert!(p.iter().any(|m| m.contains("No Such Face 9") && !m.starts_with("warning:")), "{p:?}");
    let p = font_problems("<p style='font-family:\"No Such Face 9\", serif'>Hello</p>");
    assert!(p.is_empty(), "{p:?}");
    // Arial or DejaVu Sans, whichever this machine has.
    let name = ["Arial", "Helvetica", "DejaVu Sans", "Times New Roman"].into_iter().find(|n| {
        let mut cx = parley::FontContext::new();
        cx.collection.family_id(n).is_some()
    });
    if let Some(name) = name {
        let p = font_problems(&format!("<p style='font-family:\"{name}\"'>Hello</p>"));
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].starts_with("warning: "), "{p:?}");
    }
}

#[test]
fn flex_order_reorders_items() {
    let (doc, tree) = lay(
        "<style>body{margin:0} .r{display:flex} .r div{width:100px;height:10px} #a{order:2} #b{order:1}</style><body><div class=r><div id=a></div><div id=b></div><div id=c></div></div>",
    );
    let (a, b, c) = (rect(&doc, &tree, "a"), rect(&doc, &tree, "b"), rect(&doc, &tree, "c"));
    assert!(close(c.x, 0.0) && close(b.x, 100.0) && close(a.x, 200.0), "{a:?} {b:?} {c:?}");
}

#[test]
fn calc_mixing_percent_and_px_resolves_against_the_container() {
    let (doc, tree) = lay(
        "<style>body{margin:0} #p{width:400px;height:100px} #c{width:calc(50% - 4px);height:10px;margin-left:calc(25% + 10px)}</style><body><div id=p><div id=c></div></div>",
    );
    let c = rect(&doc, &tree, "c");
    assert!(close(c.w, 196.0) && close(c.x, 110.0), "{c:?}");
}

#[test]
fn grid_lines_and_spans_place_items() {
    let (doc, tree) = lay(
        "<style>body{margin:0} .g{display:grid;grid-template-columns:100px 100px 100px;grid-auto-rows:20px} #a{grid-column:2 / span 2;grid-row:2}</style><body><div class=g><div id=a></div></div>",
    );
    let a = rect(&doc, &tree, "a");
    assert!(close(a.x, 100.0) && close(a.w, 200.0) && close(a.y, 20.0), "{a:?}");
}

#[test]
fn intrinsic_size_keywords_taffy_cannot_measure_are_recorded_as_unsupported() {
    let _ = ve_dom::diag::take();
    let _ =
        lay("<style>#a{min-width:fit-content;min-height:max-content} #b{width:min-content;height:max-content}</style><body><div id=a>x</div><div id=b>x</div>");
    let found: Vec<_> = ve_dom::diag::take().into_iter().map(|u| u.property).collect();
    assert_eq!(found, ["min-width", "min-height"]);
}

fn lay_video(html: &str) -> (Document, LayoutTree) {
    let mut doc = Document::parse(html);
    for n in doc.descendants(doc.root()) {
        if doc.tag(n) == Some("video") {
            doc.set_intrinsic_size(n, (320.0, 180.0));
        }
    }
    let engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    let styles = engine.resolve(&doc);
    let (fonts, _) = load_font_registry(engine.font_faces(), Path::new("."), Path::new("."));
    let tree = TaffyLayout::new().layout(&doc, &styles, &fonts, VIEWPORT).unwrap();
    (doc, tree)
}

#[test]
fn a_video_takes_the_stream_size_and_keeps_its_ratio_when_one_side_is_set() {
    let (doc, tree) = lay_video(
        "<style>body{margin:0} video{display:block}</style><body><video id=a></video><video id=b style='width:640px'></video><video id=c height=90></video><video id=d width=100 height=100></video>",
    );
    let size = |id| {
        let r = rect(&doc, &tree, id);
        (r.w, r.h)
    };
    assert_eq!(size("a"), (320.0, 180.0));
    assert_eq!(size("b"), (640.0, 360.0));
    assert_eq!(size("c"), (160.0, 90.0));
    assert_eq!(size("d"), (100.0, 100.0));
}

fn runs_of(doc: &Document, tree: &LayoutTree, id: &str) -> Vec<crate::GlyphRun> {
    let n = doc.get_element_by_id(id).unwrap();
    doc.children(n).iter().filter_map(|c| tree.box_of(*c)).filter_map(|b| tree.get(b).text.clone()).flat_map(|t| t.runs).collect()
}

#[test]
fn generic_families_get_the_line_boxes_chrome_gives_helvetica_times_and_menlo_on_macos() {
    // Line height and first baseline measured in Chrome frames. At 16px sans-serif and 17px serif an ascent of 1.15 em rounded once is 1px off.
    let (doc, tree) = lay(
        "<style>body{margin:0} p{margin:0;position:absolute;top:0;left:0}</style><p id=s style='font:90px sans-serif'>H<br>H</p><p id=m style='font:50px monospace'>H<br>H</p><p id=t style='font:64px serif'>H<br>H</p><p id=s16 style='font:16px sans-serif'>H<br>H</p><p id=t17 style='font:17px serif'>H<br>H</p>",
    );
    for (id, line, baseline) in [("s", 104.0, 83.0), ("m", 58.0, 46.0), ("t", 74.0, 58.0), ("s16", 18.0, 14.0), ("t17", 20.0, 16.0)] {
        assert_eq!(rect(&doc, &tree, id).h, 2.0 * line, "#{id}");
        assert_eq!(runs_of(&doc, &tree, id)[0].glyphs[0].y, baseline, "#{id}");
    }
}

#[test]
fn a_line_height_is_a_whole_number_of_64ths_of_a_pixel_as_in_blink() {
    // Chrome frame: 45px sans-serif at line-height 1.3 puts the baselines at 45 and 104. In f32, 1.3 * 45 is just under 58.5.
    let (doc, tree) = lay("<style>body{margin:0} p{margin:0;position:absolute;top:0;left:0}</style><p id=a style='font:45px/1.3 sans-serif'>H<br>H</p>");
    let ys: Vec<f32> = runs_of(&doc, &tree, "a").iter().map(|r| r.glyphs[0].y).collect();
    assert_eq!(ys, [45.0, 104.0]);
}

#[test]
fn the_family_name_is_the_only_name_left() {
    let sfnt = crate::fonts::with_family_name(crate::fonts::to_sfnt(crate::fonts::BUNDLED[0].data.to_vec()).unwrap(), "Helvetica").unwrap();
    let font = skrifa::FontRef::new(&sfnt).unwrap();
    let family: Vec<String> = skrifa::MetadataProvider::localized_strings(&font, skrifa::string::StringId::FAMILY_NAME).map(|s| s.to_string()).collect();
    assert_eq!(family, ["Helvetica"]);
    assert_eq!(skrifa::MetadataProvider::localized_strings(&font, skrifa::string::StringId::FULL_NAME).count(), 0);
    assert!(crate::fonts::with_family_name(vec![0; 12], "Helvetica").is_none());
}

#[test]
fn line_metrics_are_written_into_hhea_and_os2() {
    let sfnt = crate::fonts::with_line_metrics(crate::fonts::to_sfnt(crate::fonts::BUNDLED[0].data.to_vec()).unwrap(), 0.5, 0.25).unwrap();
    let font = skrifa::FontRef::new(&sfnt).unwrap();
    let m = skrifa::MetadataProvider::metrics(&font, skrifa::instance::Size::unscaled(), skrifa::instance::LocationRef::default());
    assert_eq!((m.ascent, m.descent, m.leading), (1024.0, -512.0, 0.0));
    assert!(crate::fonts::with_line_metrics(vec![0; 12], 0.5, 0.25).is_none());
}

#[test]
fn glyphs_sit_on_whole_device_pixels_vertically_and_quarter_pixels_horizontally() {
    let html = "<style>body{margin:0} p{margin:0;position:absolute;top:10.3px;left:10.1px;font:20px sans-serif}</style><p id=a>Hi there</p>";
    for scale in [1.0, 0.25] {
        let (doc, tree) = lay_with(html, Path::new("."), Viewport { scale, ..VIEWPORT });
        for g in runs_of(&doc, &tree, "a").iter().flat_map(|r| r.glyphs.clone()) {
            assert_eq!((g.y * scale).fract(), 0.0, "{g:?} at {scale}");
            assert_eq!((g.x * scale * 4.0).fract(), 0.0, "{g:?} at {scale}");
        }
    }
}

#[test]
fn a_face_without_italic_or_bold_is_slanted_and_emboldened_as_skia_does() {
    let (doc, tree) = lay("<p id=a style='font:italic 20px sans-serif'>Hi</p><p id=b style='font:20px sans-serif'>Hi</p>");
    let skew = runs_of(&doc, &tree, "a")[0].skew;
    assert!((skew - 14f32.to_radians().tan()).abs() < 1e-6, "{skew}");
    assert_eq!(runs_of(&doc, &tree, "b")[0].skew, 0.0);
    assert_eq!(crate::outline::synthesis(None, true, 36.0), (0.0, 36.0 / 32.0 / 2.0));
    assert_eq!(crate::outline::synthesis(None, true, 9.0).1, 9.0 / 24.0 / 2.0);
    assert_eq!(crate::outline::synthesis(None, false, 9.0).1, 0.0);
}

fn path_bounds(path: &[crate::outline::PathEl]) -> [f32; 4] {
    use crate::outline::PathEl as E;
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for el in path {
        let pts: Vec<[f32; 2]> = match *el {
            E::MoveTo(p) | E::LineTo(p) => vec![p],
            E::QuadTo(a, p) => vec![a, p],
            E::CurveTo(a, c, p) => vec![a, c, p],
            E::Close => vec![],
        };
        for p in pts {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
    }
    b
}

#[test]
fn smoothing_widens_a_stem_on_both_sides_and_raises_only_its_top() {
    use crate::outline::{GlyphStyle, glyph_path};
    let sfnt = crate::fonts::BUNDLED[0].sfnt();
    let font = skrifa::FontRef::new(&sfnt).unwrap();
    let l = skrifa::MetadataProvider::charmap(&font).map('l').unwrap().to_u32();
    let plain = path_bounds(&glyph_path(&sfnt, 0, l, GlyphStyle { size: 100.0, ..Default::default() }).unwrap());
    let d = crate::outline::smoothing_dilation(100.0);
    assert_eq!(d, 0.3);
    let smooth = path_bounds(&glyph_path(&sfnt, 0, l, GlyphStyle { size: 100.0, dilate: d, lift: d, ..Default::default() }).unwrap());
    let moved = [smooth[0] - plain[0], smooth[1] - plain[1], smooth[2] - plain[2], smooth[3] - plain[3]];
    for (got, want) in moved.into_iter().zip([-d, -2.0 * d, d, 0.0]) {
        assert!((got - want).abs() < 1e-3, "{moved:?}");
    }
    let skewed = path_bounds(&glyph_path(&sfnt, 0, l, GlyphStyle { size: 100.0, skew: 0.25, ..Default::default() }).unwrap());
    assert!((skewed[2] - plain[2] - 0.25 * -plain[1]).abs() < 1e-3, "{skewed:?} {plain:?}");
    assert_eq!(crate::outline::smoothing_dilation(10.0), 0.057);
}

#[test]
fn serif_text_is_as_wide_as_times() {
    // Times Roman advances, per 2048 em, of "Hamb 0123" at 50px: 234.69px.
    let (doc, tree) = lay("<style>body{margin:0} span{font:50px serif;display:inline-block}</style><span id=a>Hamb 0123</span>");
    let w = rect(&doc, &tree, "a").w;
    assert!((w - 234.69).abs() < 0.05, "{w}");
}

/// The styles of `html` with `css` set inline on each element of `ids`; the nodes are those of a parse of the same text.
fn styles_with(html: &str, ids: &[(&str, &str, &str)]) -> ve_style::typed::StyleMap {
    let mut doc = Document::parse(html);
    for (id, name, value) in ids {
        let node = doc.get_element_by_id(id).unwrap();
        inline::set_property(&mut doc, node, name, value);
    }
    StyleEngine::new(collect_style_sources(&doc, Path::new("."))).resolve(&doc)
}

/// The boxes of `tree` as text, without font blob ids: each engine numbers its blobs itself.
fn boxes_text(tree: &LayoutTree) -> String {
    let text = format!("{:?}", tree.boxes);
    text.split("blob_id: ").enumerate().map(|(i, part)| if i == 0 { part } else { part.trim_start_matches(|c: char| c.is_ascii_digit()) }).collect()
}

#[test]
fn restyled_layout_equals_a_fresh_one() {
    let html = "<style>body{margin:0} .f{position:absolute;inset:0;display:grid} .r{display:flex;font:20px serif;letter-spacing:2px} .r b{display:inline-block} \
        .w{position:absolute;top:0;display:flex;font:30px serif} .w i{display:block;height:1em;overflow:hidden}</style>\
        <div class=f><div class=r><b>A</b><b>B</b><b>C</b></div><div class=r><b>D</b><b>E</b></div></div>\
        <div class=w id=w><i id=s1>X Y</i><i id=s2>Z</i></div>";
    let doc = Document::parse(html);
    let fonts = FontRegistry::default();
    let w = doc.get_element_by_id("w").unwrap();
    let s1 = doc.get_element_by_id("s1").unwrap();
    let mut kept = TaffyLayout::new();
    let base = styles_with(html, &[]);
    kept.layout_changed(&doc, &base, &fonts, VIEWPORT, &[]).unwrap();
    let steps: [&[(&str, &str, &str)]; 3] =
        [&[("w", "letter-spacing", "3px"), ("s1", "width", "40px")], &[("w", "letter-spacing", "5.5px"), ("s1", "width", "41.25px")], &[]];
    for set in steps {
        let styles = styles_with(html, set);
        let mut changed: Vec<(ve_dom::NodeId, String)> = Vec::new();
        for (id, name, _) in set {
            let node = doc.get_element_by_id(id).unwrap();
            changed.extend(doc.descendants(node).into_iter().chain([node]).map(|n| (n, name.to_string())));
        }
        let fresh = TaffyLayout::new().layout(&doc, &styles, &fonts, VIEWPORT).unwrap();
        let reused = kept.layout_changed(&doc, &styles, &fonts, VIEWPORT, &changed).unwrap();
        assert_eq!(boxes_text(&reused), boxes_text(&fresh), "{set:?}");
    }
    let moved =
        rect(&doc, &kept.layout_changed(&doc, &styles_with(html, &[("s1", "width", "40px")]), &fonts, VIEWPORT, &[(s1, "width".into())]).unwrap(), "s1");
    assert_eq!(moved.w, 40.0);
    let _ = w;
}

#[test]
fn min_and_max_content_widths_are_the_shrink_to_fit_widths() {
    let (doc, tree) = lay(
        "<style>body{margin:0;font:20px sans-serif} .w{width:100px} #max{width:max-content;padding:0 7px} #min{width:min-content;border:3px solid;box-sizing:border-box} \
         #floor{min-width:max-content;width:10px} #cap{max-width:min-content} span{display:inline-block}</style><body>\
         <div class=w><div id=max>aa bbb cccc</div><div id=min>aa bbb cccc</div><div id=floor>aa bbb</div><div id=cap>aa bbb</div></div>\
         <span id=line>aa bbb cccc</span><br><span id=word>cccc</span><br><span id=two>aa bbb</span><br><span id=bbb>bbb</span>",
    );
    let (line, word) = (rect(&doc, &tree, "line").w, rect(&doc, &tree, "word").w);
    assert!(line > 100.0, "the line is wider than its 100px parent: {line}");
    assert!(close(rect(&doc, &tree, "max").w, line + 14.0), "max-content plus padding");
    assert!(close(rect(&doc, &tree, "min").w, word + 6.0), "min-content: the longest word plus the border");
    assert!(close(rect(&doc, &tree, "floor").w, rect(&doc, &tree, "two").w), "min-width: max-content wins over width");
    assert!(close(rect(&doc, &tree, "cap").w, rect(&doc, &tree, "bbb").w), "max-width: min-content caps the block");
}

#[test]
fn a_font_file_loads_from_inside_the_root_and_not_from_outside() {
    let top = std::env::temp_dir().join(format!("ve-font-root-{}", std::process::id()));
    let (root, page) = (top.join("repo"), top.join("repo/films/a"));
    std::fs::create_dir_all(&page).unwrap();
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::write(root.join("assets/f.ttf"), crate::fonts::BUNDLED[0].data).unwrap();
    std::fs::write(top.join("outside.ttf"), crate::fonts::BUNDLED[0].data).unwrap();
    let face = |url: &str| ve_style::FontFaceRule {
        family: "F".into(),
        sources: vec![ve_style::FontSource { url: url.into(), format: None }],
        weight_min: 400,
        weight_max: 400,
        italic: false,
        stretch: None,
    };
    let (reg, missing) = load_font_registry(&[face("../../assets/f.ttf")], &page, &root);
    assert_eq!((reg.faces().len(), missing.len()), (1, 0), "{missing:?}");
    let (reg, missing) = load_font_registry(&[face("../../../outside.ttf")], &page, &root);
    assert!(reg.faces().is_empty() && missing[0].contains("outside"), "{missing:?}");
    let (reg, _) = load_font_registry(&[face("../../assets/f.ttf")], &page, &page);
    assert!(reg.faces().is_empty(), "with the page folder as root, the repo font is outside");
    std::fs::copy(root.join("assets/f.ttf"), page.join("f.ttf")).unwrap();
    let (reg, _) = load_font_registry(&[face("f.ttf")], &page, &top.join("elsewhere"));
    assert_eq!(reg.faces().len(), 1, "a font in the page folder loads whatever the root");
    let inline = format!("data:font/ttf;base64,{}", ve_image::data_url::encode_base64(crate::fonts::BUNDLED[0].data));
    let (reg, missing) = load_font_registry(&[face(&inline)], &top.join("elsewhere"), &top.join("elsewhere"));
    assert_eq!((reg.faces().len(), missing.len()), (1, 0), "a data: url font loads anywhere: {missing:?}");
    std::fs::remove_dir_all(&top).unwrap();
}

#[test]
fn an_absolute_box_is_placed_against_its_css_containing_block() {
    let (doc, tree) = lay("<style>body{margin:8px} #wrap{margin:30px;padding:5px} #a{position:absolute;left:100px;top:50px;width:10px;height:10px} \
         #b{position:absolute;right:0;bottom:0;width:10px;height:10px} #rel{position:relative;margin:40px;border:3px solid} #c{position:absolute;left:10px;top:10px;width:5px;height:5px} \
         #inner{margin:20px} #d{position:absolute;left:1px;top:2px;width:5px;height:5px} #s{position:absolute;width:5px;height:5px}</style>\
         <body><div id=wrap><div id=a></div><div id=b></div><span id=s></span></div><div id=rel><div id=c></div><div id=inner><div id=d></div></div></div>");
    let r = |id| rect(&doc, &tree, id);
    assert_eq!((r("a").x, r("a").y), (100.0, 50.0), "no positioned ancestor: the viewport");
    assert_eq!((r("b").x, r("b").y), (990.0, 590.0), "right and bottom against the viewport");
    let rel = r("rel");
    assert_eq!((r("c").x, r("c").y), (rel.x + 3.0 + 10.0, rel.y + 3.0 + 10.0), "the positioned parent's padding box");
    assert_eq!((r("d").x, r("d").y), (rel.x + 3.0 + 1.0, rel.y + 3.0 + 2.0), "the positioned grandparent, not the static parent");
    let wrap = r("wrap");
    assert_eq!((r("s").x, r("s").y), (wrap.x + 5.0, wrap.y + 5.0), "auto insets keep the static position");
}

#[test]
fn an_absolute_box_in_an_inline_block_is_placed_against_its_css_containing_block() {
    let (doc, tree) = lay(
        "<style>body{margin:0} .p{position:absolute;width:5px;height:5px} .ib{display:inline-block;margin-left:20px} #rel{position:relative;margin:40px}</style>\
         <body><div id=rel><span class=ib>one<b class=p id=a style='left:100px;top:10px'></b><span style='display:inline-flex'><b class=p id=n style='right:0;bottom:0'></b>two</span></span>\
         <span class=ib id=held style='position:relative'>x<b class=p id=h style='left:3px;top:4px'></b></span><span class=ib id=still>y<b class=p id=s></b></span>\
         <span class=ib><b id=f style='position:fixed;left:7px;top:8px'>z</b></span></div>",
    );
    let at = |id| (rect(&doc, &tree, id).x, rect(&doc, &tree, id).y);
    let rel = rect(&doc, &tree, "rel");
    assert_eq!(at("a"), (rel.x + 100.0, rel.y + 10.0), "the positioned ancestor of the inline-block");
    assert_eq!(at("n"), (rel.x + rel.w - 5.0, rel.y + rel.h - 5.0), "from two inline boxes deep");
    assert_eq!(at("h"), (at("held").0 + 3.0, at("held").1 + 4.0), "a positioned inline-block holds its own");
    assert!(at("s").0 >= at("still").0 && at("s").1 >= at("still").1, "auto insets keep the static position");
    assert_eq!(at("f"), (7.0, 8.0), "fixed: the viewport");
}

#[test]
fn an_inline_box_sits_on_the_baseline_of_what_it_holds() {
    let text_top = |inner: &str| {
        let (doc, tree) = lay(&format!(
            "<style>body{{margin:0;font:20px/24px sans-serif}} b{{display:block;width:10px;height:10px}}</style><body><div><span id=m style='display:inline-block'>m</span>{inner}</div>"
        ));
        rect(&doc, &tree, "m").y
    };
    assert_eq!(text_top("<span style='display:inline-block'>a</span>"), 0.0, "text on text");
    assert_eq!(text_top("<span style='display:inline-flex;height:60px;align-items:center'>a</span>"), 18.0, "the text in the middle of a flex row");
    assert_eq!(text_top("<span style='display:inline-flex;flex-direction:column'><i>a</i><i>b</i></span>"), 0.0, "the first line of a flex column");
    assert_eq!(text_top("<span style='display:inline-block'>a<br>b</span>"), 24.0, "the last line of a block");
    assert_eq!(
        text_top("<span style='display:inline-block'><div style='position:relative;top:30px'>a</div></span>"),
        0.0,
        "a relative offset does not move the baseline"
    );
}

#[test]
fn an_inline_box_is_the_font_content_area_not_the_line_box() {
    let (doc, tree) = lay("<html><body style='margin:0'><div style='font:100px/300px monospace'><span id=s>ab</span></div></body></html>");
    let r = rect(&doc, &tree, "s");
    assert!(r.h > 100.0 && r.h < 140.0, "the content area of a 100px font, not the 300px line: {r:?}");
    assert!(r.y > 80.0 && r.y + r.h < 220.0, "centred in the line by the half-leading: {r:?}");
}

#[test]
fn an_ellipsis_cuts_the_line_and_is_its_own_text_box() {
    let (doc, tree) = lay(
        "<style>body{margin:0;font:20px monospace}#a,#b{width:100px;white-space:nowrap;text-overflow:ellipsis}#a{overflow:hidden}</style><body><div id=a>abcdefghijklmnopqrstuvwxyz</div><div id=b>abcdefghijklmnopqrstuvwxyz</div>",
    );
    let glyphs = |id: &str| {
        let node = doc.get_element_by_id(id).unwrap();
        let block = tree.boxes.iter().position(|b| b.node == node && b.text.is_none()).unwrap();
        tree.boxes[block]
            .children
            .iter()
            .filter_map(|c| tree.boxes[c.0 as usize].text.as_ref())
            .map(|t| (t.runs.iter().map(|r| r.glyphs.len()).sum::<usize>(), t.line_rects[0].x + t.line_rects[0].w))
            .collect::<Vec<_>>()
    };
    let cut = glyphs("a");
    assert_eq!(cut.len(), 2, "the text and the dots: {cut:?}");
    let right = cut.iter().fold(0.0f32, |m, (_, r)| m.max(*r));
    assert!(cut.iter().any(|(n, _)| *n == 1) && right <= 100.01 && right > 80.0, "{cut:?}");
    assert_eq!(glyphs("b").iter().map(|(n, _)| *n).collect::<Vec<_>>(), [26], "a visible overflow is not cut");
}

#[test]
fn the_sides_of_an_inline_box_take_room_in_the_line() {
    let (doc, tree) = lay(r#"<style>body{margin:0;font:20px/20px sans-serif}span{margin:0 5px;padding:3px 10px;border-left:2px solid}</style>
        <div><span id=e></span><span id=t>x</span></div>"#);
    let rect = |n: &str| tree.bounding_rect(doc.get_element_by_id(n).unwrap()).unwrap();
    let (empty, text) = (rect("e"), rect("t"));
    assert_eq!((empty.x, empty.w), (5.0, 22.0));
    assert_eq!(text.x, 37.0);
    assert!(text.w > 22.0 && empty.h == text.h);
}

#[test]
fn a_pseudo_element_lays_out_as_the_first_or_last_child() {
    let (doc, tree) = lay(r#"<style>body{margin:0;font:20px/20px sans-serif}div{width:200px;counter-reset:none}
        #a::before{content:"";display:block;height:30px}#a::after{content:"";display:block;height:40px}
        #f{display:flex;height:10px}#f::before{content:"";width:50px}#f::after{content:"";width:60px;margin-left:auto}
        #n::before{content:none;display:block;height:99px}</style><div id=a></div><div id=f></div><div id=n></div>"#);
    let id = |n: &str| doc.get_element_by_id(n).unwrap();
    let rect = |n| tree.bounding_rect(n).unwrap();
    assert_eq!(rect(id("a")).h, 70.0);
    let [before, after] = doc.pseudos(id("f")).unwrap();
    assert_eq!((rect(before).w, rect(after).x, rect(after).w), (50.0, 140.0, 60.0));
    assert_eq!(rect(id("n")).h, 0.0);
}

#[test]
fn ch_ex_and_cap_come_from_the_font_metrics() {
    let mut doc = Document::parse(r#"<style>div{font:100px monospace;width:10ch;height:2ex;padding-left:1cap}</style><div id=d></div>"#);
    let engine = StyleEngine::new(collect_style_sources(&doc, std::path::Path::new("/")));
    engine.prepare(&mut doc);
    let (mut layout, fonts) = (TaffyLayout::new(), FontRegistry::default());
    let styles = engine.resolve_with(&doc, &mut |s| layout.font_units(&fonts, s));
    let tree = layout.layout(&doc, &styles, &fonts, Viewport { width: 2000.0, height: 1000.0, scale: 1.0 }).unwrap();
    let r = tree.bounding_rect(doc.get_element_by_id("d").unwrap()).unwrap();
    // DejaVu Sans Mono: "0" advances 1233, "x" tops out at 1120 and "H" at 1493 units of 2048.
    assert!((r.w - 602.0 - 72.9).abs() < 1.0, "{r:?}");
    assert!((r.h - 109.4).abs() < 1.0, "{r:?}");
}

#[test]
fn width_fit_content_shrinks_to_its_text_and_takes_the_room_when_the_text_wraps() {
    let (doc, tree) = lay(r#"<style>body{margin:0;font:20px/20px monospace}div{width:fit-content;padding:0 4px}p{width:200px;margin:0}</style>
        <div id=s>ab</div><p><div id=l>aaaaaaaaaa bbbbbbbbbb cccccccccc</div></p>"#);
    let rect = |n: &str| tree.bounding_rect(doc.get_element_by_id(n).unwrap()).unwrap();
    assert!((rect("s").w - 32.0).abs() < 0.2, "{:?}", rect("s"));
    assert!(rect("l").h == 20.0 && rect("l").w > 300.0, "{:?}", rect("l"));
    let (doc, tree) = lay(r#"<style>body{margin:0;font:20px/20px monospace}p{width:200px;margin:0}div{width:fit-content}</style>
        <p></p><section style="width:200px"><div id=l>aaaaaaaaaa bbbbbbbbbb</div></section>"#);
    assert_eq!(tree.bounding_rect(doc.get_element_by_id("l").unwrap()).unwrap().w, 200.0);
}

#[test]
fn a_negative_calc_is_zero_for_a_size_and_kept_for_a_margin() {
    let (doc, tree) = calc_page("#c{width:calc(10% - 100px);height:10px;padding-left:calc(10% - 50px);margin-left:calc(10% - 50px)}");
    let r = rect(&doc, &tree, "c");
    assert_eq!((r.x, r.w), (-10.0, 0.0));
}

#[test]
fn an_inline_box_has_one_rect_per_line_and_holds_its_absolute_children() {
    let (doc, tree) = lay(r#"<style>body{margin:0;font:20px/20px monospace}div{width:100px}span{position:relative}
        i{position:absolute;left:0;right:0;bottom:0;height:5px}</style>
        <div>aa <span id=one>bb<i id=under></i></span></div><div>aa <span id=two>bb cccc dd</span></div>"#);
    let (one, under) = (rect(&doc, &tree, "one"), rect(&doc, &tree, "under"));
    assert!(close(under.x, one.x) && close(under.w, one.w) && close(under.y + under.h, one.y + one.h), "{one:?} {under:?}");
    let two = tree.get(tree.box_of(doc.get_element_by_id("two").unwrap()).unwrap());
    let rows: Vec<f32> = two.lines.iter().map(|l| l.y - two.lines[0].y).collect();
    assert!(rows.len() == 2 && close(rows[1], 20.0), "{:?}", two.lines);
    assert!(two.lines[0].x > two.lines[1].x, "{:?}", two.lines);
}

#[test]
fn a_relative_offset_moves_an_inline_box_and_not_the_text_after_it() {
    let page = |style: &str| {
        lay(&format!(
            "<style>body{{margin:0;font:20px/20px monospace}}</style><div>aa <span id=s style='position:relative;{style}'>bb</span> <b id=n>cc</b></div>"
        ))
    };
    let ((d0, t0), (d1, t1)) = (page(""), page("top:6px;left:4px"));
    let (still, moved) = (rect(&d0, &t0, "s"), rect(&d1, &t1, "s"));
    assert!(close(moved.x, still.x + 4.0) && close(moved.y, still.y + 6.0), "{still:?} {moved:?}");
    assert_eq!(rect(&d0, &t0, "n"), rect(&d1, &t1, "n"));
}

#[test]
fn an_absolute_box_without_insets_stays_where_the_line_put_it() {
    let (doc, tree) = lay(r#"<style>body{margin:0;font:20px/20px monospace}i{position:absolute;width:14px;height:14px}</style>
        <div><b id=t>one two</b><i id=i></i> three</div>"#);
    let (text, abs) = (rect(&doc, &tree, "t"), rect(&doc, &tree, "i"));
    assert!(close(abs.x, text.x + text.w), "{text:?} {abs:?}");
}
