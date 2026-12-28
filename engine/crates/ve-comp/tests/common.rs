#![allow(dead_code)]
use std::sync::Arc;
use ve_layout::{GlyphRun, PositionedGlyph, Rect};
use ve_paint::*;
use ve_style::{ColorFunction, Rgba};

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

pub fn font_bytes() -> Option<Arc<Vec<u8>>> {
    for p in [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ] {
        if let Ok(b) = std::fs::read(p) {
            return Some(Arc::new(b));
        }
    }
    None
}

pub fn glyph_run(font: &[u8], text: &str, x: f32, baseline: f32, size: f32, blob_id: u64) -> GlyphRun {
    use skrifa::MetadataProvider;
    let f = skrifa::FontRef::new(font).expect("font parses");
    let cmap = f.charmap();
    let metrics = f.glyph_metrics(skrifa::instance::Size::new(size), skrifa::instance::LocationRef::default());
    let mut pen = x;
    let mut glyphs = Vec::new();
    for ch in text.chars() {
        let gid = cmap.map(ch).unwrap_or_default();
        glyphs.push(PositionedGlyph { id: gid.to_u32(), x: pen, y: baseline });
        pen += metrics.advance_width(gid).unwrap_or(size * 0.5);
    }
    GlyphRun::new(ve_layout::FontRef { blob_id, index: 0 }, size, glyphs)
}

pub fn px(frame: &ve_encode::Frame, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * frame.width + x) * 4) as usize;
    [frame.data[i], frame.data[i + 1], frame.data[i + 2], frame.data[i + 3]]
}

pub fn near(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= tol)
}

pub const WHITE: Rgba = Rgba { r: 255, g: 255, b: 255, a: 255 };
pub const RED: Rgba = Rgba { r: 255, g: 0, b: 0, a: 255 };

/// 1080p: 50 rounded rects (gradients, some shadows), 20 text lines when a font is given, an optional blur layer.
pub fn bench_scene(shift: f32, with_filter: bool, font: Option<&[u8]>) -> DisplayList {
    let mut items = Vec::new();
    for i in 0..50 {
        let (col, row) = (i % 10, i / 10);
        let r = rect(60.0 + col as f32 * 185.0 + shift, 60.0 + row as f32 * 190.0, 160.0, 150.0);
        let c = Rgba::new((i * 5) as u8, (255 - i * 4) as u8, 120, 255);
        let radii = CornerRadii::circular(16.0);
        if i % 7 == 0 {
            items.push(DisplayItem::BoxShadow { rect: r, radii, dx: 0.0, dy: 8.0, blur: 24.0, spread: 0.0, color: Rgba::new(0, 0, 0, 90), inset: false });
        }
        let brush = if i % 5 == 0 {
            Brush::Linear {
                start: (r.x, r.y),
                end: (r.x + r.w, r.y + r.h),
                stops: vec![GradientStop { offset: 0.0, color: c }, GradientStop { offset: 1.0, color: Rgba::new(255, 255, 255, 255) }],
                repeat: false,
            }
        } else {
            Brush::Solid(c)
        };
        items.push(DisplayItem::FillRect { rect: r, radii, brush });
    }
    if let Some(font) = font {
        for line in 0..20 {
            let run = glyph_run(font, "The quick brown fox jumps over the lazy dog", 80.0, 100.0 + line as f32 * 48.0, 28.0, 1);
            items.push(DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(10, 10, 10, 255)), stroke: None });
        }
    }
    if with_filter {
        items.push(DisplayItem::PushLayer(LayerParams { filters: vec![Filter::Blur(12.0)], ..Default::default() }));
        items.push(DisplayItem::FillRect {
            rect: rect(700.0, 400.0, 500.0, 300.0),
            radii: CornerRadii::default(),
            brush: Brush::Solid(Rgba::new(255, 0, 80, 255)),
        });
        items.push(DisplayItem::PopLayer);
    }
    DisplayList { width: 1920, height: 1080, background: WHITE, items }
}

fn fillr(r: Rect, c: Rgba) -> DisplayItem {
    DisplayItem::FillRect { rect: r, radii: CornerRadii::default(), brush: Brush::Solid(c) }
}

fn layer(p: LayerParams) -> DisplayItem {
    DisplayItem::PushLayer(p)
}

