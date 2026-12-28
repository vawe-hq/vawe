//! The colour functions of `filter` as colour matrices, shared by the CSS `filter` properties and canvas `ctx.filter`.
//! The matrices work on straight sRGB colour in 0..1, as Chrome's CSS filter functions do.

/// Four rows (r, g, b, a) of five numbers: the factors of r, g, b and a, then an offset.
pub type ColorMatrix = [f32; 20];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorFunction {
    Brightness,
    Contrast,
    Saturate,
    Grayscale,
    Sepia,
    HueRotate,
    Invert,
    Opacity,
}

impl ColorFunction {
    const ALL: [ColorFunction; 8] =
        [Self::Brightness, Self::Contrast, Self::Saturate, Self::Grayscale, Self::Sepia, Self::HueRotate, Self::Invert, Self::Opacity];

    pub fn name(self) -> &'static str {
        match self {
            Self::Brightness => "brightness",
            Self::Contrast => "contrast",
            Self::Saturate => "saturate",
            Self::Grayscale => "grayscale",
            Self::Sepia => "sepia",
            Self::HueRotate => "hue-rotate",
            Self::Invert => "invert",
            Self::Opacity => "opacity",
        }
    }

    pub fn from_name(name: &str) -> Option<ColorFunction> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }

    /// The amount of a function written with no argument.
    pub fn default_amount(self) -> f32 {
        if self == Self::HueRotate { 0.0 } else { 1.0 }
    }

    /// `amount` is a number (1 for 100%), or degrees for `hue-rotate`.
    pub fn matrix(self, amount: f32) -> ColorMatrix {
        let (v, part) = (amount.max(0.0), amount.clamp(0.0, 1.0));
        match self {
            Self::Brightness => linear(v, 0.0),
            Self::Contrast => linear(v, 0.5 - 0.5 * v),
            Self::Invert => linear(1.0 - 2.0 * part, part),
            Self::Saturate => saturate(v),
            Self::Grayscale => blend_identity(saturate(0.0), part),
            Self::Sepia => blend_identity(SEPIA, part),
            Self::HueRotate => hue_rotate(amount),
            Self::Opacity => {
                let mut m = linear(1.0, 0.0);
                m[18] = part;
                m
            }
        }
    }
}

/// `m` applied to one straight rgba pixel, each channel clamped to 0..1.
pub fn apply_color_matrix(m: &ColorMatrix, [r, g, b, a]: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|i| (m[i * 5] * r + m[i * 5 + 1] * g + m[i * 5 + 2] * b + m[i * 5 + 3] * a + m[i * 5 + 4]).clamp(0.0, 1.0))
}

const SEPIA: ColorMatrix = [0.393, 0.769, 0.189, 0.0, 0.0, 0.349, 0.686, 0.168, 0.0, 0.0, 0.272, 0.534, 0.131, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// `slope * c + offset` on r, g and b.
fn linear(slope: f32, offset: f32) -> ColorMatrix {
    let (s, o) = (slope, offset);
    [s, 0.0, 0.0, 0.0, o, 0.0, s, 0.0, 0.0, o, 0.0, 0.0, s, 0.0, o, 0.0, 0.0, 0.0, 1.0, 0.0]
}

fn blend_identity(m: ColorMatrix, amount: f32) -> ColorMatrix {
    let id = linear(1.0, 0.0);
    std::array::from_fn(|i| id[i] + (m[i] - id[i]) * amount)
}

fn saturate(s: f32) -> ColorMatrix {
    let (r, g, b) = (0.2126, 0.7152, 0.0722);
    [
        r + (1.0 - r) * s,
        g - g * s,
        b - b * s,
        0.0,
        0.0,
        r - r * s,
        g + (1.0 - g) * s,
        b - b * s,
        0.0,
        0.0,
        r - r * s,
        g - g * s,
        b + (1.0 - b) * s,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

fn hue_rotate(deg: f32) -> ColorMatrix {
    let (s, c) = deg.to_radians().sin_cos();
    [
        0.213 + c * 0.787 - s * 0.213,
        0.715 - c * 0.715 - s * 0.715,
        0.072 - c * 0.072 + s * 0.928,
        0.0,
        0.0,
        0.213 - c * 0.213 + s * 0.143,
        0.715 + c * 0.285 + s * 0.140,
        0.072 - c * 0.072 - s * 0.283,
        0.0,
        0.0,
        0.213 - c * 0.213 - s * 0.787,
        0.715 - c * 0.715 + s * 0.715,
        0.072 + c * 0.928 + s * 0.072,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(f: ColorFunction, amount: f32, px: [f32; 4]) -> [u8; 4] {
        apply_color_matrix(&f.matrix(amount), px).map(|v| (v * 255.0).round() as u8)
    }

    #[test]
    fn functions_change_straight_colour_and_clamp() {
        let px = [0.8, 0.4, 0.2, 0.5];
        assert_eq!(run(ColorFunction::Brightness, 2.0, px), [255, 204, 102, 128]);
        assert_eq!(run(ColorFunction::Contrast, 0.0, px), [128, 128, 128, 128]);
        assert_eq!(run(ColorFunction::Invert, 2.0, px), [51, 153, 204, 128]);
        assert_eq!(run(ColorFunction::Opacity, 0.5, px), [204, 102, 51, 64]);
        let grey = run(ColorFunction::Grayscale, 1.0, px);
        assert_eq!(grey, run(ColorFunction::Saturate, 0.0, px));
        assert!(grey[0] == grey[1] && grey[1] == grey[2], "{grey:?}");
        for f in ColorFunction::ALL {
            let same =
                if matches!(f, ColorFunction::Brightness | ColorFunction::Contrast | ColorFunction::Saturate | ColorFunction::Opacity) { 1.0 } else { 0.0 };
            assert_eq!(run(f, same, px), [204, 102, 51, 128], "{}", f.name());
            assert_eq!(ColorFunction::from_name(f.name()), Some(f));
        }
    }
}
