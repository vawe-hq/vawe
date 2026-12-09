//! The geometry of images in boxes: `background-size`, `background-position`, `background-repeat`, `object-fit`,
//! `object-position`. Pure functions on numbers and typed style values, so each rule has a unit test.

use crate::Rect;
use ve_style::typed::{BackgroundSize, ObjectFit, Offset2, SizeSide};

/// The painted size of one image tile. `intrinsic` is `None` for a gradient, which has no size and no ratio.
pub fn tile_size(spec: BackgroundSize, intrinsic: Option<(f32, f32)>, area: (f32, f32)) -> (f32, f32) {
    let (aw, ah) = area;
    let ratio = intrinsic.filter(|(w, h)| *w > 0.0 && *h > 0.0).map(|(w, h)| w / h);
    match spec {
        BackgroundSize::Cover | BackgroundSize::Contain => match intrinsic.filter(|(w, h)| *w > 0.0 && *h > 0.0) {
            Some((iw, ih)) => {
                let (sx, sy) = (aw / iw, ah / ih);
                let s = if spec == BackgroundSize::Cover { sx.max(sy) } else { sx.min(sy) };
                (iw * s, ih * s)
            }
            None => (aw, ah),
        },
        BackgroundSize::Explicit(w, h) => {
            let resolve = |s: SizeSide, base: f32| match s {
                SizeSide::Lp(l) => Some(l.resolve(base).max(0.0)),
                SizeSide::Auto => None,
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

/// Where the first tile starts inside `area`.
pub fn tile_origin(area: Rect, tile: (f32, f32), pos: Offset2) -> (f32, f32) {
    (area.x + pos.x.resolve(area.w - tile.0), area.y + pos.y.resolve(area.h - tile.1))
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

/// The rect an `<img>` picture occupies inside its content box.
pub fn object_rect(fit: ObjectFit, content: Rect, intrinsic: (f32, f32), pos: Offset2) -> Rect {
    let (iw, ih) = intrinsic;
    let size = match fit {
        ObjectFit::Fill => (content.w, content.h),
        ObjectFit::Contain => tile_size(BackgroundSize::Contain, Some(intrinsic), (content.w, content.h)),
        ObjectFit::Cover => tile_size(BackgroundSize::Cover, Some(intrinsic), (content.w, content.h)),
        ObjectFit::None => (iw, ih),
        ObjectFit::ScaleDown => {
            let c = tile_size(BackgroundSize::Contain, Some(intrinsic), (content.w, content.h));
            if c.0 < iw { c } else { (iw, ih) }
        }
    };
    let (x, y) = tile_origin(content, size, pos);
    Rect { x, y, w: size.0, h: size.1 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_style::typed::LengthPercentage as Lp;

    fn side(px: f32) -> SizeSide {
        SizeSide::Lp(Lp::px(px))
    }

    fn pos(x: Lp, y: Lp) -> Offset2 {
        Offset2 { x, y }
    }

    #[test]
    fn cover_and_contain_scale_to_the_area() {
        assert_eq!(tile_size(BackgroundSize::Cover, Some((100.0, 50.0)), (200.0, 200.0)), (400.0, 200.0));
        assert_eq!(tile_size(BackgroundSize::Contain, Some((100.0, 50.0)), (200.0, 200.0)), (200.0, 100.0));
    }

    #[test]
    fn one_length_keeps_the_ratio_and_a_gradient_fills_the_other_side() {
        let one = BackgroundSize::Explicit(side(80.0), SizeSide::Auto);
        assert_eq!(tile_size(one, Some((100.0, 50.0)), (300.0, 300.0)), (80.0, 40.0));
        assert_eq!(tile_size(one, None, (300.0, 300.0)), (80.0, 300.0));
        let half = BackgroundSize::Explicit(SizeSide::Lp(Lp::percent(50.0)), SizeSide::Auto);
        assert_eq!(tile_size(half, Some((100.0, 50.0)), (300.0, 300.0)), (150.0, 75.0));
        let auto = BackgroundSize::Explicit(SizeSide::Auto, SizeSide::Auto);
        assert_eq!(tile_size(auto, Some((100.0, 50.0)), (300.0, 300.0)), (100.0, 50.0));
    }

    #[test]
    fn positions_resolve_against_the_free_space() {
        let area = Rect { x: 10.0, y: 20.0, w: 200.0, h: 100.0 };
        let at = |p: Offset2| tile_origin(area, (100.0, 50.0), p);
        assert_eq!(at(pos(Lp::percent(50.0), Lp::percent(50.0))), (60.0, 45.0));
        assert_eq!(at(pos(Lp::percent(100.0), Lp::percent(100.0))), (110.0, 70.0));
        assert_eq!(at(pos(Lp::px(20.0), Lp::percent(25.0))), (30.0, 32.5));
        assert_eq!(at(pos(Lp { px: -10.0, percent: 100.0 }, Lp { px: -5.0, percent: 100.0 })), (100.0, 65.0));
    }

    #[test]
    fn tiles_cover_the_range_in_both_directions() {
        assert_eq!(axis_starts(5.0, 10.0, 0.0, 30.0, true), vec![-5.0, 5.0, 15.0, 25.0]);
        assert_eq!(axis_starts(5.0, 10.0, 0.0, 30.0, false), vec![5.0]);
    }

    #[test]
    fn object_fit_cover_centres_and_overflows() {
        let c = Rect { x: 0.0, y: 0.0, w: 100.0, h: 100.0 };
        let centre = pos(Lp::percent(50.0), Lp::percent(50.0));
        let r = object_rect(ObjectFit::Cover, c, (200.0, 100.0), centre);
        assert_eq!((r.x, r.y, r.w, r.h), (-50.0, 0.0, 200.0, 100.0));
        let r = object_rect(ObjectFit::ScaleDown, c, (50.0, 20.0), centre);
        assert_eq!((r.x, r.y, r.w, r.h), (25.0, 40.0, 50.0, 20.0));
    }
}
