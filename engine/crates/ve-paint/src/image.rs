//! The geometry of images in boxes: `background-size`, `background-position`, `background-repeat`, `object-fit`,
//! `object-position`. Pure functions on numbers, so each rule has a unit test.

use crate::Rect;
use crate::css::{LenCtx, parse_len, split_ws};

/// One side of `background-size`: a length, a percentage of the positioning area, or `auto`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Auto,
    Px(f32),
    Pct(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizeSpec {
    Cover,
    Contain,
    Explicit(Side, Side),
}

/// `offset = (area - tile) * pct + px`, per axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pos {
    pub pct: f32,
    pub px: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: Pos,
    pub y: Pos,
}

impl Default for Position {
    fn default() -> Self {
        Position { x: Pos { pct: 0.0, px: 0.0 }, y: Pos { pct: 0.0, px: 0.0 } }
    }
}

impl Position {
    pub const CENTER: Position = Position { x: Pos { pct: 0.5, px: 0.0 }, y: Pos { pct: 0.5, px: 0.0 } };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Repeat {
    pub x: bool,
    pub y: bool,
    /// `round`: the tile is stretched so a whole number of tiles fits.
    pub round: bool,
}

pub fn parse_side(t: &str, cx: &LenCtx) -> Option<Side> {
    let t = t.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(Side::Auto);
    }
    if let Some(p) = t.strip_suffix('%') {
        return p.trim().parse::<f32>().ok().map(|v| Side::Pct(v / 100.0));
    }
    parse_len(t, cx).map(Side::Px)
}

pub fn parse_size(text: &str, cx: &LenCtx) -> SizeSpec {
    let toks = split_ws(text);
    match toks.as_slice() {
        ["cover"] => SizeSpec::Cover,
        ["contain"] => SizeSpec::Contain,
        [w] => SizeSpec::Explicit(parse_side(w, cx).unwrap_or(Side::Auto), Side::Auto),
        [w, h, ..] => SizeSpec::Explicit(parse_side(w, cx).unwrap_or(Side::Auto), parse_side(h, cx).unwrap_or(Side::Auto)),
        [] => SizeSpec::Explicit(Side::Auto, Side::Auto),
    }
}

/// The painted size of one image tile. `intrinsic` is `None` for a gradient, which has no size and no ratio.
pub fn tile_size(spec: SizeSpec, intrinsic: Option<(f32, f32)>, area: (f32, f32)) -> (f32, f32) {
    let (aw, ah) = area;
    let ratio = intrinsic.filter(|(w, h)| *w > 0.0 && *h > 0.0).map(|(w, h)| w / h);
    match spec {
        SizeSpec::Cover | SizeSpec::Contain => match intrinsic.filter(|(w, h)| *w > 0.0 && *h > 0.0) {
            Some((iw, ih)) => {
                let (sx, sy) = (aw / iw, ah / ih);
                let s = if spec == SizeSpec::Cover { sx.max(sy) } else { sx.min(sy) };
                (iw * s, ih * s)
            }
            None => (aw, ah),
        },
        SizeSpec::Explicit(w, h) => {
            let resolve = |s: Side, base: f32| match s {
                Side::Px(v) => Some(v.max(0.0)),
                Side::Pct(p) => Some((p * base).max(0.0)),
                Side::Auto => None,
            };
            match (resolve(w, aw), resolve(h, ah)) {
                (Some(w), Some(h)) => (w, h),
                (Some(w), None) => (w, ratio.map_or(ah, |r| w / r)),
                (None, Some(h)) => (ratio.map_or(aw, |r| h * r), h),
                (None, None) => intrinsic.unwrap_or((aw, ah)),
            }
        }
    }
}

fn axis_keyword(t: &str) -> Option<(f32, bool)> {
    match t {
        "left" => Some((0.0, true)),
        "right" => Some((1.0, true)),
        "top" => Some((0.0, false)),
        "bottom" => Some((1.0, false)),
        "center" => Some((0.5, true)),
        _ => None,
    }
}

