//! The canvas a page lays out at: the aspect's own pixels (1920x1080 for 16:9), scaled into the frame, so a page written in px does
//! not see the smaller size of a draft.

use ve_paint::{Affine, DisplayItem, DisplayList, LayerParams};
use ve_style::Rgba;

const ASPECTS: [(&str, (u32, u32)); 5] = [("16:9", (1920, 1080)), ("9:16", (1080, 1920)), ("1:1", (1080, 1080)), ("4:5", (1080, 1350)), ("4:3", (1440, 1080))];

#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub aspect: String,
    pub size: (u32, u32),
}

impl Design {
    /// `meta` is the page's `<meta name="aspect">`; `out` is the size of the frames. An `out` of another shape than the aspect
    /// (the cli `--aspect` flag) takes the table size of its own shape.
    pub fn for_output(meta: Option<&str>, out: (u32, u32)) -> Design {
        let ratio = out.0 as f64 / out.1 as f64;
        let same_shape = |dims: (u32, u32)| (ratio - dims.0 as f64 / dims.1 as f64).abs() < 0.01;
        let named = meta.map(str::trim).and_then(|m| ASPECTS.iter().find(|(n, _)| *n == m));
        let found = named.filter(|(_, dims)| same_shape(*dims)).or_else(|| ASPECTS.iter().find(|(_, dims)| same_shape(*dims)));
        if let Some((name, size)) = found {
            return Design { aspect: (*name).to_string(), size: *size };
        }
        let own = meta.map(str::trim).filter(|m| shape_of(m).is_some_and(|r| (r - ratio).abs() < 0.01));
        let (w, h) = out;
        let long = |a: u32, b: u32| (1920.0 * a as f64 / b as f64).round() as u32;
        let size = if w > h { (1920, long(h, w)) } else { (long(w, h), 1920) };
        Design { aspect: own.map_or_else(|| format!("{}:{}", size.0, size.1), str::to_string), size }
    }

    pub fn scale(&self, out: (u32, u32)) -> f64 {
        out.0 as f64 / self.size.0 as f64
    }
}

fn shape_of(aspect: &str) -> Option<f64> {
    let (w, h) = aspect.split_once(':')?;
    let ratio = w.trim().parse::<f64>().ok()? / h.trim().parse::<f64>().ok()?;
    (ratio.is_finite() && ratio > 0.0).then_some(ratio)
}

/// Chrome paints the page over a white canvas, so a root with no or a translucent background still gives an opaque frame.
fn over_white(c: Rgba) -> Rgba {
    let a = c.a as u32;
    let mix = |v: u8| ((v as u32 * a + 255 * (255 - a) + 127) / 255) as u8;
    Rgba { r: mix(c.r), g: mix(c.g), b: mix(c.b), a: 255 }
}

/// The list drawn at the design size, scaled into the frame of `out`; with `clear` the ground keeps its own alpha.
pub fn fit_list(mut list: DisplayList, design: &Design, out: (u32, u32), clear: bool) -> DisplayList {
    if !clear {
        list.background = over_white(list.background);
    }
    if design.size == out {
        return list;
    }
    let s = design.scale(out);
    let params = LayerParams { transform: Affine([s, 0.0, 0.0, out.1 as f64 / design.size.1 as f64, 0.0, 0.0]), ..LayerParams::default() };
    list.items.insert(0, DisplayItem::PushLayer(params));
    list.items.push(DisplayItem::PopLayer);
    list.width = out.0;
    list.height = out.1;
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_size_wins_over_the_output_size() {
        assert_eq!(Design::for_output(None, (480, 270)), Design { aspect: "16:9".into(), size: (1920, 1080) });
        assert_eq!(Design::for_output(Some("4:5"), (432, 540)).size, (1080, 1350));
        assert_eq!(Design::for_output(Some("4:3"), (1440, 1080)).size, (1440, 1080));
        assert_eq!(Design::for_output(Some("21:9"), (1120, 480)), Design { aspect: "21:9".into(), size: (1920, 823) });
    }

    #[test]
    fn an_override_of_another_shape_takes_its_own_table_size() {
        let d = Design::for_output(Some("16:9"), (540, 960));
        assert_eq!((d.aspect.as_str(), d.size), ("9:16", (1080, 1920)));
    }

    #[test]
    fn an_unlisted_shape_fits_the_long_edge_at_1920() {
        assert_eq!(Design::for_output(None, (300, 100)).size, (1920, 640));
        assert_eq!(Design::for_output(None, (100, 300)).size, (640, 1920));
    }

    #[test]
    fn a_transparent_root_gives_a_white_canvas() {
        assert_eq!(over_white(Rgba::default()), Rgba { r: 255, g: 255, b: 255, a: 255 });
        assert_eq!(over_white(Rgba { r: 0, g: 0, b: 0, a: 128 }), Rgba { r: 127, g: 127, b: 127, a: 255 });
        let solid = Rgba { r: 16, g: 24, b: 32, a: 255 };
        assert_eq!(over_white(solid), solid);
    }

    #[test]
    fn a_full_size_list_is_left_alone() {
        let list = DisplayList { width: 1920, height: 1080, background: Rgba { a: 255, ..Rgba::default() }, items: vec![] };
        let design = Design::for_output(None, (1920, 1080));
        assert_eq!(fit_list(list.clone(), &design, (1920, 1080), false), list);
    }

    #[test]
    fn a_clear_list_keeps_the_alpha_of_its_ground() {
        let list = DisplayList { width: 1920, height: 1080, background: Rgba::default(), items: vec![] };
        let design = Design::for_output(None, (1920, 1080));
        assert_eq!(fit_list(list.clone(), &design, (1920, 1080), true).background.a, 0);
        assert_eq!(fit_list(list, &design, (1920, 1080), false).background.a, 255);
    }

    #[test]
    fn a_draft_list_is_wrapped_in_one_scale() {
        let list = DisplayList { width: 1920, height: 1080, background: Rgba { a: 255, ..Rgba::default() }, items: vec![] };
        let design = Design::for_output(None, (480, 270));
        let fitted = fit_list(list, &design, (480, 270), false);
        assert_eq!((fitted.width, fitted.height), (480, 270));
        let Some(DisplayItem::PushLayer(p)) = fitted.items.first() else { panic!("no scale layer") };
        assert_eq!(p.transform.0, [0.25, 0.0, 0.0, 0.25, 0.0, 0.0]);
        assert_eq!(fitted.items.last(), Some(&DisplayItem::PopLayer));
    }
}