/// Rects, then a layer that filters what is under `rect`, partly off the canvas.
pub fn backdrop(color: Rgba, opacity: f32) -> Vec<DisplayItem> {
    let b = Backdrop {
        filters: vec![Filter::Blur(7.0), Filter::Matrix(ColorFunction::Saturate.matrix(2.0))],
        rect: rect(60.0, 40.0, 240.0, 150.0),
        radii: CornerRadii::default(),
    };
    vec![
        fillr(rect(30.0, 20.0, 80.0, 200.0), color),
        fillr(rect(140.0, 90.0, 100.0, 20.0), Rgba::new(250, 220, 0, 255)),
        layer(LayerParams { opacity, backdrop: Some(b), backdrop_root: true, ..Default::default() }),
        fillr(rect(80.0, 60.0, 40.0, 40.0), Rgba::new(255, 255, 255, 90)),
        DisplayItem::PopLayer,
    ]
}

fn round(r: f32) -> CornerRadii {
    CornerRadii::circular(r)
}

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff3366"/><stop offset="1" stop-color="#3366ff" stop-opacity="0.6"/></linearGradient></defs><rect x="10" y="10" width="100" height="100" rx="18" fill="url(#g)" stroke="#102030" stroke-width="5"/><circle cx="60" cy="60" r="28" fill="#fff" fill-opacity="0.8"/><path d="M20 100 Q60 20 100 100" fill="none" stroke="#000" stroke-width="3" stroke-dasharray="6 4"/></svg>"##;