fn pos_value(t: &str, cx: &LenCtx) -> Option<Pos> {
    if let Some((pct, _)) = axis_keyword(t) {
        return Some(Pos { pct, px: 0.0 });
    }
    if let Some(p) = t.strip_suffix('%') {
        return p.trim().parse::<f32>().ok().map(|v| Pos { pct: v / 100.0, px: 0.0 });
    }
    parse_len(t, cx).map(|px| Pos { pct: 0.0, px })
}

/// One position: one to four tokens (`center`, `20px 30%`, `right 10px bottom 5px`). `default` is the value for a missing axis.
pub fn parse_position(text: &str, cx: &LenCtx, default: Position) -> Position {
    let toks = split_ws(text);
    if toks.is_empty() {
        return default;
    }
    let is_x_kw = |t: &str| matches!(t, "left" | "right");
    let is_y_kw = |t: &str| matches!(t, "top" | "bottom");
    if toks.len() >= 3 || toks.iter().any(|t| is_x_kw(t)) && toks.iter().any(|t| is_y_kw(t)) {
        let mut out = default;
        let mut i = 0;
        while i < toks.len() {
            let kw = toks[i];
            let offset = toks.get(i + 1).and_then(|t| if axis_keyword(t).is_none() { parse_len(t, cx) } else { None });
            let (pct, _) = axis_keyword(kw).unwrap_or((0.0, true));
            let sign = if pct == 1.0 { -1.0 } else { 1.0 };
            let pos = Pos { pct, px: offset.unwrap_or(0.0) * sign };
            if is_y_kw(kw) { out.y = pos } else { out.x = pos }
            i += if offset.is_some() { 2 } else { 1 };
        }
        return out;
    }
    let a = toks[0];
    let b = toks.get(1).copied();
    match b {
        None => {
            if is_y_kw(a) {
                Position { x: Position::CENTER.x, y: pos_value(a, cx).unwrap_or(default.y) }
            } else {
                Position { x: pos_value(a, cx).unwrap_or(default.x), y: Position::CENTER.y }
            }
        }
        Some(b) => {
            let swap = is_y_kw(a) || matches!(b, "left" | "right");
            let (x, y) = if swap { (b, a) } else { (a, b) };
            Position { x: pos_value(x, cx).unwrap_or(default.x), y: pos_value(y, cx).unwrap_or(default.y) }
        }
    }
}

pub fn parse_repeat(text: &str) -> Repeat {
    let toks = split_ws(text);
    let on = |t: &str| t != "no-repeat";
    let round = toks.contains(&"round");
    match toks.as_slice() {
        ["repeat-x"] => Repeat { x: true, y: false, round },
        ["repeat-y"] => Repeat { x: false, y: true, round },
        [a] => Repeat { x: on(a), y: on(a), round },
        [a, b, ..] => Repeat { x: on(a), y: on(b), round },
        [] => Repeat { x: true, y: true, round: false },
    }
}

/// Where the first tile starts inside `area`.
pub fn tile_origin(area: Rect, tile: (f32, f32), pos: Position) -> (f32, f32) {
    (area.x + (area.w - tile.0) * pos.x.pct + pos.x.px, area.y + (area.h - tile.1) * pos.y.pct + pos.y.px)
}

