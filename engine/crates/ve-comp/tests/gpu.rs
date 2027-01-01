mod common;
use common::*;
use ve_comp::GpuCompositor;
use ve_encode::Frame;
use ve_layout::BoxKind;
use ve_paint::*;
use ve_style::Rgba;

fn gpu() -> Option<GpuCompositor> {
    match GpuCompositor::new() {
        Ok(g) => Some(g),
        Err(e) => {
            eprintln!("skipped, no GPU: {e}");
            None
        }
    }
}

fn list(items: Vec<DisplayItem>) -> DisplayList {
    DisplayList { width: 256, height: 256, background: WHITE, items }
}

fn fill(r: ve_layout::Rect, c: Rgba) -> DisplayItem {
    DisplayItem::FillRect { rect: r, radii: CornerRadii::default(), brush: Brush::Solid(c) }
}

fn layer(p: LayerParams) -> DisplayItem {
    DisplayItem::PushLayer(p)
}

fn render(g: &mut GpuCompositor, items: Vec<DisplayItem>) -> Frame {
    let mut f = Frame::solid(1, 1, [0; 4]);
    g.render_into(&list(items), &mut f).expect("render");
    f
}

#[test]
fn gpu_scenes() {
    let Some(mut g) = gpu() else { return };

    // solid fill, exact edges, rounded corners
    let f = render(&mut g, vec![fill(rect(64.0, 64.0, 128.0, 128.0), RED)]);
    assert_eq!(px(&f, 100, 100), [255, 0, 0, 255]);
    assert_eq!(px(&f, 10, 10), [255, 255, 255, 255]);
    let f = render(&mut g, vec![DisplayItem::FillRect { rect: rect(64.0, 64.0, 128.0, 128.0), radii: CornerRadii::circular(40.0), brush: Brush::Solid(RED) }]);
    assert!(near(px(&f, 65, 65), [255, 255, 255, 255], 8), "corner is cut: {:?}", px(&f, 65, 65));
    assert_eq!(px(&f, 128, 128), [255, 0, 0, 255]);

    // linear gradient left to right
    let stops = vec![GradientStop { offset: 0.0, color: Rgba::new(0, 0, 0, 255) }, GradientStop { offset: 1.0, color: Rgba::new(255, 255, 255, 255) }];
    let f = render(
        &mut g,
        vec![DisplayItem::FillRect {
            rect: rect(0.0, 0.0, 256.0, 256.0),
            radii: CornerRadii::default(),
            brush: Brush::Linear { start: (0.0, 0.0), end: (256.0, 0.0), stops, repeat: false },
        }],
    );
    assert!(px(&f, 10, 5)[0] < 30 && px(&f, 245, 5)[0] > 225 && near(px(&f, 128, 5), [128, 128, 128, 255], 6), "gradient: {:?}", px(&f, 128, 5));

    // opacity layer
    let f = render(&mut g, vec![layer(LayerParams { opacity: 0.5, ..Default::default() }), fill(rect(0.0, 0.0, 128.0, 128.0), RED), DisplayItem::PopLayer]);
    assert!(near(px(&f, 50, 50), [255, 128, 128, 255], 3), "opacity: {:?}", px(&f, 50, 50));

    // transform: translate by 100
    let f = render(
        &mut g,
        vec![
            layer(LayerParams { transform: Affine::translate(100.0, 0.0), ..Default::default() }),
            fill(rect(0.0, 0.0, 50.0, 50.0), RED),
            DisplayItem::PopLayer,
        ],
    );
    assert_eq!(px(&f, 120, 20), [255, 0, 0, 255]);
    assert_eq!(px(&f, 20, 20), [255, 255, 255, 255]);

    // clip: overflow rect
    let clip = Clip::Rect { rect: rect(0.0, 0.0, 100.0, 100.0), radii: CornerRadii::default() };
    let f = render(&mut g, vec![layer(LayerParams { clip: Some(clip), ..Default::default() }), fill(rect(0.0, 0.0, 200.0, 200.0), RED), DisplayItem::PopLayer]);
    assert_eq!(px(&f, 50, 50), [255, 0, 0, 255]);
    assert_eq!(px(&f, 150, 150), [255, 255, 255, 255]);

    // clip-path circle
    let circle = Clip::Path("M 28 128 A 100 100 0 1 0 228 128 A 100 100 0 1 0 28 128 Z".into());
    let f =
        render(&mut g, vec![layer(LayerParams { clip: Some(circle), ..Default::default() }), fill(rect(0.0, 0.0, 256.0, 256.0), RED), DisplayItem::PopLayer]);
    assert_eq!(px(&f, 128, 128), [255, 0, 0, 255]);
    assert_eq!(px(&f, 5, 5), [255, 255, 255, 255]);

    let empty = Clip::Path("M0 0".into());
    let f =
        render(&mut g, vec![layer(LayerParams { clip: Some(empty), ..Default::default() }), fill(rect(0.0, 0.0, 256.0, 256.0), RED), DisplayItem::PopLayer]);
    assert_eq!(px(&f, 50, 50), [255, 255, 255, 255], "a clip with no area hides the layer");

    // multiply blend: red over grey
    let f = render(
        &mut g,
        vec![
            fill(rect(0.0, 0.0, 256.0, 256.0), Rgba::new(128, 128, 128, 255)),
            layer(LayerParams { blend: BlendMode::Multiply, ..Default::default() }),
            fill(rect(0.0, 0.0, 128.0, 128.0), RED),
            DisplayItem::PopLayer,
        ],
    );
    assert!(near(px(&f, 50, 50), [128, 0, 0, 255], 3), "multiply: {:?}", px(&f, 50, 50));

    // blur filter: centre stays solid, far outside stays background, edge is partial
    let items =
        vec![layer(LayerParams { filters: vec![Filter::Blur(8.0)], ..Default::default() }), fill(rect(78.0, 78.0, 100.0, 100.0), RED), DisplayItem::PopLayer];
    let f = render(&mut g, items);
    assert!(near(px(&f, 128, 128), [255, 0, 0, 255], 4), "blur centre {:?}", px(&f, 128, 128));
    assert_eq!(px(&f, 5, 5), [255, 255, 255, 255]);
    let edge = px(&f, 78, 128);
    assert!(edge[1] > 100 && edge[1] < 160, "blur edge is about half: {edge:?}");

    // drop-shadow: shadow appears right of the box, not where nothing is
    let items = vec![
        layer(LayerParams { filters: vec![Filter::DropShadow { dx: 40.0, dy: 0.0, sigma: 0.0, color: Rgba::new(0, 0, 255, 255) }], ..Default::default() }),
        fill(rect(20.0, 90.0, 60.0, 60.0), RED),
        DisplayItem::PopLayer,
    ];
    let f = render(&mut g, items);
    assert_eq!(px(&f, 50, 120), [255, 0, 0, 255]);
    assert!(near(px(&f, 100, 120), [0, 0, 255, 255], 6), "shadow {:?}", px(&f, 100, 120));
    assert_eq!(px(&f, 200, 120), [255, 255, 255, 255]);

    // box shadow (outer) darkens outside the box and leaves the transparent box interior clear
    let f = render(
        &mut g,
        vec![DisplayItem::BoxShadow {
            rect: rect(88.0, 88.0, 80.0, 80.0),
            radii: CornerRadii::default(),
            dx: 0.0,
            dy: 0.0,
            blur: 24.0,
            spread: 0.0,
            color: Rgba::new(0, 0, 0, 255),
            inset: false,
        }],
    );
    assert_eq!(px(&f, 128, 128), [255, 255, 255, 255], "shadow is clipped out of the box");
    assert!(px(&f, 84, 128)[0] < 200, "shadow outside {:?}", px(&f, 84, 128));
    assert_eq!(px(&f, 5, 5), [255, 255, 255, 255]);

    // filter layer nested in an opacity layer, then something after it keeps order
    let items = vec![
        layer(LayerParams { opacity: 0.5, ..Default::default() }),
        layer(LayerParams { filters: vec![Filter::Blur(2.0)], ..Default::default() }),
        fill(rect(0.0, 0.0, 128.0, 128.0), RED),
        DisplayItem::PopLayer,
        DisplayItem::PopLayer,
        fill(rect(200.0, 200.0, 20.0, 20.0), Rgba::new(0, 255, 0, 255)),
    ];
    let f = render(&mut g, items);
    assert!(near(px(&f, 50, 50), [255, 128, 128, 255], 4), "nested {:?}", px(&f, 50, 50));
    assert_eq!(px(&f, 210, 210), [0, 255, 0, 255]);

    // determinism
    let items =
        vec![layer(LayerParams { filters: vec![Filter::Blur(5.0)], ..Default::default() }), fill(rect(10.0, 10.0, 90.0, 90.0), RED), DisplayItem::PopLayer];
    let a = render(&mut g, items.clone());
    let b = render(&mut g, items);
    assert_eq!(a, b);
}

