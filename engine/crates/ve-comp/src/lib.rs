//! Turns a `DisplayList` into a `Frame`. `Compositor` is the boundary; M0 ships a CPU solid-colour implementation,
//! the `gpu` feature is for the vello + wgpu one (render, readback, motion-blur accumulation).

pub mod blur;
pub mod fx;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod lighting;
#[cfg(feature = "gpu")]
mod textures;
pub mod turbulence;
pub mod warp;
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

/// Largest edge and pixel count any compositor or the cli accepts; one 8192x4320 RGBA frame is 135 MB.
pub const MAX_EDGE: u32 = 8192;
pub const MAX_PIXELS: u64 = 8192 * 4320;

/// The size as the `u16` pair the CPU rasteriser takes, or an error when it is empty or past the caps.
pub fn check_size(width: u32, height: u32) -> Result<(u16, u16), CompError> {
    let bad = || CompError::Render(format!("frame size {width}x{height} is outside 1..={MAX_EDGE} per edge and {MAX_PIXELS} pixels"));
    if width == 0 || height == 0 || width > MAX_EDGE || height > MAX_EDGE || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(bad());
    }
    Ok((u16::try_from(width).map_err(|_| bad())?, u16::try_from(height).map_err(|_| bad())?))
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

/// Mean of equal-size frames in 8-bit. Colours weigh as much as their alpha, so an edge that moves over nothing does not darken.
pub fn accumulate(frames: &[Frame]) -> Option<Frame> {
    let first = frames.first()?;
    let n = frames.len() as u32;
    let mut sums = vec![[0u32; 4]; first.data.len() / 4];
    for f in frames {
        for (sum, &[r, g, b, a]) in sums.iter_mut().zip(f.data.as_chunks::<4>().0) {
            for (s, c) in sum.iter_mut().zip([r, g, b]) {
                *s += u32::from(c) * u32::from(a);
            }
            sum[3] += u32::from(a);
        }
    }
    let mean = |[r, g, b, a]: [u32; 4]| match a {
        0 => [0; 4],
        _ => [((r + a / 2) / a) as u8, ((g + a / 2) / a) as u8, ((b + a / 2) / a) as u8, ((a + n / 2) / n) as u8],
    };
    let data = sums.into_iter().flat_map(mean).collect();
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
    fn check_size_caps_edges_and_pixels() {
        assert_eq!(check_size(8192, 4320).unwrap(), (8192, 4320));
        for (w, h) in [(0, 5), (5, 0), (8193, 1), (65_536, 1), (65_537, 2), (8192, 8192), (u32::MAX, u32::MAX)] {
            assert!(check_size(w, h).is_err(), "{w}x{h}");
        }
    }

    #[cfg(feature = "cpu")]
    #[test]
    fn cpu_compositor_refuses_a_size_that_would_wrap_u16() {
        let list = DisplayList { width: 65_537, height: 2, background: Rgba::new(0, 0, 0, 255), items: vec![] };
        assert!(cpu::CpuCompositor::new().render(&list).is_err());
        let huge = DisplayList { width: 8192, height: 8192, ..list };
        assert!(cpu::CpuCompositor::new().render(&huge).is_err());
    }

    #[test]
    fn shutter_times_span_half_a_frame() {
        let t = Shutter { angle_deg: 180.0, samples: 2 }.sample_times(0.0, 50.0);
        assert_eq!(t, vec![0.0, 5.0]);
    }
}
