//! Pages through the real cascade and layout, then the display list: borders, clipping and images.

use std::path::Path;
use ve_dom::Document;
use ve_layout::{LayoutEngine, TaffyLayout, Viewport, load_font_registry};
use ve_paint::{Brush, Clip, DisplayItem, DisplayList, ImageCache, build_display_list_with_files};
use ve_style::collect_style_sources;
use ve_style::typed::StyleEngine;

const PNG_1X1: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

fn list(html: &str) -> DisplayList {
    let doc = Document::parse(html);
    let mut engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    engine.set_viewport(400.0, 300.0);
    let styles = engine.resolve(&doc);
    let (fonts, _) = load_font_registry(engine.font_faces(), Path::new("."), Path::new("."));
    let images = ImageCache::without_files();
    let mut layout = TaffyLayout::new();
    layout.set_images(images.clone());
    let tree = layout.layout(&doc, &styles, &fonts, Viewport { width: 400.0, height: 300.0, scale: 1.0 }).unwrap();
    build_display_list_with_files(&doc, &tree, &styles, 400, 300, &Default::default(), images, 1.0)
}

#[test]
fn border_and_overflow_clip_reach_the_list() {
    let l = list(
        "<style>body{margin:0}#a{width:100px;height:100px;border:10px solid #0f0;overflow:hidden}#a i{display:block;width:200px;height:200px;background:red}</style><div id=a><i></i></div>",
    );
    assert!(l.items.iter().any(|i| matches!(i, DisplayItem::StrokeRect { width, .. } if *width == 10.0)), "{:?}", l.items);
    assert!(l.items.iter().any(|i| matches!(i, DisplayItem::PushLayer(p) if matches!(p.clip, Some(Clip::Rect { .. })))), "no overflow clip");
}

#[test]
fn border_radius_reaches_the_fill() {
    let l = list("<style>body{margin:0}#a{width:100px;height:100px;border-radius:50px;background:#00f}</style><div id=a></div>");
    assert!(l.items.iter().any(|i| matches!(i, DisplayItem::FillRect { radii, .. } if *radii == ve_paint::CornerRadii::circular(50.0))), "{:?}", l.items);
}

#[test]
fn border_style_alone_is_medium_wide() {
    let l = list("<style>body{margin:0}#a{width:100px;height:100px;border-style:solid;border-color:#f00}</style><div id=a></div>");
    assert!(l.items.iter().any(|i| matches!(i, DisplayItem::StrokeRect { width, .. } if *width == 3.0)), "{:?}", l.items);
}

#[test]
fn one_sided_border_paints_one_bar() {
    let l = list("<style>body{margin:0}#a{width:100px;height:50px;border-bottom:4px solid #f00}</style><div id=a></div>");
    let bars: Vec<_> =
        l.items.iter().filter_map(|i| if let DisplayItem::FillRect { rect, brush: Brush::Solid(_), .. } = i { Some(*rect) } else { None }).collect();
    assert_eq!(bars.len(), 1, "{bars:?}");
    assert_eq!((bars[0].w, bars[0].h), (100.0, 4.0));
}

#[test]
fn img_takes_its_file_size_and_follows_the_ratio() {
    let svg = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='50' height='20'><rect width='50' height='20'/></svg>";
    let l = list(&format!("<style>body{{margin:0}}</style><img id=a src=\"{svg}\"><img id=b src=\"{svg}\" style=\"width:100px\">"));
    let sizes: Vec<_> = l.items.iter().filter_map(|i| if let DisplayItem::Svg { rect, .. } = i { Some((rect.w, rect.h)) } else { None }).collect();
    assert_eq!(sizes, vec![(50.0, 20.0), (100.0, 40.0)]);
}

