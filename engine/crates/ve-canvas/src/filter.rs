//! The context `filter` property: a list of css filter functions, applied to the layer a draw call made.

use tiny_skia::{Color, Pixmap};

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Blur(f32),
    Matrix([f32; 20]),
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

fn lerp_matrix(m: [f32; 20], amount: f32) -> [f32; 20] {
    let mut id = [0.0; 20];
    for i in 0..4 {
        id[i * 5 + i] = 1.0;
    }
    let mut out = [0.0; 20];
    for i in 0..20 {
        out[i] = id[i] + (m[i] - id[i]) * amount;
    }
    out
}

fn saturate(s: f32) -> [f32; 20] {
    let (r, g, b) = (0.2126, 0.7152, 0.0722);
    [
        r + (1.0 - r) * s, g - g * s, b - b * s, 0.0, 0.0,
        r - r * s, g + (1.0 - g) * s, b - b * s, 0.0, 0.0,
        r - r * s, g - g * s, b + (1.0 - b) * s, 0.0, 0.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ]
}

fn hue_rotate(deg: f32) -> [f32; 20] {
    let (s, c) = deg.to_radians().sin_cos();
    [
        0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928, 0.0, 0.0,
        0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283, 0.0, 0.0,
        0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072, 0.0, 0.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ]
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
            "brightness" => one(1.0).map(|v| Filter::Matrix([v, 0.0, 0.0, 0.0, 0.0, 0.0, v, 0.0, 0.0, 0.0, 0.0, 0.0, v, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0])),
            "contrast" => one(1.0).map(|v| {
                let o = 0.5 - 0.5 * v;
                Filter::Matrix([v, 0.0, 0.0, 0.0, o, 0.0, v, 0.0, 0.0, o, 0.0, 0.0, v, 0.0, o, 0.0, 0.0, 0.0, 1.0, 0.0])
            }),
            "saturate" => one(1.0).map(|v| Filter::Matrix(saturate(v.max(0.0)))),
            "grayscale" => one(1.0).map(|v| Filter::Matrix(lerp_matrix(saturate(0.0), v.clamp(0.0, 1.0)))),
            "sepia" => one(1.0).map(|v| {
                let m = [0.393, 0.769, 0.189, 0.0, 0.0, 0.349, 0.686, 0.168, 0.0, 0.0, 0.272, 0.534, 0.131, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
                Filter::Matrix(lerp_matrix(m, v.clamp(0.0, 1.0)))
            }),
            "invert" => one(1.0).map(|v| {
                let v = v.clamp(0.0, 1.0);
                let (a, b) = (1.0 - 2.0 * v, v);
                Filter::Matrix([a, 0.0, 0.0, 0.0, b, 0.0, a, 0.0, 0.0, b, 0.0, 0.0, a, 0.0, b, 0.0, 0.0, 0.0, 1.0, 0.0])
            }),
            "opacity" => one(1.0).map(|v| Filter::Matrix([1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, v.clamp(0.0, 1.0), 0.0])),
            "hue-rotate" => one(0.0).map(|v| Filter::Matrix(hue_rotate(v))),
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
            _ => None,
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

fn matrix(pm: &mut Pixmap, m: &[f32; 20]) {
    for px in pm.data_mut().chunks_exact_mut(4) {
        let a = px[3] as f32 / 255.0;
        let un = |c: u8| if a > 0.0 { (c as f32 / 255.0 / a).min(1.0) } else { 0.0 };
        let (r, g, b) = (un(px[0]), un(px[1]), un(px[2]));
        let mix = |i: usize| (m[i * 5] * r + m[i * 5 + 1] * g + m[i * 5 + 2] * b + m[i * 5 + 3] * a + m[i * 5 + 4]).clamp(0.0, 1.0);
        let (nr, ng, nb, na) = (mix(0), mix(1), mix(2), mix(3));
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
