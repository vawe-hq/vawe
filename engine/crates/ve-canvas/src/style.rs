//! Paint sources: colours, gradients and patterns, as the context keeps them.

use std::sync::Arc;

use tiny_skia::{Color, GradientStop, LinearGradient, Pixmap, Point, RadialGradient, Shader, SpreadMode, SweepGradient, Transform};

pub fn parse_color(text: &str) -> Option<Color> {
    let c = ve_style::parse_color(text, ve_style::Rgba::BLACK)?;
    Some(Color::from_rgba8(c.r, c.g, c.b, c.a))
}

#[derive(Clone, Debug)]
pub enum Source {
    Color(Color),
    Linear { line: [f32; 4], stops: Vec<(f32, Color)> },
    Radial { circles: [f32; 6], stops: Vec<(f32, Color)> },
    Conic { angle: f32, center: [f32; 2], stops: Vec<(f32, Color)> },
    Pattern { image: Arc<Pixmap>, repeat_x: bool, repeat_y: bool },
}

impl Source {
    pub fn black() -> Source {
        Source::Color(Color::BLACK)
    }
}

fn stops(list: &[(f32, Color)], alpha: f32) -> Vec<GradientStop> {
    list.iter()
        .map(|(o, c)| {
            let mut c = *c;
            c.set_alpha(c.alpha() * alpha);
            GradientStop::new(o.clamp(0.0, 1.0), c)
        })
        .collect()
}

/// The shader of a source in user space; the caller's fill transform carries it to the device.
pub fn shader<'a>(src: &'a Source, alpha: f32, quality: tiny_skia::FilterQuality) -> Option<Shader<'a>> {
    match src {
        Source::Color(c) => {
            let mut c = *c;
            c.set_alpha(c.alpha() * alpha);
            Some(Shader::SolidColor(c))
        }
        Source::Linear { line, stops: s } => {
            if s.is_empty() {
                return None;
            }
            if line[0] == line[2] && line[1] == line[3] {
                return None;
            }
            LinearGradient::new(Point::from_xy(line[0], line[1]), Point::from_xy(line[2], line[3]), stops(s, alpha), SpreadMode::Pad, Transform::identity())
        }
        Source::Radial { circles: c, stops: s } => {
            if s.is_empty() {
                return None;
            }
            RadialGradient::new(
                Point::from_xy(c[0], c[1]),
                c[2].max(0.0),
                Point::from_xy(c[3], c[4]),
                c[5].max(0.0),
                stops(s, alpha),
                SpreadMode::Pad,
                Transform::identity(),
            )
        }
        Source::Conic { angle, center, stops: s } => {
            if s.is_empty() {
                return None;
            }
            let t = Transform::from_rotate_at(angle.to_degrees(), center[0], center[1]);
            SweepGradient::new(Point::from_xy(center[0], center[1]), 0.0, 360.0, stops(s, alpha), SpreadMode::Pad, t)
        }
        Source::Pattern { image, repeat_x, repeat_y } => {
            let mode = if *repeat_x || *repeat_y { SpreadMode::Repeat } else { SpreadMode::Pad };
            Some(tiny_skia::Pattern::new(image.as_ref().as_ref(), mode, quality, alpha, Transform::identity()))
        }
    }
}