#[test]
fn raster_img_cover_overflows_and_clips() {
    let l = list(&format!("<style>body{{margin:0}}img{{display:block;width:100px;height:50px;object-fit:cover}}</style><img src=\"{PNG_1X1}\">"));
    let Some(DisplayItem::Picture { clip, dest, repeat_x, .. }) = l.items.iter().find(|i| matches!(i, DisplayItem::Picture { .. })) else {
        panic!("no image item: {:?}", l.items)
    };
    assert_eq!((clip.w, clip.h), (100.0, 50.0));
    assert_eq!((dest.w, dest.h, dest.y), (100.0, 100.0, -25.0));
    assert!(!repeat_x);
}

#[test]
fn background_size_position_and_repeat() {
    let l = list(&format!(
        "<style>body{{margin:0}}#a{{width:100px;height:60px;background:url({PNG_1X1}) right bottom / 20px 10px repeat-x}}</style><div id=a></div>"
    ));
    let Some(DisplayItem::Picture { dest, repeat_x, repeat_y, .. }) = l.items.iter().find(|i| matches!(i, DisplayItem::Picture { .. })) else {
        panic!("no image item: {:?}", l.items)
    };
    assert_eq!((dest.x, dest.y, dest.w, dest.h), (80.0, 50.0, 20.0, 10.0));
    assert!(*repeat_x && !*repeat_y);
}

#[test]
fn gradient_over_url_keeps_both_layers() {
    let l = list(&format!(
        "<style>body{{margin:0}}#a{{width:100px;height:60px;background-image:linear-gradient(red,blue),url({PNG_1X1});background-size:auto,cover}}</style><div id=a></div>"
    ));
    let image_at = l.items.iter().position(|i| matches!(i, DisplayItem::Picture { .. })).expect("image");
    let grad_at = l.items.iter().position(|i| matches!(i, DisplayItem::FillRect { brush: Brush::Linear { .. }, .. })).expect("gradient");
    assert!(image_at < grad_at, "the first layer paints last");
}

#[test]
fn a_minified_background_image_is_drawn_from_its_mip_level() {
    const PNG_4X4: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAYAAACp8Z5+AAAAEklEQVR4nGP4z8DwHxkzkC4AADxAH+HggXe0AAAAAElFTkSuQmCC";
    let size = |css: &str| {
        let l = list(&format!("<style>body{{margin:0}}div{{width:40px;height:40px;background:url({PNG_4X4});{css}}}</style><div></div>"));
        l.items
            .iter()
            .find_map(|i| match i {
                DisplayItem::Picture { image, .. } => Some((image.width, image.height)),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(size("background-size:1px 1px"), (1, 1));
    assert_eq!(size("background-size:2px 2px"), (2, 2));
    assert_eq!(size("background-size:2px 3px"), (4, 4), "the level must stay at least the target in both axes");
    assert_eq!(size("background-size:4px 4px"), (4, 4));
}

#[test]
fn text_shadows_paint_behind_the_glyphs_last_one_first() {
    let l = list("<style>body{margin:0}#a{text-shadow:1px 2px #f00, 3px 4px 6px #00f}</style><div id=a>hi</div>");
    let order: Vec<_> = l
        .items
        .iter()
        .filter_map(|i| match i {
            DisplayItem::PushLayer(p) => Some(format!("layer {:?} {}", &p.transform.0[4..], p.filters.len())),
            DisplayItem::Text { brush: Brush::Solid(c), .. } => Some(format!("text {} {}", c.r, c.b)),
            _ => None,
        })
        .collect();
    assert_eq!(order, ["layer [3.0, 4.0] 1", "text 0 255", "layer [1.0, 2.0] 0", "text 255 0", "text 0 0"]);
}

#[test]
fn background_clip_text_masks_the_background_with_the_glyphs() {
    let l = list("<style>body{margin:0}#a{background:#f00;background-clip:text;color:transparent}</style><div id=a>hi</div>");
    let order: Vec<_> = l
        .items
        .iter()
        .map(|i| match i {
            DisplayItem::PushLayer(p) => format!("{:?}", p.blend),
            DisplayItem::PopLayer => "pop".into(),
            DisplayItem::FillRect { .. } => "fill".into(),
            DisplayItem::Text { .. } => "text".into(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(order, ["Normal", "fill", "DestinationIn", "text", "pop", "pop"]);
}