/// Tile starts along one axis that touch `[lo, hi]`.
pub fn axis_starts(origin: f32, tile: f32, lo: f32, hi: f32, repeat: bool) -> Vec<f32> {
    if !repeat || tile <= 0.0 {
        return vec![origin];
    }
    let first = ((lo - origin) / tile).floor() as i64;
    let last = ((hi - origin) / tile).ceil() as i64;
    (first..last).map(|i| origin + i as f32 * tile).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

pub fn parse_fit(t: Option<&str>) -> Fit {
    match t.map(str::trim) {
        Some("contain") => Fit::Contain,
        Some("cover") => Fit::Cover,
        Some("none") => Fit::None,
        Some("scale-down") => Fit::ScaleDown,
        _ => Fit::Fill,
    }
}

/// The rect an `<img>` picture occupies inside its content box.
pub fn object_rect(fit: Fit, content: Rect, intrinsic: (f32, f32), pos: Position) -> Rect {
    let (iw, ih) = intrinsic;
    let size = match fit {
        Fit::Fill => (content.w, content.h),
        Fit::Contain => tile_size(SizeSpec::Contain, Some(intrinsic), (content.w, content.h)),
        Fit::Cover => tile_size(SizeSpec::Cover, Some(intrinsic), (content.w, content.h)),
        Fit::None => (iw, ih),
        Fit::ScaleDown => {
            let c = tile_size(SizeSpec::Contain, Some(intrinsic), (content.w, content.h));
            if c.0 < iw { c } else { (iw, ih) }
        }
    };
    let (x, y) = tile_origin(content, size, pos);
    Rect { x, y, w: size.0, h: size.1 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cx() -> LenCtx {
        LenCtx { percent_base: 0.0, font_size: 16.0, vw: 1000.0, vh: 500.0 }
    }

    #[test]
    fn cover_and_contain_scale_to_the_area() {
        assert_eq!(tile_size(SizeSpec::Cover, Some((100.0, 50.0)), (200.0, 200.0)), (400.0, 200.0));
        assert_eq!(tile_size(SizeSpec::Contain, Some((100.0, 50.0)), (200.0, 200.0)), (200.0, 100.0));
    }

    #[test]
    fn one_length_keeps_the_ratio_and_a_gradient_fills_the_other_side() {
        assert_eq!(tile_size(parse_size("80px", &cx()), Some((100.0, 50.0)), (300.0, 300.0)), (80.0, 40.0));
        assert_eq!(tile_size(parse_size("80px", &cx()), None, (300.0, 300.0)), (80.0, 300.0));
        assert_eq!(tile_size(parse_size("50% auto", &cx()), Some((100.0, 50.0)), (300.0, 300.0)), (150.0, 75.0));
        assert_eq!(tile_size(parse_size("auto", &cx()), Some((100.0, 50.0)), (300.0, 300.0)), (100.0, 50.0));
    }

    #[test]
    fn positions_resolve_keywords_lengths_and_edge_offsets() {
        let area = Rect { x: 10.0, y: 20.0, w: 200.0, h: 100.0 };
        let at = |t: &str| tile_origin(area, (100.0, 50.0), parse_position(t, &cx(), Position::default()));
        assert_eq!(at("center"), (60.0, 45.0));
        assert_eq!(at("right bottom"), (110.0, 70.0));
        assert_eq!(at("bottom"), (60.0, 70.0));
        assert_eq!(at("20px 25%"), (30.0, 32.5));
        assert_eq!(at("right 10px bottom 5px"), (100.0, 65.0));
        assert_eq!(at("top right"), (110.0, 20.0));
    }

    #[test]
    fn repeat_keywords() {
        assert_eq!(parse_repeat("repeat-x"), Repeat { x: true, y: false, round: false });
        assert_eq!(parse_repeat("no-repeat"), Repeat { x: false, y: false, round: false });
        assert_eq!(parse_repeat("repeat no-repeat"), Repeat { x: true, y: false, round: false });
    }

    #[test]
    fn tiles_cover_the_range_in_both_directions() {
        assert_eq!(axis_starts(5.0, 10.0, 0.0, 30.0, true), vec![-5.0, 5.0, 15.0, 25.0]);
        assert_eq!(axis_starts(5.0, 10.0, 0.0, 30.0, false), vec![5.0]);
    }

    #[test]
    fn object_fit_cover_centres_and_overflows() {
        let c = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let r = object_rect(Fit::Cover, c, (200.0, 100.0), Position::CENTER);
        assert_eq!((r.x, r.y, r.w, r.h), (-50.0, 0.0, 200.0, 100.0));
        let r = object_rect(Fit::ScaleDown, c, (50.0, 20.0), Position::CENTER);
        assert_eq!((r.x, r.y, r.w, r.h), (25.0, 40.0, 50.0, 20.0));
    }
}
