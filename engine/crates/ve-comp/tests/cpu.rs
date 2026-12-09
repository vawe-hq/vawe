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
    let dl = DisplayList { width: 200, height: 100, background: WHITE, items: vec![DisplayItem::Text { node: ve_dom::NodeId(0), run, brush: Brush::Solid(Rgba::new(0, 0, 0, 255)) }] };
    let f = c.render(&dl).unwrap();
    assert!(f.data.chunks(4).filter(|p| p[0] < 128).count() > 200);
}
