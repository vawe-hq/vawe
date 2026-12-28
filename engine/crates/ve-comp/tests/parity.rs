//! GPU against CPU on the same display lists: max channel difference and PSNR per case, printed with `--nocapture`.
mod common;
use common::*;
use ve_comp::{CpuCompositor, GpuCompositor};
use ve_encode::Frame;
use ve_paint::*;
use ve_style::Rgba;

fn list(items: Vec<DisplayItem>) -> DisplayList {
    DisplayList { width: 256, height: 256, background: WHITE, items }
}

/// Max channel difference and PSNR over all rgba channels.
fn diff(a: &Frame, b: &Frame) -> (u8, f64) {
    assert_eq!(a.data.len(), b.data.len());
    let (mut max, mut sq, mut at) = (0u8, 0f64, 0usize);
    for (i, (x, y)) in a.data.iter().zip(&b.data).enumerate() {
        let d = x.abs_diff(*y);
        if d > max {
            (max, at) = (d, i / 4);
        }
        sq += (d as f64) * (d as f64);
    }
    if max > 10 {
        let (x, y) = (at as u32 % a.width, at as u32 / a.width);
        println!("  max diff at ({x}, {y}): gpu {:?} cpu {:?}", px(a, x, y), px(b, x, y));
    }
    let mse = sq / a.data.len() as f64;
    (max, if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0f64 * 255.0 / mse).log10() })
}

#[test]
fn gpu_and_cpu_agree() {
    let mut g = match GpuCompositor::new() {
        Ok(g) => g,
        Err(e) => return eprintln!("skipped, no GPU: {e}"),
    };
    let mut c = CpuCompositor::new();
    let font = font_bytes();
    if let Some(f) = &font {
        for id in [1, 7] {
            g.builder_mut().fonts.insert(id, f.clone(), 0);
            c.insert_font(id, f.clone(), 0);
        }
    }
    let mut cases: Vec<(String, DisplayList)> = parity_cases().into_iter().map(|(n, i)| (n.to_string(), list(i))).collect();
    if let Some(f) = &font {
        let run = glyph_run(f, "Hello, vawe", 20.0, 130.0, 44.0, 7);
        cases.push(("text".into(), list(vec![DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(0, 0, 0, 255)), stroke: None }])));
    }
    cases.push(("bench scene 1080p".into(), bench_scene(0.0, true, font.as_deref().map(|v| v.as_slice()))));
    let (mut gf, mut cf) = (Frame::solid(1, 1, [0; 4]), Frame::solid(1, 1, [0; 4]));
    println!("{:<28} {:>8} {:>10}", "case", "max diff", "PSNR dB");
    for (name, l) in &cases {
        g.render_into(l, &mut gf).unwrap();
        c.render_into(l, &mut cf).unwrap();
        let (max, psnr) = diff(&gf, &cf);
        println!("{name:<28} {max:>8} {psnr:>10.2}");
        assert!(psnr > 28.0, "{name}: PSNR {psnr:.2} dB, max diff {max}");
        if name.contains("translucent") {
            assert!(max <= 3, "{name}: max diff {max}");
        }
    }
    let frames: Vec<DisplayList> = (0..4)
        .map(|i| {
            list(vec![DisplayItem::FillRect {
                rect: rect(i as f32 * 16.0, 100.0, 64.0, 20.0),
                radii: CornerRadii::default(),
                brush: Brush::Solid(Rgba::new(0, 0, 0, 255)),
            }])
        })
        .collect();
    g.render_blurred(&frames, &mut gf).unwrap();
    c.render_blurred(&frames, &mut cf).unwrap();
    let (max, psnr) = diff(&gf, &cf);
    println!("{:<28} {max:>8} {psnr:>10.2}", "motion blur 4 subframes");
    assert!(max <= 2, "motion blur max diff {max}");
}

/// The backdrop's pass samples no changed image id when only the pixels below it change, or when it returns after a gap.
#[test]
fn a_backdrop_follows_what_is_under_it() {
    let Ok(mut reused) = GpuCompositor::new() else { return };
    let nested = |c| list([backdrop(c, 1.0), backdrop(c, 1.0)].concat());
    let frames = [nested(RED), list(backdrop(Rgba::new(0, 0, 255, 255), 1.0)), nested(Rgba::new(0, 0, 255, 255)), nested(RED)];
    for (i, f) in frames.iter().enumerate() {
        let fresh = ve_comp::Compositor::render(&mut GpuCompositor::new().expect("an adapter was found above"), f).unwrap();
        assert_eq!(ve_comp::Compositor::render(&mut reused, f).unwrap().data, fresh.data, "frame {i}");
    }
}

#[test]
fn a_frame_with_more_warps_than_the_cache_holds_draws() {
    let Ok(mut g) = GpuCompositor::new() else { return };
    let cards = (0..65).flat_map(|i| card(20.0, 1.0, Affine::translate(f64::from(i), 0.0))).collect();
    ve_comp::Compositor::render(&mut g, &list(cards)).unwrap();
}

/// A 4200x4200 frame with one blurred square of `color` per entry, `side` pixels wide: two such layer textures never
/// fit the 8192x8192 image atlas at once.
fn big_layers(side: f32, colors: &[Rgba]) -> DisplayList {
    let item = |c: &Rgba| {
        let blurred = DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Blur(1.0)], ..Default::default() });
        [blurred, DisplayItem::FillRect { rect: rect(0.0, 0.0, side, side), radii: CornerRadii::default(), brush: Brush::Solid(*c) }, DisplayItem::PopLayer]
    };
    DisplayList { width: 4200, height: 4200, ..list(colors.iter().flat_map(item).collect()) }
}

#[test]
fn an_image_of_the_last_frame_never_pushes_one_out_of_this_frame() {
    let Ok(mut g) = GpuCompositor::new() else { return };
    for (side, color) in [(4100.0, Rgba::new(255, 0, 0, 255)), (4200.0, Rgba::new(0, 0, 255, 255))] {
        let frame = ve_comp::Compositor::render(&mut g, &big_layers(side, &[color])).unwrap();
        assert_eq!(px(&frame, 2000, 2000), [color.r, color.g, color.b, 255]);
    }
}

#[test]
#[should_panic(expected = "does not fit the image atlas")]
fn images_that_never_fit_together_fail_the_frame() {
    let Ok(mut g) = GpuCompositor::new() else { panic!("does not fit the image atlas") };
    let _ = ve_comp::Compositor::render(&mut g, &big_layers(4100.0, &[Rgba::new(255, 0, 0, 255), Rgba::new(0, 0, 255, 255)]));
}

#[test]
fn a_backdrop_draws_the_filtered_layers_under_it_once() {
    let blurred = [
        DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Blur(4.0)], ..Default::default() }),
        DisplayItem::FillRect { rect: rect(20.0, 20.0, 80.0, 60.0), radii: CornerRadii::default(), brush: Brush::Solid(RED) },
        DisplayItem::PopLayer,
    ];
    let glass = backdrop(WHITE, 1.0);
    let passes = |items: Vec<DisplayItem>| ve_paint::scene::SceneBuilder::new().build(&list(items)).passes.len();
    assert_eq!(passes([blurred.to_vec(), glass.clone()].concat()), 1 + passes(glass));
}
