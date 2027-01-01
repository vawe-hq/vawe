mod common;
use common::*;
use ve_comp::{Compositor, CpuCompositor};
use ve_paint::*;
use ve_style::Rgba;

#[test]
fn cpu_draws_fill_opacity_and_text() {
    let mut c = CpuCompositor::new();
    let items = vec![
        DisplayItem::FillRect { rect: rect(10.0, 10.0, 50.0, 50.0), radii: CornerRadii::default(), brush: Brush::Solid(RED) },
        DisplayItem::PushLayer(LayerParams { opacity: 0.5, ..Default::default() }),
        DisplayItem::FillRect { rect: rect(100.0, 10.0, 50.0, 50.0), radii: CornerRadii::default(), brush: Brush::Solid(RED) },
        DisplayItem::PopLayer,
    ];
    let f = c.render(&DisplayList { width: 200, height: 100, background: WHITE, items }).unwrap();
    assert_eq!(px(&f, 30, 30), [255, 0, 0, 255]);
    assert!(near(px(&f, 120, 30), [255, 128, 128, 255], 3), "{:?}", px(&f, 120, 30));
    assert_eq!(px(&f, 190, 90), [255, 255, 255, 255]);

    let Some(font) = font_bytes() else { return };
    c.insert_font(3, font.clone(), 0);
    let run = glyph_run(&font, "Hi", 10.0, 80.0, 60.0, 3);
    let dl = DisplayList {
        width: 200,
        height: 100,
        background: WHITE,
        items: vec![DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(0, 0, 0, 255)), stroke: None }],
    };
    let f = c.render(&dl).unwrap();
    assert!(f.data.chunks(4).filter(|p| p[0] < 128).count() > 200);
}

fn list(items: Vec<DisplayItem>) -> DisplayList {
    DisplayList { width: 256, height: 256, background: WHITE, items }
}

fn layer(p: LayerParams) -> DisplayItem {
    DisplayItem::PushLayer(p)
}

fn red_box(r: ve_layout::Rect) -> DisplayItem {
    DisplayItem::FillRect { rect: r, radii: CornerRadii::default(), brush: Brush::Solid(RED) }
}

#[test]
fn cpu_blur_and_drop_shadow() {
    let mut c = CpuCompositor::new();
    let items =
        vec![layer(LayerParams { filters: vec![Filter::Blur(8.0)], ..Default::default() }), red_box(rect(78.0, 78.0, 100.0, 100.0)), DisplayItem::PopLayer];
    let f = c.render(&list(items)).unwrap();
    assert!(near(px(&f, 128, 128), [255, 0, 0, 255], 4), "blur centre {:?}", px(&f, 128, 128));
    assert_eq!(px(&f, 5, 5), [255, 255, 255, 255]);
    let edge = px(&f, 78, 128);
    assert!(edge[1] > 100 && edge[1] < 160, "blur edge is about half: {edge:?}");

    let shadow = Filter::DropShadow { dx: 40.0, dy: 0.0, sigma: 0.0, color: Rgba::new(0, 0, 255, 255) };
    let items = vec![layer(LayerParams { filters: vec![shadow], ..Default::default() }), red_box(rect(20.0, 90.0, 60.0, 60.0)), DisplayItem::PopLayer];
    let f = c.render(&list(items)).unwrap();
    assert_eq!(px(&f, 50, 120), [255, 0, 0, 255]);
    assert!(near(px(&f, 100, 120), [0, 0, 255, 255], 6), "shadow {:?}", px(&f, 100, 120));
    assert_eq!(px(&f, 200, 120), [255, 255, 255, 255]);

    let items = vec![
        layer(LayerParams { opacity: 0.5, ..Default::default() }),
        layer(LayerParams { filters: vec![Filter::Blur(2.0)], ..Default::default() }),
        red_box(rect(0.0, 0.0, 128.0, 128.0)),
        DisplayItem::PopLayer,
        DisplayItem::PopLayer,
        DisplayItem::FillRect { rect: rect(200.0, 200.0, 20.0, 20.0), radii: CornerRadii::default(), brush: Brush::Solid(Rgba::new(0, 255, 0, 255)) },
    ];
    let f = c.render(&list(items)).unwrap();
    assert!(near(px(&f, 50, 50), [255, 128, 128, 255], 4), "nested {:?}", px(&f, 50, 50));
    assert_eq!(px(&f, 210, 210), [0, 255, 0, 255]);
}

