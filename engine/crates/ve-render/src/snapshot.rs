//! A static HTML document drawn to pixels by the engine's own style, layout and paint, on the CPU: the HTML that an SVG
//! image holds in `<foreignObject>`. The CPU compositor gives the same bytes on every machine and needs no GPU readback.

use std::collections::HashMap;
use std::path::Path;

use ve_dom::{Document, Namespace, NodeId, NodeKind};
use ve_layout::{LayoutEngine, TaffyLayout, Viewport, load_font_registry};
use ve_paint::{DisplayItem, ImageCache, LayerParams, build_display_list_with_files};
use ve_style::typed::StyleEngine;

/// Premultiplied RGBA8.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// `doc` laid out in a `viewport` of CSS px and drawn at `scale` device px per CSS px, over a transparent canvas unless the root or body has a background.
pub fn render_document(doc: &Document, base_dir: &Path, root: &Path, viewport: (f32, f32), scale: f32) -> Result<Pixels, String> {
    let mut style = StyleEngine::new(ve_style::collect_style_sources(doc, base_dir));
    style.set_viewport(viewport.0, viewport.1);
    let mut doc = doc.clone();
    style.prepare(&mut doc);
    let doc = &doc;
    let styles = style.resolve(doc);
    let (fonts, _) = load_font_registry(style.font_faces(), base_dir, root);
    let files = ImageCache::new(base_dir, root);
    let mut layout = TaffyLayout::new();
    layout.set_images(files.clone());
    let tree = layout.layout(doc, &styles, &fonts, Viewport { width: viewport.0, height: viewport.1, scale }).map_err(|e| e.to_string())?;
    let (w, h) = (viewport.0.ceil().max(1.0) as u32, viewport.1.ceil().max(1.0) as u32);
    let mut list = build_display_list_with_files(doc, &tree, &styles, w, h, &HashMap::new(), files, scale).without_empty_layers();
    let out = ((viewport.0 * scale).round().max(1.0) as u32, (viewport.1 * scale).round().max(1.0) as u32);
    if out != (w, h) {
        let s = scale as f64;
        list.items.insert(0, DisplayItem::PushLayer(LayerParams { transform: ve_paint::Affine([s, 0.0, 0.0, s, 0.0, 0.0]), ..LayerParams::default() }));
        list.items.push(DisplayItem::PopLayer);
        (list.width, list.height) = out;
    }
    draw(&list, &tree)
}

#[cfg(feature = "cpu")]
fn draw(list: &ve_paint::DisplayList, tree: &ve_layout::LayoutTree) -> Result<Pixels, String> {
    let mut comp = ve_comp::cpu::CpuCompositor::new();
    for (id, bytes) in &tree.font_data {
        comp.insert_font(*id, bytes.clone(), 0);
    }
    let mut frame = ve_encode::Frame { width: 0, height: 0, format: ve_encode::PixelFormat::Rgba8, data: Vec::new() };
    comp.render_into(list, &mut frame).map_err(|e| e.to_string())?;
    let mut rgba = frame.data;
    for p in rgba.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    Ok(Pixels { width: frame.width, height: frame.height, rgba })
}

#[cfg(not(feature = "cpu"))]
fn draw(_: &ve_paint::DisplayList, _: &ve_layout::LayoutTree) -> Result<Pixels, String> {
    Err("drawing HTML into an image needs the cpu feature".into())
}

/// Elements an SVG image may hold beside `<foreignObject>` and still be drawn here: they draw nothing themselves.
const INERT: [&str; 5] = ["style", "defs", "title", "desc", "metadata"];

fn number(doc: &Document, n: NodeId, name: &str) -> Option<f32> {
    doc.get_attribute(n, name).and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok())
}

