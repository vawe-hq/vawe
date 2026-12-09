use std::path::Path;

use ve_dom::Document;
use ve_style::{StyleEngine, collect_style_sources, inline};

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
    let styles = engine.resolve(&doc);
    let (fonts, _missing) = load_font_registry(engine.font_faces(), base);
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
    let (doc, tree) = lay("<style>body{margin:0} #a{height:100px;margin:10px} #b{width:50%;height:30px;padding:5px;box-sizing:border-box}</style><body><div id=a></div><div id=b></div>");
    let a = rect(&doc, &tree, "a");
    assert_eq!((a.x, a.y, a.w, a.h), (10.0, 10.0, 980.0, 100.0));
    let b = rect(&doc, &tree, "b");
    assert!(close(b.y, 120.0) && close(b.w, 500.0) && close(b.h, 30.0), "{b:?}");
    let body = rect(&doc, &tree, "a");
    let _ = body;
}

#[test]
fn flex_row_gap_and_centering() {
    let (doc, tree) = lay("<style>body{margin:0} .r{display:flex;gap:10px;justify-content:center;align-items:center;height:100px} .r div{width:100px;height:40px} #c{height:80px}</style><body><div class=r><div id=a></div><div id=b></div><div id=c></div></div>");
    let a = rect(&doc, &tree, "a");
    let b = rect(&doc, &tree, "b");
    let c = rect(&doc, &tree, "c");
    assert!(close(a.x, 340.0) && close(b.x, 450.0) && close(c.x, 560.0), "{a:?} {b:?} {c:?}");
    assert!(close(a.y, 30.0) && close(c.y, 10.0));
}

#[test]
fn absolute_inset_and_negative_inset() {
    let (doc, tree) = lay("<style>body{margin:0;height:100%} .w{position:absolute;inset:0;overflow:hidden} .f{position:absolute;inset:-6% -10%} .g{position:absolute;left:50%;top:10px;width:20px;height:20px;translate:-50% 0}</style><body><div class=w id=w><div class=f id=f></div><div class=g id=g></div></div>");
    let w = rect(&doc, &tree, "w");
    assert_eq!((w.x, w.y, w.w, w.h), (0.0, 0.0, 1000.0, 600.0));
    let f = rect(&doc, &tree, "f");
    assert!(close(f.x, -100.0) && close(f.w, 1200.0) && close(f.y, -36.0) && close(f.h, 672.0), "{f:?}");
    let g = rect(&doc, &tree, "g");
    assert!(close(g.x, 500.0) && close(g.y, 10.0), "{g:?}");
}

#[test]
fn grid_place_content_centres_one_cell() {
    let (doc, tree) = lay("<style>body{margin:0} .h{position:absolute;inset:0;display:grid;place-content:center} .h div{width:100px;height:50px}</style><body><div class=h><div id=a></div></div>");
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

fn vawe_repo() -> Option<std::path::PathBuf> {
    let p = std::path::PathBuf::from("~/Developer/code/shortwave/.claude/worktrees/vawe-photo-editing-a193e4");
    p.is_dir().then_some(p)
}

#[test]
fn kinetic_type_film_lays_out() {
    let Some(repo) = vawe_repo() else { return };
    let dir = repo.join("films/bench-kinetic-type-mwkobjk4");
    let Ok(html) = std::fs::read_to_string(dir.join("page.html")) else { return };
    let vp = Viewport { width: 1920.0, height: 1080.0, scale: 1.0 };
    let (doc, tree) = lay_with(&html, &dir, vp);
    let worlds: Vec<_> = doc.descendants(doc.root()).into_iter().filter(|&n| doc.get_attribute(n, "data-world").is_some()).collect();
    assert_eq!(worlds.len(), 3);
    for w in worlds {
        let r = tree.bounding_rect(w).unwrap();
        assert_eq!((r.x, r.y, r.w, r.h), (0.0, 0.0, 1920.0, 1080.0));
    }
    let word = doc.descendants(doc.root()).into_iter().find(|&n| doc.get_attribute(n, "aria-label") == Some("BEFORE")).unwrap();
    let slots: Vec<_> = doc.children(word).iter().copied().filter(|&c| doc.element(c).is_some()).collect();
    assert_eq!(slots.len(), 6);
    let rects: Vec<Rect> = slots.iter().map(|&s| tree.bounding_rect(s).unwrap()).collect();
    for r in &rects {
        assert!(r.w > 20.0 && close(r.h, 1080.0 * 0.30 * 1.1), "{r:?}");
    }
    let word_rect = tree.bounding_rect(word).unwrap();
    assert!(close(word_rect.x + word_rect.w / 2.0, 960.0) && close(word_rect.y + word_rect.h / 2.0, 540.0), "{word_rect:?}");
    let lockup = doc.descendants(doc.root()).into_iter().find(|&n| doc.get_attribute(n, "class") == Some("line")).unwrap();
    let words: Vec<_> = doc.children(lockup).iter().copied().filter(|&c| doc.element(c).is_some()).collect();
    let ws: Vec<Rect> = words.iter().map(|&w| tree.bounding_rect(w).unwrap()).collect();
    assert!(ws.windows(2).all(|p| p[1].x > p[0].x + p[0].w), "{ws:?}");
    let first_text = doc.children(words[0])[0];
    let runs = &tree.get(tree.box_of(first_text).unwrap()).text.as_ref().unwrap().runs;
    assert_eq!(runs[0].glyphs.len(), 4);
    assert!(!runs[0].normalized_coords.is_empty(), "variable font weight axis applied");
}

#[test]
fn fixture_pages_lay_out_without_error() {
    let Some(repo) = vawe_repo() else { return };
    let dir = repo.join("tests/fixtures/pages");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let vp = Viewport { width: 1920.0, height: 1080.0, scale: 1.0 };
    let mut n = 0;
    for e in rd.flatten() {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "html") {
            continue;
        }
        let html = std::fs::read_to_string(&path).unwrap();
        let (doc, tree) = lay_with(&html, &dir, vp);
        let root = tree.root.map(|r| tree.get(r).rect).unwrap_or_default();
        assert_eq!(root.w, 1920.0, "{}", path.display());
        let body = doc.body().and_then(|b| tree.bounding_rect(b));
        assert!(body.is_some(), "{}", path.display());
        n += 1;
    }
    assert!(n > 20);
}

#[test]
fn empty_registry_and_missing_fonts_are_fine() {
    let (reg, missing) = load_font_registry(&[], Path::new("."));
    assert!(reg.faces().is_empty() && missing.is_empty());
    let _ = FontRegistry::default();
}


#[test]
fn img_size_comes_from_the_file_then_attributes_and_css() {
    let svg = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='60' height='30'><rect width='60' height='30'/></svg>";
    let html = format!("<style>body{{margin:0}}img{{display:block}}</style><body><img id=a src=\"{svg}\"><img id=b src=\"{svg}\" width=120><img id=c src=\"{svg}\" style=\"height:15px\"><img id=d src=missing.png>");
    let doc = Document::parse(&html);
    let mut engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    engine.set_viewport(1000.0, 600.0);
    let styles = engine.resolve(&doc);
    let (fonts, _) = load_font_registry(engine.font_faces(), Path::new("."));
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
}