#[test]
fn cpu_large_blur_stays_fast_and_soft() {
    let mut c = CpuCompositor::new();
    let items =
        vec![layer(LayerParams { filters: vec![Filter::Blur(60.0)], ..Default::default() }), red_box(rect(100.0, 100.0, 56.0, 56.0)), DisplayItem::PopLayer];
    let t = std::time::Instant::now();
    let f = c.render(&list(items)).unwrap();
    assert!(t.elapsed().as_millis() < 2000);
    let p = px(&f, 128, 128);
    assert!(p[0] == 255 && p[1] > 150 && p[1] < 250, "wide blur lightens the centre: {p:?}");
}

#[test]
fn cpu_inset_shadow_and_svg() {
    let mut c = CpuCompositor::new();
    let bx = rect(48.0, 48.0, 160.0, 160.0);
    let items = vec![
        DisplayItem::FillRect { rect: bx, radii: CornerRadii::default(), brush: Brush::Solid(Rgba::new(240, 240, 240, 255)) },
        DisplayItem::BoxShadow {
            rect: bx,
            radii: CornerRadii::default(),
            dx: 0.0,
            dy: 0.0,
            blur: 24.0,
            spread: 0.0,
            color: Rgba::new(0, 0, 0, 255),
            inset: true,
        },
    ];
    let f = c.render(&list(items)).unwrap();
    assert!(px(&f, 50, 128)[0] < 150, "inset shadow darkens the inner edge: {:?}", px(&f, 50, 128));
    assert!(px(&f, 128, 128)[0] > 230, "centre stays light: {:?}", px(&f, 128, 128));
    assert_eq!(px(&f, 20, 128), [255, 255, 255, 255], "nothing outside the box");

    let markup: std::sync::Arc<str> =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><circle cx="50" cy="50" r="40" fill="red" stroke="blue" stroke-width="6"/></svg>"#
            .into();
    let f = c.render(&list(vec![DisplayItem::Svg { node: ve_dom::NodeId(0), rect: rect(50.0, 50.0, 100.0, 100.0), markup }])).unwrap();
    assert_eq!(px(&f, 100, 100), [255, 0, 0, 255]);
    assert_eq!(px(&f, 52, 52), [255, 255, 255, 255]);
}

#[test]
fn cpu_motion_blur_averages_subframes() {
    let mut c = CpuCompositor::new();
    let frames: Vec<DisplayList> = (0..4)
        .map(|i| {
            list(vec![DisplayItem::FillRect {
                rect: rect(i as f32 * 16.0, 100.0, 64.0, 20.0),
                radii: CornerRadii::default(),
                brush: Brush::Solid(Rgba::new(0, 0, 0, 255)),
            }])
        })
        .collect();
    let mut out = ve_encode::Frame::solid(1, 1, [0; 4]);
    c.render_blurred(&frames, &mut out).unwrap();
    assert_eq!(px(&out, 50, 110), [0, 0, 0, 255], "covered by all four");
    assert!(near(px(&out, 5, 110), [191, 191, 191, 255], 2), "covered by one of four: {:?}", px(&out, 5, 110));
}

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

#[test]
fn cpu_bytes_do_not_depend_on_run_or_thread_count() {
    let mut lists: Vec<DisplayList> = parity_cases().into_iter().map(|(_, i)| list(i)).collect();
    lists.push(bench_scene(0.0, true, None));
    let hashes = |threads: u16| -> Vec<u64> {
        let mut c = CpuCompositor::new().with_threads(threads);
        lists.iter().map(|l| fnv(&c.render(l).unwrap().data)).collect()
    };
    let base = hashes(0);
    assert_eq!(base, hashes(0), "two runs, same compositor config");
    for threads in [1, 3, 8] {
        assert_eq!(base, hashes(threads), "{threads} threads");
    }
    let mut c = CpuCompositor::new();
    let a = c.render(&lists[3]).unwrap();
    c.render(&lists[8]).unwrap();
    assert_eq!(a, c.render(&lists[3]).unwrap(), "a reused compositor leaves no state behind");
}

