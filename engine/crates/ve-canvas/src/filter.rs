//! The context `filter` property: a list of css filter functions, applied to the layer a draw call made.

use tiny_skia::{Color, Pixmap};
use ve_style::{ColorFunction, ColorMatrix, apply_color_matrix};

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Blur(f32),
    Matrix(ColorMatrix),
    DropShadow { dx: f32, dy: f32, blur: f32, color: Color },
}

fn arg(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Some(p) = s.strip_suffix('%') {
        return p.trim().parse::<f32>().ok().map(|v| v / 100.0);
    }
    for u in ["px", "deg", "turn", "rad"] {
        if let Some(n) = s.strip_suffix(u) {
            let v = n.trim().parse::<f32>().ok()?;
            return Some(match u {
                "turn" => v * 360.0,
                "rad" => v.to_degrees(),
                _ => v,
            });
        }
    }
    s.parse().ok()
}

/// `none` and every list that has a function this does not know give an empty list.
pub fn parse(text: &str) -> Vec<Filter> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let Some(open) = rest.find('(') else { return Vec::new() };
        let name = rest[..open].trim().to_ascii_lowercase();
        let mut depth = 0;
        let mut end = None;
        for (i, ch) in rest[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(open + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = end else { return Vec::new() };
        let body = &rest[open + 1..end];
        rest = rest[end + 1..].trim();
        let one = |default: f32| if body.trim().is_empty() { Some(default) } else { arg(body) };
        let f = match name.as_str() {
            "blur" => one(0.0).map(Filter::Blur),
            "drop-shadow" => {
                let mut nums = Vec::new();
                let mut color = Color::BLACK;
                for tok in split_top(body) {
                    if let Some(v) = arg(&tok) {
                        nums.push(v);
                    } else if let Some(c) = crate::style::parse_color(&tok) {
                        color = c;
                    }
                }
                (nums.len() >= 2).then(|| Filter::DropShadow { dx: nums[0], dy: nums[1], blur: nums.get(2).copied().unwrap_or(0.0), color })
            }
            name => ColorFunction::from_name(name).and_then(|f| one(f.default_amount()).map(|v| Filter::Matrix(f.matrix(v)))),
        };
        match f {
            Some(f) => out.push(f),
            None => return Vec::new(),
        }
    }
    out
}

fn split_top(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    for ch in s.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if ch.is_whitespace() && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Pixels the filters can spread ink past the drawn shape.
pub fn margin(list: &[Filter]) -> f32 {
    list.iter()
        .map(|f| match f {
            Filter::Blur(s) => s * 3.0,
            Filter::DropShadow { dx, dy, blur, .. } => dx.abs().max(dy.abs()) + blur * 3.0,
            Filter::Matrix(_) => 0.0,
        })
        .sum()
}

fn matrix(pm: &mut Pixmap, m: &ColorMatrix) {
    for px in pm.data_mut().chunks_exact_mut(4) {
        let a = px[3] as f32 / 255.0;
        let un = |c: u8| if a > 0.0 { (c as f32 / 255.0 / a).min(1.0) } else { 0.0 };
        let [nr, ng, nb, na] = apply_color_matrix(m, [un(px[0]), un(px[1]), un(px[2]), a]);
        px[0] = (nr * na * 255.0 + 0.5) as u8;
        px[1] = (ng * na * 255.0 + 0.5) as u8;
        px[2] = (nb * na * 255.0 + 0.5) as u8;
        px[3] = (na * 255.0 + 0.5) as u8;
    }
}

/// Replaces the colour of every pixel with `c`, keeping its alpha.
pub fn tint(pm: &mut Pixmap, c: Color) {
    let (r, g, b, ca) = (c.red(), c.green(), c.blue(), c.alpha());
    for px in pm.data_mut().chunks_exact_mut(4) {
        let a = px[3] as f32 / 255.0 * ca;
        px[0] = (r * a * 255.0 + 0.5) as u8;
        px[1] = (g * a * 255.0 + 0.5) as u8;
        px[2] = (b * a * 255.0 + 0.5) as u8;
        px[3] = (a * 255.0 + 0.5) as u8;
    }
}

pub fn apply(pm: &mut Pixmap, list: &[Filter]) {
    for f in list {
        match f {
            Filter::Blur(s) => crate::blur::gaussian(pm, *s, *s),
            Filter::Matrix(m) => matrix(pm, m),
            Filter::DropShadow { dx, dy, blur, color } => {
                let mut sh = pm.clone();
                if *blur > 0.0 {
                    crate::blur::gaussian(&mut sh, blur / 2.0, blur / 2.0);
                }
                tint(&mut sh, *color);
                let mut out = Pixmap::new(pm.width(), pm.height()).unwrap();
                out.draw_pixmap(dx.round() as i32, dy.round() as i32, sh.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                out.draw_pixmap(0, 0, pm.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
                *pm = out;
            }
        }
    }
}