#[test]
fn motion_blur_averages_subframes() {
    let Some(mut g) = gpu() else { return };
    let frames: Vec<DisplayList> = (0..4).map(|i| list(vec![fill(rect(i as f32 * 16.0, 100.0, 64.0, 20.0), Rgba::new(0, 0, 0, 255))])).collect();
    let mut out = Frame::solid(1, 1, [0; 4]);
    g.render_blurred(&frames, &mut out).expect("render");
    assert_eq!(px(&out, 50, 110), [0, 0, 0, 255], "covered by all four");
    assert!(near(px(&out, 5, 110), [191, 191, 191, 255], 2), "covered by one of four: {:?}", px(&out, 5, 110));
}

#[test]
fn text_draws_ink() {
    let Some(mut g) = gpu() else { return };
    let Some(font) = font_bytes() else { return };
    g.builder_mut().fonts.insert(7, font.clone(), 0);
    let run = glyph_run(&font, "Hello", 20.0, 120.0, 80.0, 7);
    let dl = list(vec![DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(0, 0, 0, 255)), stroke: None }]);
    let mut out = Frame::solid(1, 1, [0; 4]);
    g.render_into(&dl, &mut out).expect("render");
    let ink = out.data.chunks(4).filter(|p| p[0] < 128).count();
    assert!(ink > 500, "text drew {ink} dark pixels");
}