#[test]
fn cpu_draws_pictures_tiled_clipped_and_in_svg() {
    let rgba = vec![255, 0, 0, 255, 0, 0, 255, 255];
    let image = std::sync::Arc::new(ve_image::RasterImage { id: 9001, width: 2, height: 1, rgba: std::sync::Arc::new(rgba) });
    let mut c = CpuCompositor::new();
    let item = |repeat_x| DisplayItem::Picture {
        clip: rect(0.0, 0.0, 100.0, 40.0),
        radii: CornerRadii::default(),
        image: image.clone(),
        dest: rect(10.0, 10.0, 20.0, 10.0),
        repeat_x,
        repeat_y: false,
        pixelated: false,
    };
    let f = c.render(&list(vec![item(false)])).unwrap();
    assert_eq!(px(&f, 12, 15), [255, 0, 0, 255], "left half red");
    assert_eq!(px(&f, 28, 15), [0, 0, 255, 255], "right half blue");
    assert_eq!(px(&f, 5, 15), [255, 255, 255, 255], "pad is not drawn outside the picture");
    assert_eq!(px(&f, 50, 15), [255, 255, 255, 255], "no repeat");
    let f = c.render(&list(vec![item(true)])).unwrap();
    assert!(near(px(&f, 55, 15), [255, 0, 0, 255], 20), "repeated along x: {:?}", px(&f, 55, 15));
    assert_eq!(px(&f, 5, 15)[1], 0, "repeat reaches back to the clip edge");
    assert_eq!(px(&f, 50, 35), [255, 255, 255, 255], "not repeated along y");

    let markup: std::sync::Arc<str> = r##"<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><defs><pattern id="p" width="20" height="20" patternUnits="userSpaceOnUse"><rect width="10" height="20" fill="#00ff00"/></pattern></defs><rect width="80" height="40" fill="url(#p)"/></svg>"##.into();
    let f = c.render(&list(vec![DisplayItem::Svg { node: ve_dom::NodeId(0), rect: rect(20.0, 20.0, 80.0, 40.0), markup }])).unwrap();
    assert_eq!(px(&f, 25, 30), [0, 255, 0, 255], "pattern tile");
    assert_eq!(px(&f, 35, 30), [255, 255, 255, 255], "gap between tiles");
    assert_eq!(px(&f, 45, 30), [0, 255, 0, 255], "second tile");
}

fn render_error(items: Vec<DisplayItem>) -> String {
    CpuCompositor::new().render(&list(items)).expect_err("the render must fail").to_string()
}

#[test]
fn a_clip_with_no_area_hides_the_layer() {
    let clip = |d: &str| layer(LayerParams { clip: Some(Clip::Path(d.into())), ..Default::default() });
    let draw = |d: &str| {
        let items = vec![clip(d), red_box(rect(0.0, 0.0, 60.0, 60.0)), DisplayItem::PopLayer];
        CpuCompositor::new().render(&list(items)).unwrap()
    };
    assert_eq!(px(&draw("M0 0"), 30, 30), [255, 255, 255, 255]);
    let cells = draw("M0 0h20v20h-20zM40 40h20v20h-20z");
    assert_eq!([px(&cells, 10, 10), px(&cells, 50, 50)], [[255, 0, 0, 255]; 2]);
    assert_eq!(px(&cells, 30, 30), [255, 255, 255, 255]);
}

#[test]
fn cpu_fails_on_a_bad_clip_path() {
    let bad = layer(LayerParams { clip: Some(Clip::Path("M 0 0 L nope".into())), ..Default::default() });
    let msg = render_error(vec![bad, red_box(rect(10.0, 10.0, 50.0, 50.0)), DisplayItem::PopLayer]);
    assert!(msg.contains("clip-path"), "{msg}");
}

