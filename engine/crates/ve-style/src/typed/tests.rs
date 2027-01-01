use std::path::Path;

use ve_dom::Document;

use super::*;
use crate::{Rgba, collect_style_sources};

fn resolve(html: &str) -> (Document, StyleMap) {
    let doc = Document::parse(html);
    let map = StyleEngine::new(collect_style_sources(&doc, Path::new("."))).resolve(&doc);
    (doc, map)
}

fn of<'a>(doc: &Document, map: &'a StyleMap, id: &str) -> &'a ComputedStyle {
    map.get(doc.get_element_by_id(id).unwrap()).unwrap()
}

#[test]
fn border_shorthand_reaches_every_side() {
    let (doc, map) = resolve("<style>#a{border:2px solid #ff0000}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!([s.border_top_width(), s.border_right_width(), s.border_bottom_width(), s.border_left_width()], [2.0; 4]);
    assert_eq!(s.border_left_style(), BorderStyle::Solid);
    assert_eq!(s.resolve_color(s.border_bottom_color()), Rgba::new(255, 0, 0, 255));
    assert!(s.unsupported().is_empty());
}

#[test]
fn clip_path_takes_svg_path_data_as_written() {
    let (doc, map) = resolve(
        "<style>#a{clip-path:path(\"M0 0h41v41H-41z\")}#b{clip-path:PATH( nonzero , 'M0 0')}#c{clip-path:path(evenodd,'M0 0h9v9z')}#d{clip-path:path('M0 0 L nope')}#e{clip-path:path('')}</style><body><i id=a></i><i id=b></i><i id=c></i><i id=d></i><i id=e></i>",
    );
    let path = |id: &str| of(&doc, &map, id).clip_path().clone();
    assert_eq!(path("a"), Some(ClipPath::Path("M0 0h41v41H-41z".into())));
    assert_eq!(path("b"), Some(ClipPath::Path("M0 0".into())));
    for refused in ["c", "d", "e"] {
        assert_eq!(path(refused), None, "{refused}");
        assert_eq!(of(&doc, &map, refused).unsupported().len(), 1, "{refused}");
    }
}

#[test]
fn border_width_without_a_style_is_zero() {
    let (doc, map) = resolve("<style>#a{border-width:4px}</style><body><div id=a>");
    assert_eq!(of(&doc, &map, "a").border_top_width(), 0.0);
}

#[test]
fn border_colour_defaults_to_currentcolor() {
    let (doc, map) = resolve("<style>#a{color:#00ff00;border:1px solid}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.resolve_color(s.border_top_color()), Rgba::new(0, 255, 0, 255));
}

#[test]
fn radius_and_overflow_shorthands() {
    let (doc, map) = resolve("<style>#a{border-radius:4px 8px;overflow:hidden auto}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.border_top_left_radius().x, LengthPercentage::px(4.0));
    assert_eq!(s.border_top_right_radius().x, LengthPercentage::px(8.0));
    assert_eq!(s.border_bottom_right_radius().x, LengthPercentage::px(4.0));
    assert_eq!((s.overflow_x(), s.overflow_y()), (Overflow::Hidden, Overflow::Auto));
}

#[test]
fn calc_keeps_the_pixel_and_the_percent_part() {
    let (doc, map) = resolve("<style>#a{font-size:10px;width:calc(50% - 2em);padding-left:calc(10px + 5%)}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.width(), Size::Lp(LengthPercentage { px: -20.0, percent: 50.0 }));
    assert_eq!(s.padding_left(), LengthPercentage { px: 10.0, percent: 5.0 });
    assert_eq!(s.padding_left().resolve(200.0), 20.0);
}

#[test]
fn margin_shorthand_forms() {
    let (doc, map) = resolve("<style>#a{margin:1px 2px 3px}#b{margin:0 auto}</style><body><div id=a><div id=b>");
    let a = of(&doc, &map, "a");
    assert_eq!(a.margin_left(), LengthPercentageAuto::Lp(LengthPercentage::px(2.0)));
    assert_eq!(a.margin_bottom(), LengthPercentageAuto::Lp(LengthPercentage::px(3.0)));
    assert_eq!(of(&doc, &map, "b").margin_right(), LengthPercentageAuto::Auto);
}

#[test]
fn font_shorthand_expands() {
    let (doc, map) = resolve("<style>#a{font:italic 700 20px/1.5 \"Hanken Grotesk\", sans-serif}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!((s.font_style(), s.font_weight(), s.font_size()), (FontStyle::Italic, 700.0, 20.0));
    assert_eq!(s.line_height(), LineHeight::Number(1.5));
    assert_eq!(s.font_family(), &["Hanken Grotesk".to_string(), "sans-serif".to_string()]);
    assert!(s.unsupported().is_empty());
}

#[test]
fn inherit_initial_and_unset() {
    let (doc, map) = resolve(
        "<style>body{color:#112233;font-size:20px}#a{color:inherit;width:inherit}#b{color:initial}</style><body><div id=wrap style='width:50px'><div id=a></div></div><div id=b>",
    );
    assert_eq!(of(&doc, &map, "a").color(), Rgba::new(17, 34, 51, 255));
    assert_eq!(of(&doc, &map, "a").width(), Size::Lp(LengthPercentage::px(50.0)));
    assert_eq!(of(&doc, &map, "b").color(), Rgba::BLACK);
}

#[test]
fn custom_properties_and_vh_units() {
    let (doc, map) = resolve("<html style='--k: 12px'><style>#a{width:calc(var(--k) * 2);height:10vh}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.width(), Size::Lp(LengthPercentage::px(24.0)));
    assert_eq!(s.height(), Size::Lp(LengthPercentage::px(108.0)));
}

#[test]
fn a_custom_property_keeps_the_text_the_author_wrote() {
    let (doc, map) = resolve(
        "<style>/* é😀 { */ @media screen { .\u{1F600}x{} #a { --hex: #FFFFFF; /* a; b */ --num:  0.50 ; color: var(--hex); --s: 'a;}b' } }\n#b{--imp:#ffcc00 !important;--imp:#112233}#c{--n:#ffffff;&:hover{--n:red}}</style><body><div id=a></div><div id=b></div><div id=c>",
    );
    let a = of(&doc, &map, "a");
    assert_eq!([a.custom("--hex"), a.custom("--num"), a.custom("--s")], [Some("#FFFFFF"), Some("0.50"), Some("'a;}b'")]);
    assert_eq!(a.color(), Rgba::new(255, 255, 255, 255));
    assert_eq!(of(&doc, &map, "b").custom("--imp"), Some("#ffcc00"));
    assert_eq!(of(&doc, &map, "c").custom("--n"), Some("#fff"), "a block with nested rules keeps the printed text");
}

#[test]
fn transform_properties_are_typed() {
    let (doc, map) =
        resolve("<style>#a{font-size:10px;transform:translate(-50%, 1em) rotate(90deg) scale(2);translate:5px 6px;rotate:10deg}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.transform()[0], TransformOp::Translate { x: LengthPercentage::percent(-50.0), y: LengthPercentage::px(10.0) });
    assert_eq!(s.transform()[2], TransformOp::Scale { x: 2.0, y: 2.0 });
    assert_eq!(s.translate(), Some((LengthPercentage::px(5.0), LengthPercentage::px(6.0), 0.0)));
    assert!((s.rotate().unwrap().angle - 10f32.to_radians()).abs() < 1e-6);
}

#[test]
fn three_d_transforms_and_their_properties_are_typed() {
    let (doc, map) = resolve(
        "<style>#a{transform:perspective(500px) rotateY(30deg) translateZ(2em) scale3d(1,2,3) matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,4,5,6,1);perspective:800px;perspective-origin:left 25%;transform-style:preserve-3d;backface-visibility:hidden;font-size:10px}</style><body><div id=a>",
    );
    let s = of(&doc, &map, "a");
    assert!(s.unsupported().is_empty(), "{:?}", s.unsupported());
    assert_eq!(s.transform()[0], TransformOp::Perspective(500.0));
    assert_eq!(s.transform()[1], TransformOp::Rotate3d { x: 0.0, y: 1.0, z: 0.0, angle: 30f32.to_radians() });
    assert_eq!(s.transform()[2], TransformOp::Translate3d { x: LengthPercentage::ZERO, y: LengthPercentage::ZERO, z: 20.0 });
    let (doc, map) =
        resolve("<style>#b{translate:1px 2px 3em;rotate:x 30deg;scale:1 2 3;transform-origin:left 10% 2em;font-size:10px}</style><body><div id=b>");
    let b = of(&doc, &map, "b");
    assert!(b.unsupported().is_empty(), "{:?}", b.unsupported());
    assert_eq!(b.translate(), Some((LengthPercentage::px(1.0), LengthPercentage::px(2.0), 30.0)));
    assert_eq!(b.rotate(), Some(AxisAngle { x: 1.0, y: 0.0, z: 0.0, angle: 30f32.to_radians() }));
    assert_eq!(b.scale(), Some((1.0, 2.0, 3.0)));
    assert_eq!(b.transform_origin(), Origin { x: LengthPercentage::ZERO, y: LengthPercentage::percent(10.0), z: 20.0 });
    assert_eq!(s.transform()[3], TransformOp::Scale3d { x: 1.0, y: 2.0, z: 3.0 });
    assert!(matches!(s.transform()[4], TransformOp::Matrix3d(m) if m[12..15] == [4.0, 5.0, 6.0]));
    assert_eq!(s.perspective(), Some(800.0));
    assert_eq!(s.perspective_origin(), Origin { x: LengthPercentage::ZERO, y: LengthPercentage::percent(25.0), z: 0.0 });
    assert_eq!((s.transform_style(), s.backface_visibility()), (TransformStyle::Preserve3d, BackfaceVisibility::Hidden));
}

#[test]
fn unsupported_declarations_are_recorded_with_the_element() {
    let (doc, map) = resolve("<style>#a{zoom:2;width:bogus;filter:url(a.svg#f);mask-type:alpha;display:flex}</style><body><div id=a class=k>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.display(), Display::Flex);
    let props: Vec<&str> = s.unsupported().iter().map(|u| u.property.as_str()).collect();
    assert_eq!(props, vec!["zoom", "width", "filter", "mask-type"]);
    assert!(s.unsupported().iter().all(|u| u.element == "div#a.k" && !u.reason.is_empty()));
    let engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    let sheet: Vec<&str> = engine.unsupported().iter().map(|u| u.property.as_str()).collect();
    assert!(sheet.contains(&"zoom") && sheet.contains(&"width"), "{sheet:?}");
    assert!(engine.unsupported().iter().all(|u| u.element == "#a" || u.element == "<stylesheet>"), "{:?}", engine.unsupported());
}

#[test]
fn unsupported_inline_style_and_var_declarations_are_recorded() {
    let (doc, map) = resolve("<style>#a{--w: bogus; width:var(--w)}</style><body><div id=a style='mask-type:alpha'>");
    let props: Vec<String> = of(&doc, &map, "a").unsupported().iter().map(|u| u.property.clone()).collect();
    assert_eq!(props, vec!["width".to_string(), "mask-type".to_string()]);
}

#[test]
fn inert_and_extra_keywords_are_accepted() {
    let (doc, map) = resolve(
        "<style>#a{cursor:pointer;pointer-events:none;isolation:isolate;object-fit:cover;font-variant-numeric:tabular-nums lining-nums}</style><body><div id=a>",
    );
    let s = of(&doc, &map, "a");
    assert!(s.unsupported().is_empty(), "{:?}", s.unsupported());
    assert_eq!((s.isolation(), s.object_fit()), (Isolation::Isolate, ObjectFit::Cover));
    assert!(s.font_variant_numeric().tabular && s.font_variant_numeric().lining);
}

#[test]
fn registry_names_are_unique_longhands() {
    use lightningcss::properties::PropertyId;
    let mut seen = std::collections::BTreeSet::new();
    for l in Longhand::ALL {
        assert!(seen.insert(l.name()), "duplicate {}", l.name());
        assert_eq!(Longhand::from_name(l.name()), Some(*l));
        if !matches!(l, Longhand::Isolation | Longhand::ObjectFit | Longhand::FontVariantNumeric) {
            assert!(PropertyId::from(l.name()).longhands().is_none(), "{} is a shorthand", l.name());
        }
    }
}

#[test]
fn border_style_alone_is_medium_wide() {
    let (doc, map) = resolve("<style>#a{border-style:solid}#b{}</style><body><div id=a></div><div id=b>");
    assert_eq!(of(&doc, &map, "a").border_left_width(), 3.0);
    assert_eq!(of(&doc, &map, "b").border_left_width(), 0.0);
}

#[test]
fn initial_values_of_undrawn_properties_are_not_refused() {
    let css = "mask-image:none;mask:none;-webkit-mask-image:none;mask-size:auto;mask-repeat:repeat;mask-position:0% 0%;mask-composite:add;mask-type:luminance;transform-box:view-box;\
               list-style:none;font-optical-sizing:auto;font-feature-settings:normal;\
               text-decoration:none;font-stretch:100%;word-spacing:normal;vertical-align:baseline;stroke-dasharray:none;stroke-dashoffset:0";
    let (doc, map) =
        resolve(&format!("<style>#a{{{css}}}#b{{mask-image:initial;font-feature-settings:unset;mask-size:inherit}}</style><body><div id=a></div><div id=b>"));
    for id in ["a", "b"] {
        assert!(of(&doc, &map, id).unsupported().is_empty(), "{id}: {:?}", of(&doc, &map, id).unsupported());
    }
}

#[test]
fn other_values_of_undrawn_properties_are_refused() {
    for decl in [
        "mask-type:alpha",
        "transform-box:fill-box",
        "list-style:armenian",
        "list-style-image:url(a.png)",
        "font-feature-settings:tnum",
        "font-variant-ligatures:common-ligatures no-common-ligatures",
        "font-optical-sizing:none",
    ] {
        let (doc, map) = resolve(&format!("<style>#a{{{decl}}}</style><body><div id=a>"));
        assert!(!of(&doc, &map, "a").unsupported().is_empty(), "{decl} must be refused");
    }
}

#[test]
fn font_variation_settings_is_typed_inherited_and_printed() {
    let css =
        "#a{font-variation-settings:\"wght\" 650, 'wdth' 80.5, \"wght\" 700} #b{font-variation-settings:normal} #d{font-variation-settings:\"toolong\" 1}";
    let (doc, map) = resolve(&format!("<style>{css}</style><body><div id=a><span id=c></span></div><div id=b></div><div id=d></div>"));
    let a = of(&doc, &map, "a");
    assert!(a.unsupported().is_empty(), "{:?}", a.unsupported());
    assert_eq!(a.font_variation_settings(), &vec![FontVariation { tag: *b"wght", value: 700.0 }, FontVariation { tag: *b"wdth", value: 80.5 }]);
    assert_eq!(a.computed_text("font-variation-settings").unwrap(), "\"wght\" 700, \"wdth\" 80.5");
    assert_eq!(of(&doc, &map, "c").font_variation_settings(), a.font_variation_settings(), "inherited");
    assert_eq!(of(&doc, &map, "b").computed_text("font-variation-settings").unwrap(), "normal");
    assert!(!of(&doc, &map, "d").unsupported().is_empty(), "a tag that is not four letters is refused");
}

#[test]
fn text_and_dash_properties_are_typed() {
    let css = "#a{font-size:20px;word-spacing:0.5em;font-stretch:condensed;vertical-align:-3px;text-decoration:underline overline wavy #ff0000;text-decoration-thickness:10%;text-underline-offset:0.1em;stroke-dasharray:4 2px,1em;stroke-dashoffset:0.3}\
               #b{vertical-align:sub;font-stretch:112.5%;text-decoration:none}";
    let (doc, map) = resolve(&format!("<style>{css}</style><body><div id=a><span id=c></span></div><div id=b>"));
    let a = of(&doc, &map, "a");
    assert!(a.unsupported().is_empty(), "{:?}", a.unsupported());
    assert_eq!((a.word_spacing(), a.font_stretch(), a.vertical_align()), (10.0, 75.0, VerticalAlign::Shift(LengthPercentage::px(-3.0))));
    assert_eq!(a.text_decoration_line(), TextDecorationLine { underline: true, overline: true, line_through: false });
    assert_eq!((a.text_decoration_style(), a.resolve_color(a.text_decoration_color())), (TextDecorationStyle::Wavy, Rgba::new(255, 0, 0, 255)));
    assert_eq!((a.text_decoration_thickness(), a.text_underline_offset()), (DecorationThickness::Px(2.0), UnderlineOffset::Px(2.0)));
    assert_eq!((a.stroke_dasharray(), a.stroke_dashoffset()), (&vec![4.0, 2.0, 20.0], 0.3));
    let c = of(&doc, &map, "c");
    assert_eq!(
        (c.word_spacing(), c.font_stretch(), c.vertical_align(), c.text_underline_offset()),
        (10.0, 75.0, VerticalAlign::Baseline, UnderlineOffset::Px(2.0))
    );
    assert!(c.text_decoration_line().is_none());
    let b = of(&doc, &map, "b");
    assert_eq!((b.vertical_align(), b.font_stretch(), b.text_decoration_line()), (VerticalAlign::Sub, 112.5, TextDecorationLine::default()));
    assert_eq!(
        (a.computed_text("word-spacing").unwrap(), a.computed_text("font-stretch").unwrap(), a.computed_text("text-decoration-line").unwrap()),
        ("10px".to_string(), "75%".to_string(), "underline overline".to_string())
    );
}

#[test]
fn unsupported_text_decoration_and_dash_values_are_refused() {
    for decl in ["text-decoration:blink", "stroke-dasharray:10%", "stroke-dashoffset:5%", "text-underline-offset:bogus", "text-underline-position:under"] {
        let (doc, map) = resolve(&format!("<style>#a{{{decl}}}</style><body><div id=a>"));
        assert!(!of(&doc, &map, "a").unsupported().is_empty(), "{decl} must be refused");
    }
}

#[test]
fn an_absolute_box_and_a_flex_item_compute_to_block_level() {
    let (doc, map) = resolve(
        "<html><body><canvas id=a style='position:absolute'></canvas><div style='display:flex'><span id=b style='display:inline-flex'></span></div><span id=c></span></body></html>",
    );
    let display = |id: &str| of(&doc, &map, id).computed_text("display").unwrap();
    assert_eq!((display("a"), display("b"), display("c")), ("block".to_string(), "flex".to_string(), "inline".to_string()));
}

#[test]
fn a_computed_length_has_six_significant_digits() {
    let (doc, map) = resolve("<html><body><p id=a style='font-size:103.5127px;letter-spacing:-1.035127px;width:0.1px'></p></body></html>");
    let a = of(&doc, &map, "a");
    let got = ["font-size", "letter-spacing", "width"].map(|p| a.computed_text(p).unwrap());
    assert_eq!(got, ["103.513px", "-1.03513px", "0.1px"]);
}

#[test]
fn filter_colour_functions_are_typed_and_print_as_numbers() {
    let (doc, map) = resolve("<style>#a{filter:saturate(230%) blur(2px) hue-rotate(.5turn) invert()}</style><body><div id=a>");
    let s = of(&doc, &map, "a");
    assert_eq!(s.computed_text("filter").as_deref(), Some("saturate(2.3) blur(2px) hue-rotate(180deg) invert(1)"));
    assert!(map.unsupported().is_empty());
}

#[test]
fn text_shadow_is_inherited_and_takes_no_spread() {
    let (doc, map) = resolve(
        "<style>#a{color:#00ff00;font-size:10px;text-shadow:1em 2px 3px, 0 0 red}#c{text-shadow:none}#d{text-shadow:1px 1px 0 2px}</style><body><div id=a><span id=b></span><span id=c></span></div><div id=d>",
    );
    assert_eq!(of(&doc, &map, "b").computed_text("text-shadow").unwrap(), "rgb(0, 255, 0) 10px 2px 3px, rgb(255, 0, 0) 0px 0px 0px");
    assert_eq!(of(&doc, &map, "c").computed_text("text-shadow").unwrap(), "none");
    assert!(!of(&doc, &map, "d").unsupported().is_empty());
}

#[test]
fn text_stroke_shorthand_longhands_and_paint_order() {
    let (doc, map) = resolve(
        "<style>#a{font-size:96px;color:#ff0000;-webkit-text-stroke:2px #00f}#c{-webkit-text-stroke:thick;paint-order:markers stroke}#d{-webkit-text-stroke:1px 2px}</style><body><div id=a><span id=b></span></div><div id=c></div><div id=d>",
    );
    let text = |id: &str, p: &str| of(&doc, &map, id).computed_text(p).unwrap();
    assert_eq!((text("b", "-webkit-text-stroke-width"), text("b", "-webkit-text-stroke-color")), ("2px".to_string(), "rgb(0, 0, 255)".to_string()));
    assert_eq!((text("c", "-webkit-text-stroke-width"), text("c", "paint-order")), ("1.66667px".to_string(), "stroke".to_string()));
    assert!(!of(&doc, &map, "d").unsupported().is_empty());
}

#[test]
fn background_clip_and_text_fill_colour() {
    let (doc, map) = resolve(
        "<style>#a{color:#ff0000;background-clip:text;-webkit-text-fill-color:transparent}#c{-webkit-background-clip:padding-box}#d{background-clip:border-area}</style><body><div id=a><span id=b></span></div><div id=c></div><div id=d>",
    );
    let text = |id: &str, p: &str| of(&doc, &map, id).computed_text(p).unwrap();
    assert_eq!((text("a", "background-clip"), text("b", "background-clip")), ("text".to_string(), "border-box".to_string()));
    assert_eq!((text("b", "-webkit-text-fill-color"), text("c", "background-clip")), ("rgba(0, 0, 0, 0)".to_string(), "padding-box".to_string()));
    assert!(!of(&doc, &map, "d").unsupported().is_empty());
}

#[test]
fn font_features_and_ligatures_inherit_and_the_font_shorthand_resets_them() {
    let (doc, map) = resolve(
        "<style>#a{font-feature-settings:\"tnum\" 1, 'ss01', \"liga\" off;font-variant-ligatures:none;font-variant-numeric:tabular-nums}#c{font:20px serif}#d{font-variant-ligatures:no-common-ligatures contextual}</style><body><div id=a><span id=b></span><span id=c></span></div><div id=d>",
    );
    let text = |id: &str, p: &str| of(&doc, &map, id).computed_text(p).unwrap();
    assert_eq!(text("b", "font-feature-settings"), "\"tnum\" 1, \"ss01\" 1, \"liga\" 0");
    assert_eq!(text("b", "font-variant-ligatures"), "none");
    assert_eq!(["font-feature-settings", "font-variant-ligatures", "font-variant-numeric"].map(|p| text("c", p)), ["normal", "normal", "normal"]);
    assert_eq!(text("d", "font-variant-ligatures"), "no-common-ligatures contextual");
}

#[test]
fn quotes_takes_auto_and_none() {
    let (doc, map) = resolve("<style>#a{quotes:none}#c{quotes:\"<\" \">\"}</style><body><div id=a><q id=b></q></div><div id=c>");
    assert_eq!(of(&doc, &map, "b").computed_text("quotes").unwrap(), "none");
    assert!(!of(&doc, &map, "c").unsupported().is_empty());
}

#[test]
fn pseudo_elements_take_the_cascade() {
    let mut doc = Document::parse(
        r#"<style>:root{--c:#ff0000}p{color:#0000ff;font-size:40px}
        p::before{content:"a" attr(data-n) "" attr(data-missing, "z");color:var(--c)}
        p.x:after{content:"low"}#p::after{content:"high"}*{width:5px}
        q{quotes:auto}</style><body><p class=x id=p data-n="7">t</p><q id=o><q id=i>in</q></q>"#,
    );
    let engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    engine.prepare(&mut doc);
    let map = engine.resolve(&doc);
    let p = doc.get_element_by_id("p").unwrap();
    let [before, after] = doc.pseudos(p).unwrap().map(|n| map.get(n).unwrap().clone());
    assert_eq!(before.content().text().as_deref(), Some("a7z"));
    assert_eq!(before.computed_text("color").unwrap(), "rgb(255, 0, 0)");
    assert_eq!(before.computed_text("font-size").unwrap(), "40px");
    assert_eq!(before.computed_text("width").unwrap(), "auto", "* does not match a pseudo-element");
    assert_eq!(after.content().text().as_deref(), Some("high"));
    let mark = |id: &str, i: usize| map.get(doc.pseudos(doc.get_element_by_id(id).unwrap()).unwrap()[i]).unwrap().content().text().unwrap();
    assert_eq!([mark("o", 0), mark("i", 0), mark("i", 1), mark("o", 1)], ["\u{201c}", "\u{2018}", "\u{2019}", "\u{201d}"]);
    assert!(map.unsupported().is_empty(), "{:?}", map.unsupported());
}

#[test]
fn an_undrawn_pseudo_element_is_refused_where_it_would_paint() {
    let refused = |css: &str| {
        let (_, map) = resolve(&format!("<style>{css}</style><body><p>text</p><ul><li>x</li></ul>"));
        !map.unsupported().is_empty()
    };
    assert!(refused("p::first-letter{color:red}"));
    assert!(refused("li::marker{color:red}"));
    assert!(!refused("p::selection{color:red}"));
    assert!(!refused("::-webkit-scrollbar{display:none}"));
    assert!(!refused("input::placeholder{color:red}"));
    assert!(!refused("span::first-letter{color:red}"));
}

#[test]
fn svg_paint_properties_cascade_from_attribute_class_and_style() {
    let (doc, map) = resolve(
        r#"<style>.c{fill-opacity:50%;stroke-miterlimit:8}#s{stop-color:currentColor;color:#ff0000}</style><body>
        <svg><g fill-rule="evenodd" stroke-opacity="0.25" style="stop-opacity:0.5"><path id=p class=c fill-opacity="0.9"/>
        <linearGradient><stop id=s stop-opacity="40%"/></linearGradient></g></svg>"#,
    );
    let text = |id: &str, name: &str| of(&doc, &map, id).computed_text(name).unwrap();
    assert_eq!(text("p", "fill-opacity"), "0.5", "a class beats the attribute");
    assert_eq!(text("p", "fill-rule"), "evenodd");
    assert_eq!(text("p", "stroke-opacity"), "0.25");
    assert_eq!(text("p", "stroke-miterlimit"), "8");
    assert_eq!(text("p", "stop-opacity"), "1", "stop properties do not inherit");
    assert_eq!(text("s", "stop-color"), "rgb(255, 0, 0)");
    assert_eq!(text("s", "stop-opacity"), "0.4");
    assert!(map.unsupported().is_empty(), "{:?}", map.unsupported());
}

#[test]
fn b_and_strong_are_bolder_than_their_parent() {
    let (doc, map) = resolve("<body><b id=a>x</b><p style='font-weight:100'><strong id=b>x</strong></p><h1><b id=c>x</b></h1>");
    let weight = |id: &str| of(&doc, &map, id).computed_text("font-weight").unwrap();
    assert_eq!([weight("a"), weight("b"), weight("c")], ["700", "400", "900"]);
}

#[test]
fn inherit_initial_and_unset_work_on_every_property_and_shorthand() {
    let (doc, map) = resolve(
        r#"<style>#p{font:italic 700 30px/2 serif;color:red;background:blue;border:2px solid red;animation:a 2s linear;margin:4px;display:flex}
        div div{font-size:10px;color:green;margin:9px}
        #i{font:inherit;color:inherit;background:inherit;animation:inherit;border:inherit;margin:inherit;display:inherit}
        #n{font:initial;color:initial;background:initial;animation:initial;background-attachment:initial}
        #u{all:unset}#ai{all:inherit}#an{all:initial}</style>
        <div id=p><div id=i></div><div id=n></div><div id=u></div><div id=ai></div><div id=an></div></div>"#,
    );
    let (p, i, n) = (of(&doc, &map, "p"), of(&doc, &map, "i"), of(&doc, &map, "n"));
    for l in [
        Longhand::FontSize,
        Longhand::FontWeight,
        Longhand::FontStyle,
        Longhand::LineHeight,
        Longhand::Color,
        Longhand::BackgroundColor,
        Longhand::AnimationName,
        Longhand::BorderTopWidth,
        Longhand::MarginTop,
        Longhand::Display,
    ] {
        assert_eq!(i.longhand_text(l), p.longhand_text(l), "inherit {}", l.name());
        assert_eq!(of(&doc, &map, "ai").longhand_text(l), p.longhand_text(l), "all: inherit {}", l.name());
    }
    assert_eq!(n.longhand_text(Longhand::FontSize), "16px");
    assert_eq!(n.longhand_text(Longhand::Color), "rgb(0, 0, 0)");
    assert_eq!(n.longhand_text(Longhand::AnimationName), "none");
    let (u, an) = (of(&doc, &map, "u"), of(&doc, &map, "an"));
    assert_eq!(
        (u.longhand_text(Longhand::Color), u.longhand_text(Longhand::Display), u.longhand_text(Longhand::MarginTop)),
        (p.longhand_text(Longhand::Color), "block".into(), "0px".into())
    );
    assert_eq!((an.longhand_text(Longhand::Color), an.longhand_text(Longhand::FontSize)), ("rgb(0, 0, 0)".into(), "16px".into()));
    for id in ["i", "n", "u", "ai", "an"] {
        assert_eq!(of(&doc, &map, id).unsupported, [], "{id}");
    }
}

#[test]
fn wide_keywords_on_custom_properties_and_revert() {
    let (doc, map) = resolve(
        r#"<style>#p{--a:10px;--b:20px;--c:30px}#c{--a:initial;--b:inherit;--c:unset;width:var(--a,1px);height:var(--b);top:var(--c)}
        #r{color:revert}</style><div id=p><div id=c></div></div><div id=r></div>"#,
    );
    let c = of(&doc, &map, "c");
    assert_eq!([Longhand::Width, Longhand::Height, Longhand::Top].map(|l| c.longhand_text(l)), ["1px", "20px", "30px"]);
    assert_eq!(of(&doc, &map, "r").unsupported.len(), 1);
}

#[test]
fn a_layer_loses_to_rules_outside_it_and_important_turns_the_order_round() {
    let (doc, map) = resolve(
        "<style>@layer low, high; @layer high { p { color: #00ff00 } #a { opacity: .2 !important } } @layer low { body #a { color: #ff0000 } }</style>
         <style>@layer low { #a { opacity: .5 !important } } @layer high { body #b { color: #ff0000 } } p#b { opacity: .7 !important } div p { color: #0000ff }</style>
         <body><p id=a></p><div><p id=b style='opacity: .1'></p></div>",
    );
    let (a, b) = (of(&doc, &map, "a"), of(&doc, &map, "b"));
    assert_eq!(a.color(), Rgba::new(0, 255, 0, 255), "a later layer beats a stronger selector of an earlier one");
    assert_eq!(a.opacity(), 0.5, "the earliest layer wins for important");
    assert_eq!(b.color(), Rgba::new(0, 0, 255, 255), "a rule outside every layer beats a stronger selector inside one");
    assert_eq!(b.opacity(), 0.7);
}

#[test]
fn media_queries_follow_the_viewport() {
    let doc = Document::parse("<style>#a{opacity:1} @media (orientation: portrait) { #a { opacity: .5 } }</style><body><p id=a></p>");
    let mut engine = StyleEngine::new(collect_style_sources(&doc, Path::new(".")));
    assert_eq!(of(&doc, &engine.resolve(&doc), "a").opacity(), 1.0);
    engine.set_viewport(1080.0, 1920.0);
    assert_eq!(of(&doc, &engine.resolve(&doc), "a").opacity(), 0.5);
}
