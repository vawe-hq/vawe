//! `object-fit` and `object-position`: where the pixels of a replaced element land inside its content box.

use ve_layout::Rect;

/// The rectangle the image is drawn into. It can exceed `content` (`cover`, `none`); the caller clips to `content`.
pub fn fitted_rect(content: Rect, image: (f32, f32), fit: &str, position: Option<&str>) -> Rect {
    let (iw, ih) = image;
    if iw <= 0.0 || ih <= 0.0 {
        return content;
    }
    let contain = (content.w / iw).min(content.h / ih);
    let cover = (content.w / iw).max(content.h / ih);
    let scale = match fit.trim() {
        "contain" => contain,
        "cover" => cover,
        "none" => 1.0,
        "scale-down" => contain.min(1.0),
        _ => return content,
    };
    let (w, h) = (iw * scale, ih * scale);
    let (px, py) = position.map(parse_position).unwrap_or((Offset::Fraction(0.5), Offset::Fraction(0.5)));
    Rect { x: content.x + px.resolve(content.w - w), y: content.y + py.resolve(content.h - h), w, h }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Offset {
    Fraction(f32),
    Px(f32),
}

impl Offset {
    fn resolve(self, free: f32) -> f32 {
        match self {
            Offset::Fraction(f) => free * f,
            Offset::Px(p) => p,
        }
    }
}

fn parse_position(text: &str) -> (Offset, Offset) {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let center = Offset::Fraction(0.5);
    let value = |t: &str| -> Option<Offset> {
        match t {
            "left" | "top" => Some(Offset::Fraction(0.0)),
            "center" => Some(center),
            "right" | "bottom" => Some(Offset::Fraction(1.0)),
            _ => {
                if let Some(p) = t.strip_suffix('%') {
                    p.parse::<f32>().ok().map(|v| Offset::Fraction(v / 100.0))
                } else {
                    t.strip_suffix("px").unwrap_or(t).parse::<f32>().ok().map(Offset::Px)
                }
            }
        }
    };
    let vertical = |t: &str| matches!(t, "top" | "bottom");
    let horizontal = |t: &str| matches!(t, "left" | "right");
    match tokens[..] {
        [a] if vertical(a) => (center, value(a).unwrap_or(center)),
        [a] => (value(a).unwrap_or(center), center),
        [a, b] if vertical(a) || horizontal(b) => (value(b).unwrap_or(center), value(a).unwrap_or(center)),
        [a, b] => (value(a).unwrap_or(center), value(b).unwrap_or(center)),
        _ => (center, center),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Rect = Rect { x: 10.0, y: 20.0, w: 200.0, h: 100.0 };

    #[test]
    fn contain_centres_the_smaller_side() {
        let r = fitted_rect(BOX, (100.0, 100.0), "contain", None);
        assert_eq!(r, Rect { x: 60.0, y: 20.0, w: 100.0, h: 100.0 });
    }

    #[test]
    fn cover_overflows_and_follows_the_position() {
        let r = fitted_rect(BOX, (100.0, 100.0), "cover", Some("left top"));
        assert_eq!(r, Rect { x: 10.0, y: 20.0, w: 200.0, h: 200.0 });
        let r = fitted_rect(BOX, (100.0, 100.0), "cover", Some("50% 100%"));
        assert_eq!(r.y, 20.0 - 100.0);
    }

    #[test]
    fn fill_and_unknown_values_stretch() {
        assert_eq!(fitted_rect(BOX, (10.0, 10.0), "fill", None), BOX);
        assert_eq!(fitted_rect(BOX, (10.0, 10.0), "bogus", None), BOX);
    }

    #[test]
    fn scale_down_never_enlarges_and_none_keeps_the_size() {
        assert_eq!(fitted_rect(BOX, (20.0, 10.0), "scale-down", None).w, 20.0);
        assert_eq!(fitted_rect(BOX, (400.0, 100.0), "scale-down", None).w, 200.0);
        assert_eq!(fitted_rect(BOX, (400.0, 100.0), "none", None).w, 400.0);
    }

    #[test]
    fn a_single_keyword_sets_one_axis() {
        assert_eq!(parse_position("top"), (Offset::Fraction(0.5), Offset::Fraction(0.0)));
        assert_eq!(parse_position("right"), (Offset::Fraction(1.0), Offset::Fraction(0.5)));
        assert_eq!(parse_position("20px 10%"), (Offset::Px(20.0), Offset::Fraction(0.1)));
    }
}
