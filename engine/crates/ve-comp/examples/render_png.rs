//! Renders a fixed display list (no text, so no font differs between machines) on the CPU path, writes a PNG and
//! prints the FNV-1a hash of the rgba bytes. `cargo run --release -p ve-comp --features cpu --example render_png out.png`.
#[path = "../tests/common.rs"]
mod common;
use common::*;
use std::path::Path;
use ve_comp::{Compositor, CpuCompositor};
use ve_paint::*;

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "out.png".into());
    let mut list = bench_scene(0.0, true, None);
    for (i, (_, items)) in parity_cases().into_iter().enumerate() {
        let t = Affine([1.0, 0.0, 0.0, 1.0, 20.0 + (i % 7) as f64 * 262.0, 20.0 + (i / 7) as f64 * 262.0]);
        list.items.push(DisplayItem::PushLayer(LayerParams {
            transform: t,
            clip: Some(Clip::Rect { rect: rect(0.0, 0.0, 256.0, 256.0), radii: CornerRadii::default() }),
            ..Default::default()
        }));
        list.items.extend(items);
        list.items.push(DisplayItem::PopLayer);
    }
    let frame = CpuCompositor::new().render(&list).expect("render");
    ve_encode::write_png(&frame, Path::new(&out)).expect("png");
    println!("{out} {}x{} fnv1a {:016x}", frame.width, frame.height, fnv(&frame.data));
}
