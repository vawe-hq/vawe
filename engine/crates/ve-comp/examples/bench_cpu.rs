//! ms per frame at 1080p on the CPU path: the 50-rect scene plain, with a blur layer, and with motion blur.
//! `cargo run --release -p ve-comp --features cpu --example bench_cpu [threads] [native]`.
#[path = "../tests/common.rs"]
mod common;
use common::*;
use std::time::Instant;
use ve_comp::CpuCompositor;
use ve_encode::Frame;
use ve_paint::*;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let threads: u16 = args.first().and_then(|a| a.parse().ok()).unwrap_or(0);
    let mut c = CpuCompositor::new().with_threads(threads);
    if args.iter().any(|a| a == "native") {
        c = c.with_native_simd();
    }
    let font = font_bytes();
    if let Some(f) = &font {
        c.insert_font(1, f.clone(), 0);
    }
    let fb = font.as_deref().map(|v| v.as_slice());
    println!("threads {threads}, native simd {}, font {}", args.iter().any(|a| a == "native"), font.is_some());
    let mut out = Frame::solid(1, 1, [0; 4]);
    for (label, filter) in [("plain", false), ("plus blur layer", true)] {
        let l = bench_scene(0.0, filter, fb);
        c.render_into(&l, &mut out).unwrap();
        let n = 10;
        let t = Instant::now();
        for _ in 0..n {
            c.render_into(&l, &mut out).unwrap();
        }
        println!("{label}: {:.1} ms/frame ({} items)", t.elapsed().as_secs_f64() * 1000.0 / n as f64, l.items.len());
    }
    for k in [4usize, 16] {
        let subs: Vec<DisplayList> = (0..k).map(|j| bench_scene(j as f32 * 2.0, false, fb)).collect();
        c.render_blurred(&subs, &mut out).unwrap();
        let t = Instant::now();
        c.render_blurred(&subs, &mut out).unwrap();
        println!("{k}-subframe motion blur: {:.1} ms/frame", t.elapsed().as_secs_f64() * 1000.0);
    }
}
