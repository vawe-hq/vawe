use ve_encode::Frame;

use crate::exit::CliError;
use crate::render::Renderer;

/// A coloured rect that moves left to right, 240 px a second, over a dark ground. A pure function of `t`, for tests and `--renderer fake`.
pub struct FakeRenderer {
    size: (u32, u32),
}

const SPEED_PX_PER_S: f64 = 240.0;

impl FakeRenderer {
    pub fn new(size: (u32, u32)) -> FakeRenderer {
        FakeRenderer { size }
    }

    fn rect_x(&self, t_ms: f64) -> f64 {
        let span = (self.size.0 as f64 - self.rect_w() as f64).max(1.0);
        (t_ms / 1000.0 * SPEED_PX_PER_S).rem_euclid(span)
    }

    fn rect_w(&self) -> u32 {
        (self.size.0 / 4).max(1)
    }
}

impl Renderer for FakeRenderer {
    fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
        let (w, h) = self.size;
        let mut frame = Frame::solid(w, h, [16, 16, 24, 255]);
        let x0 = self.rect_x(t_ms).round() as u32;
        let (y0, y1) = (h / 4, h - h / 4);
        let colour = [(40 + (t_ms / 10.0) as u32 % 200) as u8, 120, 220, 255];
        for y in y0..y1 {
            for x in x0..(x0 + self.rect_w()).min(w) {
                let i = ((y * w + x) * 4) as usize;
                frame.data[i..i + 4].copy_from_slice(&colour);
            }
        }
        Ok(frame)
    }

    fn travel_px(&mut self, t_ms: f64, next_ms: f64) -> Result<f64, CliError> {
        Ok((next_ms - t_ms) / 1000.0 * SPEED_PX_PER_S)
    }
}
