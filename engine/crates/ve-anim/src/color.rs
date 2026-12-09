//! Colours blend premultiplied, in the space Chrome picks: sRGB when both are legacy syntax (hex, names, `rgb()`, `hsl()`),
//! the shared space for two `lab()`, `lch()`, `oklab()` or `oklch()`, and Oklab for any other pair.

use lightningcss::values::color::{CssColor, FloatColor, LAB, LABColor, LCH, OKLAB, OKLCH, RGBA, SRGB};

use crate::length::lerp;

#[derive(Clone, Copy, PartialEq)]
enum Space {
    Srgb,
    Lab,
    Lch,
    Oklab,
    Oklch,
}

fn is_legacy(c: &CssColor) -> bool {
    match c {
        CssColor::RGBA(_) => true,
        CssColor::Float(f) => !matches!(**f, FloatColor::HWB(_)),
        CssColor::CurrentColor | CssColor::LAB(_) | CssColor::Predefined(_) | CssColor::LightDark(..) | CssColor::System(_) => false,
    }
}

fn lab_space(c: &CssColor) -> Option<Space> {
    match c {
        CssColor::LAB(l) => Some(match **l {
            LABColor::LAB(_) => Space::Lab,
            LABColor::LCH(_) => Space::Lch,
            LABColor::OKLAB(_) => Space::Oklab,
            LABColor::OKLCH(_) => Space::Oklch,
        }),
        CssColor::RGBA(_) | CssColor::CurrentColor | CssColor::Predefined(_) | CssColor::Float(_) | CssColor::LightDark(..) | CssColor::System(_) => None,
    }
}

fn space_of(a: &CssColor, b: &CssColor) -> Space {
    if is_legacy(a) && is_legacy(b) {
        return Space::Srgb;
    }
    match (lab_space(a), lab_space(b)) {
        (Some(x), Some(y)) if x == y => x,
        _ => Space::Oklab,
    }
}

/// Channels and alpha in `space`; the hue (degrees) of a polar space is channel 2.
fn channels(c: &CssColor, space: Space) -> Option<([f32; 3], f32)> {
    Some(match space {
        Space::Srgb => {
            let s = SRGB::try_from(c).ok()?;
            ([s.r, s.g, s.b], s.alpha)
        }
        Space::Lab => {
            let s = LAB::try_from(c).ok()?;
            ([s.l, s.a, s.b], s.alpha)
        }
        Space::Lch => {
            let s = LCH::try_from(c).ok()?;
            ([s.l, s.c, s.h], s.alpha)
        }
        Space::Oklab => {
            let s = OKLAB::try_from(c).ok()?;
            ([s.l, s.a, s.b], s.alpha)
        }
        Space::Oklch => {
            let s = OKLCH::try_from(c).ok()?;
            ([s.l, s.c, s.h], s.alpha)
        }
    })
    .map(|(c, a)| (c.map(|v| if v.is_nan() { 0.0 } else { v }), if a.is_nan() { 0.0 } else { a }))
}

fn color_in(space: Space, c: [f32; 3], alpha: f32) -> CssColor {
    match space {
        Space::Srgb => CssColor::RGBA(RGBA::from_floats(c[0], c[1], c[2], alpha)),
        Space::Lab => CssColor::LAB(Box::new(LABColor::LAB(LAB { l: c[0], a: c[1], b: c[2], alpha }))),
        Space::Lch => CssColor::LAB(Box::new(LABColor::LCH(LCH { l: c[0], c: c[1], h: c[2], alpha }))),
        Space::Oklab => CssColor::LAB(Box::new(LABColor::OKLAB(OKLAB { l: c[0], a: c[1], b: c[2], alpha }))),
        Space::Oklch => CssColor::LAB(Box::new(LABColor::OKLCH(OKLCH { l: c[0], c: c[1], h: c[2], alpha }))),
    }
}

fn hue(a: f32, b: f32, t: f64) -> f32 {
    let (a, b) = (a.rem_euclid(360.0), b.rem_euclid(360.0));
    let d = b - a;
    let d = if d > 180.0 {
        d - 360.0
    } else if d < -180.0 {
        d + 360.0
    } else {
        d
    };
    lerp(a, a + d, t).rem_euclid(360.0)
}

fn resolve(c: &CssColor, current: &dyn Fn() -> Option<RGBA>) -> Option<CssColor> {
    match c {
        CssColor::CurrentColor => current().map(CssColor::RGBA),
        CssColor::RGBA(_) | CssColor::LAB(_) | CssColor::Predefined(_) | CssColor::Float(_) | CssColor::LightDark(..) | CssColor::System(_) => Some(c.clone()),
    }
}

/// `None` for a colour that has no sRGB value here (`currentcolor` without a context, system colours, `light-dark()`).
pub(crate) fn lerp_color(a: &CssColor, b: &CssColor, t: f64, current: &dyn Fn() -> Option<RGBA>) -> Option<CssColor> {
    let (a, b) = (resolve(a, current)?, resolve(b, current)?);
    let space = space_of(&a, &b);
    let ((ca, aa), (cb, ab)) = (channels(&a, space)?, channels(&b, space)?);
    let alpha = lerp(aa.clamp(0.0, 1.0), ab.clamp(0.0, 1.0), t).clamp(0.0, 1.0);
    let polar = matches!(space, Space::Lch | Space::Oklch);
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        out[i] = if polar && i == 2 {
            hue(ca[i], cb[i], t)
        } else if alpha == 0.0 {
            0.0
        } else {
            let (pa, pb) = (ca[i] * aa.clamp(0.0, 1.0), cb[i] * ab.clamp(0.0, 1.0));
            lerp(pa, pb, t) / alpha
        };
    }
    if space == Space::Srgb {
        for v in &mut out {
            *v = v.clamp(0.0, 1.0);
        }
    }
    Some(color_in(space, out, alpha))
}