/// Small scenes on a 256x256 canvas, one per feature, that both compositors draw. Text is not here (it needs a font).
pub fn parity_cases() -> Vec<(&'static str, Vec<DisplayItem>)> {
    let blue = Rgba::new(20, 60, 220, 255);
    let ink = Rgba::new(0, 0, 0, 255);
    let stops = |a: Rgba, b: Rgba| vec![GradientStop { offset: 0.0, color: a }, GradientStop { offset: 1.0, color: b }];
    let box_ = rect(88.0, 88.0, 80.0, 80.0);
    let blur_of = |sigma: f32| {
        vec![layer(LayerParams { filters: vec![Filter::Blur(sigma)], ..Default::default() }), fillr(rect(78.0, 78.0, 100.0, 100.0), RED), DisplayItem::PopLayer]
    };
    vec![
        ("rounded fill", vec![DisplayItem::FillRect { rect: rect(40.0, 40.0, 176.0, 176.0), radii: round(40.0), brush: Brush::Solid(RED) }]),
        (
            "linear gradient",
            vec![DisplayItem::FillRect {
                rect: rect(20.0, 20.0, 216.0, 216.0),
                radii: round(24.0),
                brush: Brush::Linear { start: (20.0, 20.0), end: (236.0, 236.0), stops: stops(RED, blue), repeat: false },
            }],
        ),
        (
            "radial gradient",
            vec![DisplayItem::FillRect {
                rect: rect(20.0, 20.0, 216.0, 216.0),
                radii: CornerRadii::default(),
                brush: Brush::Radial { center: (128.0, 128.0), radius: 100.0, ratio: 0.6, stops: stops(Rgba::new(255, 255, 0, 255), blue), repeat: false },
            }],
        ),
        ("stroke", vec![DisplayItem::StrokeRect { rect: rect(40.0, 40.0, 176.0, 176.0), radii: round(30.0), width: 12.0, brush: Brush::Solid(blue) }]),
        (
            "opacity",
            vec![
                fillr(rect(40.0, 40.0, 100.0, 100.0), blue),
                layer(LayerParams { opacity: 0.5, ..Default::default() }),
                fillr(rect(90.0, 90.0, 120.0, 120.0), RED),
                fillr(rect(60.0, 120.0, 100.0, 100.0), ink),
                DisplayItem::PopLayer,
            ],
        ),
        (
            "transform",
            vec![
                layer(LayerParams { transform: Affine([0.8, 0.46, -0.46, 0.8, 90.0, 10.0]), ..Default::default() }),
                DisplayItem::FillRect { rect: rect(20.0, 20.0, 120.0, 90.0), radii: round(12.0), brush: Brush::Solid(RED) },
                DisplayItem::PopLayer,
            ],
        ),
        (
            "clip rect and path",
            vec![
                layer(LayerParams { clip: Some(Clip::Rect { rect: rect(20.0, 20.0, 100.0, 100.0), radii: round(30.0) }), ..Default::default() }),
                fillr(rect(0.0, 0.0, 256.0, 256.0), RED),
                DisplayItem::PopLayer,
                layer(LayerParams { clip: Some(Clip::Path("M 128 140 A 55 55 0 1 0 238 140 A 55 55 0 1 0 128 140 Z".into())), ..Default::default() }),
                fillr(rect(0.0, 0.0, 256.0, 256.0), blue),
                DisplayItem::PopLayer,
            ],
        ),
        (
            "multiply and screen",
            vec![
                fillr(rect(0.0, 0.0, 256.0, 256.0), Rgba::new(128, 160, 200, 255)),
                layer(LayerParams { blend: BlendMode::Multiply, ..Default::default() }),
                fillr(rect(20.0, 20.0, 120.0, 120.0), RED),
                DisplayItem::PopLayer,
                layer(LayerParams { blend: BlendMode::Screen, ..Default::default() }),
                fillr(rect(100.0, 100.0, 120.0, 120.0), blue),
                DisplayItem::PopLayer,
            ],
        ),
        ("blur sigma 1.5", blur_of(1.5)),
        ("blur sigma 6", blur_of(6.0)),
        ("blur sigma 24", blur_of(24.0)),
        (
            "drop shadow",
            vec![
                layer(LayerParams {
                    filters: vec![Filter::DropShadow { dx: 14.0, dy: 10.0, sigma: 8.0, color: Rgba::new(0, 0, 0, 200) }],
                    ..Default::default()
                }),
                DisplayItem::FillRect { rect: rect(50.0, 50.0, 110.0, 110.0), radii: round(20.0), brush: Brush::Solid(RED) },
                DisplayItem::PopLayer,
            ],
        ),
        (
            "outer box shadow",
            vec![
                DisplayItem::BoxShadow {
                    rect: box_,
                    radii: round(16.0),
                    dx: 6.0,
                    dy: 10.0,
                    blur: 28.0,
                    spread: 4.0,
                    color: Rgba::new(0, 0, 0, 220),
                    inset: false,
                },
                DisplayItem::FillRect { rect: box_, radii: round(16.0), brush: Brush::Solid(Rgba::new(240, 240, 240, 255)) },
            ],
        ),
        (
            "inset box shadow",
            vec![
                DisplayItem::FillRect { rect: rect(48.0, 48.0, 160.0, 160.0), radii: round(24.0), brush: Brush::Solid(Rgba::new(240, 240, 240, 255)) },
                DisplayItem::BoxShadow {
                    rect: rect(48.0, 48.0, 160.0, 160.0),
                    radii: round(24.0),
                    dx: 4.0,
                    dy: 8.0,
                    blur: 24.0,
                    spread: 2.0,
                    color: Rgba::new(0, 0, 0, 200),
                    inset: true,
                },
            ],
        ),
        (
            "translucent blur",
            vec![
                layer(LayerParams { filters: vec![Filter::Blur(9.0)], ..Default::default() }),
                fillr(rect(50.0, 50.0, 150.0, 150.0), Rgba::new(40, 200, 90, 60)),
                DisplayItem::PopLayer,
            ],
        ),
        (
            "colour functions on translucent",
            vec![
                layer(LayerParams {
                    filters: vec![Filter::Matrix(ColorFunction::Saturate.matrix(2.0)), Filter::Blur(6.0), Filter::Matrix(ColorFunction::Invert.matrix(1.0))],
                    ..Default::default()
                }),
                fillr(rect(50.0, 50.0, 150.0, 150.0), Rgba::new(40, 200, 90, 120)),
                DisplayItem::PopLayer,
            ],
        ),
        (
            "nested filter in opacity",
            vec![
                layer(LayerParams { opacity: 0.5, ..Default::default() }),
                layer(LayerParams {
                    filters: vec![Filter::Blur(5.0)],
                    clip: Some(Clip::Rect { rect: rect(0.0, 0.0, 150.0, 256.0), radii: CornerRadii::default() }),
                    ..Default::default()
                }),
                fillr(rect(60.0, 60.0, 128.0, 128.0), RED),
                DisplayItem::PopLayer,
                DisplayItem::PopLayer,
            ],
        ),
        ("translucent backdrop", backdrop(RED, 1.0)),
        (
            "backdrop in a root",
            [
                vec![
                    layer(LayerParams { opacity: 0.8, backdrop_root: true, ..Default::default() }),
                    fillr(rect(0.0, 100.0, 256.0, 40.0), Rgba::new(40, 200, 90, 255)),
                ],
                backdrop(RED, 0.9),
                vec![DisplayItem::PopLayer],
            ]
            .concat(),
        ),
        ("inline svg", vec![DisplayItem::Svg { node: ve_dom::NodeId(0), rect: rect(40.0, 40.0, 120.0, 120.0), markup: SVG.into() }]),
        ("perspective card", card(40.0, 1.0, Affine::IDENTITY)),
        ("perspective card behind the eye", card(75.0, 0.6, Affine([0.9, 0.2, -0.2, 0.9, 20.0, -10.0]))),
        (
            "rotated canvas pixels",
            vec![
                layer(LayerParams { transform: Affine([0.8, 0.5, -0.5, 0.8, 110.0, -20.0]), ..Default::default() }),
                DisplayItem::Image { node: ve_dom::NodeId(0), rect: rect(30.0, 40.0, 150.0, 100.0), image: checker(), pixelated: false },
                DisplayItem::PopLayer,
            ],
        ),
        ("pixelated canvas", vec![DisplayItem::Image { node: ve_dom::NodeId(0), rect: rect(10.0, 10.0, 224.0, 216.0), image: checker(), pixelated: true }]),
    ]
}

