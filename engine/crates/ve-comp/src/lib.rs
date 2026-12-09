//! Turns a `DisplayList` into a `Frame`. `Compositor` is the boundary; M0 ships a CPU solid-colour implementation,
//! the `gpu` feature is for the vello + wgpu one (render, readback, motion-blur accumulation).

pub mod blur;
#[cfg(feature = "gpu")]
pub mod gpu;
#[cfg(feature = "gpu")]
pub use gpu::GpuCompositor;
#[cfg(feature = "cpu")]
pub mod cpu;
#[cfg(feature = "cpu")]
pub use cpu::CpuCompositor;

use ve_encode::{Frame, PixelFormat};
use ve_paint::{Brush, DisplayItem, DisplayList};
use ve_style::Rgba;

#[derive(Debug, thiserror::Error)]
pub enum CompError {
    #[error("no usable GPU adapter: {0}")]
    NoAdapter(String),
    #[error("render failed: {0}")]
    Render(String),
}

pub trait Compositor {
    fn render(&mut self, list: &DisplayList) -> Result<Frame, CompError>;
}

/// Shutter model of the Chrome pipeline (`SHUTTER` in render-page.mjs): the blur spans `angle_deg / 360` of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shutter {
    pub angle_deg: f64,
    pub samples: u32,
}

impl Default for Shutter {
    fn default() -> Self {
        Shutter { angle_deg: 180.0, samples: 1 }
    }
}

impl Shutter {
    /// Seek times (ms) of each subframe for the frame that starts at `t_ms`.
    pub fn sample_times(&self, t_ms: f64, fps: f64) -> Vec<f64> {
        let k = self.samples.max(1);
        let span = self.angle_deg / 360.0 * 1000.0 / fps;
        (0..k).map(|j| t_ms + j as f64 / k as f64 * span).collect()
    }
}

/// Mean of equal-size frames (linear averaging in 8-bit; the gpu agent may move this to linear light).
pub fn accumulate(frames: &[Frame]) -> Option<Frame> {
    let first = frames.first()?;
    let n = frames.len() as u32;
    let mut sums = vec![0u32; first.data.len()];
    for f in frames {
        for (s, b) in sums.iter_mut().zip(&f.data) {
            *s += *b as u32;
        }
    }
    let data = sums.into_iter().map(|sum| ((sum + n / 2) / n) as u8).collect();
    Some(Frame { width: first.width, height: first.height, format: first.format, data })
}

/// CPU compositor for M0: background plus axis-aligned opaque `FillRect` items. No layers, no text.
#[derive(Debug, Default)]
pub struct CpuSolidCompositor;

impl Compositor for CpuSolidCompositor {
    fn render(&mut self, list: &DisplayList) -> Result<Frame, CompError> {
        let bg = list.background;
        let mut frame = Frame::solid(list.width, list.height, [bg.r, bg.g, bg.b, 255]);
        debug_assert_eq!(frame.format, PixelFormat::Rgba8);
        for item in &list.items {
            if let DisplayItem::FillRect { rect, brush: Brush::Solid(c), .. } = item {
                fill(&mut frame, rect.x, rect.y, rect.w, rect.h, *c);
            }
        }
        Ok(frame)
    }
}

fn fill(frame: &mut Frame, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
    let x0 = x.max(0.0) as u32;
    let y0 = y.max(0.0) as u32;
    let x1 = ((x + w).max(0.0) as u32).min(frame.width);
    let y1 = ((y + h).max(0.0) as u32).min(frame.height);
    let a = c.a as u32;
    for row in y0..y1 {
        for col in x0..x1 {
            let i = ((row * frame.width + col) * 4) as usize;
            for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() {
                frame.data[i + k] = ((v as u32 * a + frame.data[i + k] as u32 * (255 - a) + 127) / 255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_background_fills_frame() {
        let list = DisplayList { width: 4, height: 2, background: Rgba::new(1, 2, 3, 255), items: vec![] };
        let f = CpuSolidCompositor.render(&list).unwrap();
        assert_eq!(&f.data[..4], &[1, 2, 3, 255]);
        assert_eq!(f.data.len(), 4 * 2 * 4);
    }

    #[test]
    fn accumulate_averages() {
        let a = Frame::solid(1, 1, [0, 0, 0, 255]);
        let b = Frame::solid(1, 1, [100, 200, 50, 255]);
        assert_eq!(accumulate(&[a, b]).unwrap().data, vec![50, 100, 25, 255]);
    }

    #[test]
    fn shutter_times_span_half_a_frame() {
        let t = Shutter { angle_deg: 180.0, samples: 2 }.sample_times(0.0, 50.0);
        assert_eq!(t, vec![0.0, 5.0]);
    }
}