/// An SVG image whose drawing is `<foreignObject>` HTML: each one laid out as a document of its own size and drawn at the
/// image's scale. Other drawing content beside it is refused by name.
pub fn render_svg_with_html(svg: &str, base_dir: &Path, root: &Path) -> Result<Pixels, String> {
    let parsed = Document::parse(svg);
    let top = parsed.descendants(parsed.root()).into_iter().find(|&n| parsed.tag(n) == Some("svg")).ok_or("the image has no <svg> element")?;
    let view: Vec<f32> = parsed.get_attribute(top, "viewBox").map_or_else(Vec::new, |v| v.split([' ', ',']).filter_map(|t| t.parse().ok()).collect());
    let (vw, vh) = match view[..] {
        [_, _, w, h] if w > 0.0 && h > 0.0 => (w, h),
        _ => (number(&parsed, top, "width").unwrap_or(300.0), number(&parsed, top, "height").unwrap_or(150.0)),
    };
    let (ox, oy) = match view[..] {
        [x, y, _, _] => (x, y),
        _ => (0.0, 0.0),
    };
    let width = number(&parsed, top, "width").unwrap_or(vw);
    let height = number(&parsed, top, "height").unwrap_or(vh);
    let (sx, sy) = (width / vw, height / vh);
    if (sx - sy).abs() > 1e-3 {
        return Err("an SVG image with <foreignObject> scaled unevenly by its viewBox is not supported by vawe-engine yet".into());
    }
    let mut css = String::new();
    let mut objects = Vec::new();
    for n in parsed.descendants(top).into_iter().skip(1) {
        let Some(el) = parsed.element(n) else { continue };
        let inside_object = std::iter::successors(parsed.parent(n), |&p| parsed.parent(p)).any(|p| parsed.tag(p) == Some("foreignObject"));
        if inside_object || el.namespace != Namespace::Svg {
            continue;
        }
        match el.tag.as_str() {
            "foreignObject" => objects.push(n),
            "style" => css.push_str(&parsed.text_content(n)),
            "g" | "svg" => {}
            t if INERT.contains(&t)
                || std::iter::successors(parsed.parent(n), |&p| parsed.parent(p)).any(|p| parsed.tag(p).is_some_and(|t| INERT.contains(&t))) => {}
            t => return Err(format!("SVG <{t}> beside <foreignObject> in an image is not supported by vawe-engine yet")),
        }
    }
    let out = ((width).round().max(1.0) as u32, (height).round().max(1.0) as u32);
    let mut canvas = vec![0u8; (out.0 * out.1 * 4) as usize];
    for fo in objects {
        let (x, y) = (number(&parsed, fo, "x").unwrap_or(0.0) - ox, number(&parsed, fo, "y").unwrap_or(0.0) - oy);
        let (w, h) = (number(&parsed, fo, "width").unwrap_or(0.0), number(&parsed, fo, "height").unwrap_or(0.0));
        if w <= 0.0 || h <= 0.0 {
            continue;
        }
        let mut body = String::new();
        for &c in parsed.children(fo) {
            if !matches!(parsed.node(c).kind, NodeKind::Comment(_)) {
                ve_js::serialize_html(&parsed, c, &mut body);
            }
        }
        let html = format!(
            "<!DOCTYPE html><html><head><style>html,body{{margin:0;padding:0;background:transparent}}</style><style>{css}</style></head><body>{body}</body></html>"
        );
        let pixels = render_document(&Document::parse(&html), base_dir, root, (w, h), sx)?;
        over(&mut canvas, out, &pixels, ((x * sx).round() as i64, (y * sy).round() as i64));
    }
    Ok(Pixels { width: out.0, height: out.1, rgba: canvas })
}

/// Source-over of premultiplied `src` onto premultiplied `dst` at `at`.
fn over(dst: &mut [u8], size: (u32, u32), src: &Pixels, at: (i64, i64)) {
    for y in 0..src.height as i64 {
        let ty = y + at.1;
        if ty < 0 || ty >= size.1 as i64 {
            continue;
        }
        for x in 0..src.width as i64 {
            let tx = x + at.0;
            if tx < 0 || tx >= size.0 as i64 {
                continue;
            }
            let s = ((y * src.width as i64 + x) * 4) as usize;
            let d = ((ty * size.0 as i64 + tx) * 4) as usize;
            let keep = 255 - src.rgba[s + 3] as u32;
            for c in 0..4 {
                dst[d + c] = (src.rgba[s + c] as u32 + (dst[d + c] as u32 * keep + 127) / 255).min(255) as u8;
            }
        }
    }
}