/// A 16x8 premultiplied checker of red and half-transparent blue.
pub fn checker() -> Arc<RasterImage> {
    let rgba = (0..16 * 8).flat_map(|i| if (i % 16 / 2 + i / 16 / 2) % 2 == 0 { [255, 0, 0, 255] } else { [0, 0, 128, 128] }).collect();
    Arc::new(RasterImage { width: 16, height: 8, serial: 77, rgba })
}

/// A rounded card turned `deg` about y under `perspective(160px)` about the canvas centre, inside a 2D `parent` transform.
pub fn card(deg: f64, opacity: f32, parent: Affine) -> Vec<DisplayItem> {
    use ve_paint::transform3d::Mat4;
    let m = Mat4::translate(128.0, 128.0, 0.0)
        .mul(&Mat4::perspective(160.0))
        .mul(&Mat4::rotate3d(0.0, 1.0, 0.0, deg.to_radians()))
        .mul(&Mat4::translate(-128.0, -128.0, 0.0));
    let bounds = rect(40.0, 60.0, 176.0, 136.0);
    vec![
        layer(LayerParams { transform: parent, ..Default::default() }),
        layer(LayerParams { opacity, projection: Some(Projection { matrix: m.flatten().0, bounds }), ..Default::default() }),
        DisplayItem::FillRect { rect: rect(48.0, 68.0, 160.0, 120.0), radii: round(18.0), brush: Brush::Solid(Rgba::new(20, 60, 220, 255)) },
        fillr(rect(70.0, 90.0, 60.0, 30.0), RED),
        DisplayItem::PopLayer,
        DisplayItem::PopLayer,
    ]
}

/// Two colours that meet at 10.4 px, across and down: pixel 10 has its centre past the edge and its corner before it.
pub fn hard_stops() -> Vec<DisplayItem> {
    let stops = |edge: f32| {
        let (a, b) = (Rgba::new(255, 0, 0, 255), Rgba::new(0, 0, 255, 255));
        [(0.0, a), (edge, a), (edge, b), (1.0, b)].map(|(offset, color)| GradientStop { offset, color }).to_vec()
    };
    let item = |rect, brush| DisplayItem::FillRect { rect, radii: CornerRadii::default(), brush };
    vec![
        item(rect(0.0, 0.0, 40.0, 40.0), Brush::Linear { start: (0.0, 0.0), end: (40.0, 0.0), stops: stops(0.26), repeat: false }),
        item(rect(0.0, 50.0, 40.0, 40.0), Brush::Linear { start: (0.0, 50.0), end: (0.0, 90.0), stops: stops(0.26), repeat: false }),
        item(rect(60.0, 0.0, 40.0, 40.0), Brush::Radial { center: (60.0, 20.5), radius: 40.0, ratio: 1.0, stops: stops(0.26), repeat: false }),
    ]
}

pub fn assert_hard_stops_at_pixel_centres(f: &ve_encode::Frame) {
    let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    for (what, before, after) in [("across", (9, 20), (10, 20)), ("down", (20, 59), (20, 60)), ("radial", (69, 20), (70, 20))] {
        assert_eq!((px(f, before.0, before.1), px(f, after.0, after.1)), (red, blue), "{what}");
    }
}