#[test]
fn inline_svg_draws() {
    let Some(mut g) = gpu() else { return };
    let markup: std::sync::Arc<str> =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><circle cx="50" cy="50" r="40" fill="red" stroke="blue" stroke-width="6"/></svg>"#
            .into();
    let dl = list(vec![DisplayItem::Svg { node: ve_dom::NodeId(0), rect: rect(50.0, 50.0, 100.0, 100.0), markup }]);
    let mut out = Frame::solid(1, 1, [0; 4]);
    g.render_into(&dl, &mut out).expect("render");
    assert_eq!(px(&out, 100, 100), [255, 0, 0, 255]);
    assert_eq!(px(&out, 52, 52), [255, 255, 255, 255]);
    let _ = BoxKind::Svg;
}

#[test]
fn a_pass_drawn_again_with_the_same_scene_keeps_its_pixels_and_a_changed_one_redraws() {
    let Some(mut g) = gpu() else { return };
    let blurred = |c: Rgba, x: f32| {
        vec![layer(LayerParams { filters: vec![Filter::Blur(4.0)], ..Default::default() }), fill(rect(x, 40.0, 90.0, 90.0), c), DisplayItem::PopLayer]
    };
    let nested = |c: Rgba| {
        vec![
            layer(LayerParams { filters: vec![Filter::Blur(3.0)], ..Default::default() }),
            layer(LayerParams { filters: vec![Filter::Blur(2.0)], ..Default::default() }),
            fill(rect(40.0, 40.0, 90.0, 90.0), c),
            DisplayItem::PopLayer,
            DisplayItem::PopLayer,
        ]
    };
    let red = render(&mut g, blurred(RED, 40.0));
    let blue = render(&mut g, blurred(Rgba::new(0, 0, 255, 255), 40.0));
    assert_ne!(red, blue, "a new colour draws the pass again");
    assert_ne!(render(&mut g, blurred(RED, 60.0)), red, "a moved rect draws the pass again");
    assert_eq!(render(&mut g, blurred(RED, 40.0)), red);
    assert_eq!(render(&mut g, blurred(RED, 40.0)), red, "the kept texture gives the same bytes");
    let outer_red = render(&mut g, nested(RED));
    let outer_blue = render(&mut g, nested(Rgba::new(0, 0, 255, 255)));
    assert_ne!(outer_red, outer_blue, "an outer pass over a redrawn inner pass draws again");
    assert_eq!(render(&mut g, nested(RED)), outer_red);
}

#[test]
fn a_gradient_is_sampled_at_pixel_centres() {
    let Some(mut g) = gpu() else { return };
    assert_hard_stops_at_pixel_centres(&render(&mut g, hard_stops()));
}

/// Full-frame opacity layers inside each other, each with its own fill: more blend memory than vello reserves.
fn deep(depth: usize, c: Rgba) -> DisplayList {
    let full = rect(0.0, 0.0, 1024.0, 1024.0);
    let mut items = Vec::new();
    for _ in 0..depth {
        items.push(layer(LayerParams { opacity: 0.999, ..Default::default() }));
        items.push(fill(full, c));
    }
    items.extend((0..depth).map(|_| DisplayItem::PopLayer));
    DisplayList { width: 1024, height: 1024, background: WHITE, items }
}

#[test]
fn a_frame_that_needs_more_gpu_memory_is_drawn_again() {
    let Some(mut g) = gpu() else { return };
    let mut f = Frame::solid(1, 1, [0; 4]);
    g.render_into(&deep(40, RED), &mut f).expect("render");
    assert!(near(px(&f, 500, 500), [255, 0, 0, 255], 3), "first frame: {:?}", px(&f, 500, 500));
    g.render_into(&deep(40, Rgba::new(0, 0, 255, 255)), &mut f).expect("render");
    assert!(near(px(&f, 500, 500), [0, 0, 255, 255], 3), "the next frame is not the one before: {:?}", px(&f, 500, 500));
}
