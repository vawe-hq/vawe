//! ms per frame at 1080p: ~50 rects, 20 text lines. Run with `cargo run --release -p ve-comp --features gpu --example bench`.
#[path = "../tests/common.rs"]
mod common;
use common::*;
use std::time::Instant;
use ve_comp::GpuCompositor;
use ve_encode::Frame;
use ve_paint::*;
use ve_style::Rgba;

fn scene(shift: f32, with_filter: bool, font: Option<&[u8]>) -> DisplayList {
    let mut items = Vec::new();
    for i in 0..50 {
        let (col, row) = (i % 10, i / 10);
        let r = rect(60.0 + col as f32 * 185.0 + shift, 60.0 + row as f32 * 190.0, 160.0, 150.0);
        let c = Rgba::new((i * 5) as u8, (255 - i * 4) as u8, 120, 255);
        let radii = CornerRadii { top_left: 16.0, top_right: 16.0, bottom_right: 16.0, bottom_left: 16.0 };
        if i % 7 == 0 {
            items.push(DisplayItem::BoxShadow { rect: r, radii, dx: 0.0, dy: 8.0, blur: 24.0, spread: 0.0, color: Rgba::new(0, 0, 0, 90), inset: false });
        }
        let brush = if i % 5 == 0 {
            Brush::Linear { start: (r.x, r.y), end: (r.x + r.w, r.y + r.h), stops: vec![GradientStop { offset: 0.0, color: c }, GradientStop { offset: 1.0, color: Rgba::new(255, 255, 255, 255) }] }
        } else {
            Brush::Solid(c)
        };
        items.push(DisplayItem::FillRect { rect: r, radii, brush });
    }
    if let Some(font) = font {
        for line in 0..20 {
            let run = glyph_run(font, "The quick brown fox jumps over the lazy dog", 80.0, 100.0 + line as f32 * 48.0, 28.0, 1);
            items.push(DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(10, 10, 10, 255)) });
        }
    }
    if with_filter {
        items.push(DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Blur(12.0)], ..Default::default() }));
        items.push(DisplayItem::FillRect { rect: rect(700.0, 400.0, 500.0, 300.0), radii: CornerRadii::default(), brush: Brush::Solid(Rgba::new(255, 0, 80, 255)) });
        items.push(DisplayItem::PopLayer);
    }
    DisplayList { width: 1920, height: 1080, background: WHITE, items }
}

fn main() {
    let mut g = GpuCompositor::new().expect("gpu");
    println!("adapter: {}", g.adapter_name);
    let font = font_bytes();
    if let Some(f) = &font {
        g.builder_mut().fonts.insert(1, f.clone(), 0);
    }
    let fb = font.as_deref().map(|v| v.as_slice());
    let mut out = Frame::solid(1, 1, [0; 4]);
    let n = 120;
    for (label, filter) in [("plain", false), ("plus blur layer", true)] {
        let l = scene(0.0, filter, fb);
        for _ in 0..10 {
            g.render_into(&l, &mut out).unwrap();
        }
        let t = Instant::now();
        for _ in 0..n {
            g.render_into(&l, &mut out).unwrap();
        }
        println!("{label}: {:.2} ms/frame ({} items)", t.elapsed().as_secs_f64() * 1000.0 / n as f64, l.items.len());
    }
    for k in [4usize, 16] {
        let subs: Vec<DisplayList> = (0..k).map(|j| scene(j as f32 * 2.0, false, fb)).collect();
        for _ in 0..3 {
            g.render_blurred(&subs, &mut out).unwrap();
        }
        let m = 20;
        let t = Instant::now();
        for _ in 0..m {
            g.render_blurred(&subs, &mut out).unwrap();
        }
        println!("{k}-subframe motion blur: {:.2} ms/frame", t.elapsed().as_secs_f64() * 1000.0 / m as f64);
    }
}
