//! ms per frame at 1080p: ~50 rects, 20 text lines. Run with `cargo run --release -p ve-comp --features gpu --example bench`.
#[path = "../tests/common.rs"]
mod common;
use common::*;
use std::time::Instant;
use ve_comp::GpuCompositor;
use ve_encode::Frame;
use ve_paint::*;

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
        let l = bench_scene(0.0, filter, fb);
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
        let subs: Vec<DisplayList> = (0..k).map(|j| bench_scene(j as f32 * 2.0, false, fb)).collect();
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