#[test]
fn cpu_fails_on_a_bad_svg_and_a_missing_font() {
    let svg = DisplayItem::Svg { node: ve_dom::NodeId(0), rect: rect(0.0, 0.0, 50.0, 50.0), markup: "<svg".into() };
    let msg = render_error(vec![svg]);
    assert!(msg.contains("svg"), "{msg}");
    let run = ve_layout::GlyphRun::new(ve_layout::FontRef { blob_id: 99, index: 0 }, 10.0, vec![ve_layout::PositionedGlyph { id: 1, x: 0.0, y: 0.0 }]);
    let text = DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(RED), stroke: None };
    let msg = render_error(vec![text]);
    assert!(msg.contains("font 99"), "{msg}");
}

#[test]
fn cpu_applies_variable_font_axes_to_the_outlines() {
    use skrifa::MetadataProvider;
    let Ok(bytes) = std::fs::read("/System/Library/Fonts/SFNS.ttf") else { return };
    let font = std::sync::Arc::new(bytes);
    let Ok(f) = skrifa::FontRef::new(&font) else { return };
    if f.axes().is_empty() {
        return;
    }
    let draw = |coords: Vec<i16>| {
        let mut c = CpuCompositor::new();
        c.insert_font(5, font.clone(), 0);
        let mut run = glyph_run(&font, "Hi", 10.0, 80.0, 70.0, 5);
        run.normalized_coords = coords;
        let items = vec![DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(0, 0, 0, 255)), stroke: None }];
        c.render(&DisplayList { width: 200, height: 100, background: WHITE, items }).unwrap()
    };
    let ink = |f: &ve_encode::Frame| f.data.chunks(4).filter(|p| p[0] < 128).count();
    let (regular, heavy) = (draw(vec![]), draw(vec![16384, 0, 0, 0, 0].into_iter().take(f.axes().len()).collect()));
    assert!(ink(&heavy) != ink(&regular), "the axis coordinates must change the outlines");
}

#[test]
fn cpu_draws_elliptical_corners_as_ellipses() {
    let mut c = CpuCompositor::new();
    let radii = CornerRadii { top_left: Corner { x: 80.0, y: 20.0 }, ..CornerRadii::default() };
    let items = vec![DisplayItem::FillRect { rect: rect(20.0, 20.0, 200.0, 100.0), radii, brush: Brush::Solid(RED) }];
    let f = c.render(&list(items)).unwrap();
    assert_eq!(px(&f, 26, 26), [255, 255, 255, 255], "outside the ellipse, inside the circle of radius 20");
    assert_eq!(px(&f, 40, 30), [255, 0, 0, 255]);
    assert_eq!(px(&f, 120, 21), [255, 0, 0, 255]);
    assert_eq!(px(&f, 21, 119), [255, 0, 0, 255], "the other corners stay square");
}

#[test]
fn cpu_projects_a_perspective_layer_and_clips_what_is_behind_the_eye() {
    let mut c = CpuCompositor::new();
    let f = c.render(&list(card(40.0, 1.0, Affine::IDENTITY))).unwrap();
    assert!(near(px(&f, 128, 160), [20, 60, 220, 255], 2), "card centre: {:?}", px(&f, 128, 160));
    assert_eq!(px(&f, 128, 20), [255, 255, 255, 255], "above the card");
    let left = (0..256).find(|x| px(&f, *x, 128) != [255, 255, 255, 255]).unwrap();
    let right = (0..256).rev().find(|x| px(&f, *x, 128) != [255, 255, 255, 255]).unwrap();
    assert!(128 - left > right - 128, "rotateY turns the left side toward the eye, so it is larger: {left}..{right}");
    c.render(&list(card(75.0, 0.6, Affine([0.9, 0.2, -0.2, 0.9, 20.0, -10.0])))).unwrap();
}

#[test]
fn cpu_samples_a_gradient_at_pixel_centres() {
    assert_hard_stops_at_pixel_centres(&CpuCompositor::new().render(&list(hard_stops())).unwrap());
}
