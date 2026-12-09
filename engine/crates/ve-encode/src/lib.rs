//! Frames out. `Frame` is the pixel type shared by ve-comp and the CLI; `FrameSink` is where finished frames go.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba8,
    Bgra8,
}

impl PixelFormat {
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            PixelFormat::Rgba8 => "rgba",
            PixelFormat::Bgra8 => "bgra",
        }
    }
}

/// Tightly packed, 4 bytes a pixel, straight (non-premultiplied) alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub data: Vec<u8>,
}

impl Frame {
    pub fn solid(width: u32, height: u32, rgba: [u8; 4]) -> Frame {
        let mut data = Vec::with_capacity(width as usize * height as usize * 4);
        for _ in 0..(width as usize * height as usize) {
            data.extend_from_slice(&rgba);
        }
        Frame { width, height, format: PixelFormat::Rgba8, data }
    }

    /// Mean absolute difference per channel, 0..=255. `None` when the sizes or formats differ.
    pub fn mean_abs_diff(&self, other: &Frame) -> Option<f64> {
        if self.width != other.width || self.height != other.height || self.format != other.format || self.data.is_empty() {
            return None;
        }
        let sum: u64 = self.data.iter().zip(&other.data).map(|(a, b)| a.abs_diff(*b) as u64).sum();
        Some(sum as f64 / self.data.len() as f64)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum EncodeError {
    #[error("ffmpeg is not installed or not on PATH")]
    FfmpegMissing,
    #[error("ffmpeg failed: {0}")]
    FfmpegFailed(String),
    #[error("frame is {got:?} but the sink expects {want:?}")]
    SizeMismatch { got: (u32, u32), want: (u32, u32) },
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("png: {0}")]
    Png(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EncodeSummary {
    pub frames: u64,
}

pub trait FrameSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), EncodeError>;
    fn finish(&mut self) -> Result<EncodeSummary, EncodeError>;
}

#[derive(Clone, Debug)]
pub struct EncodeConfig {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub format: PixelFormat,
    pub crf: u8,
    pub out: PathBuf,
}

/// Pipes raw frames into one ffmpeg process (H.264, yuv420p, faststart).
pub struct FfmpegSink {
    child: Child,
    stdin: Option<ChildStdin>,
    size: (u32, u32),
    frames: u64,
}

impl FfmpegSink {
    pub fn spawn(cfg: &EncodeConfig) -> Result<FfmpegSink, EncodeError> {
        let mut child = Command::new("ffmpeg")
            .args(["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", cfg.format.ffmpeg_name()])
            .args(["-s", &format!("{}x{}", cfg.width, cfg.height), "-framerate", &cfg.fps.to_string(), "-i", "pipe:0"])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", &cfg.crf.to_string(), "-pix_fmt", "yuv420p", "-movflags", "+faststart"])
            .arg(&cfg.out)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { EncodeError::FfmpegMissing } else { e.into() })?;
        let stdin = child.stdin.take();
        Ok(FfmpegSink { child, stdin, size: (cfg.width, cfg.height), frames: 0 })
    }
}

impl FrameSink for FfmpegSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), EncodeError> {
        if (frame.width, frame.height) != self.size {
            return Err(EncodeError::SizeMismatch { got: (frame.width, frame.height), want: self.size });
        }
        let stdin = self.stdin.as_mut().ok_or_else(|| EncodeError::FfmpegFailed("sink already finished".into()))?;
        stdin.write_all(&frame.data).map_err(|e| EncodeError::FfmpegFailed(format!("pipe closed: {e}")))?;
        self.frames += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<EncodeSummary, EncodeError> {
        drop(self.stdin.take());
        let mut err = String::new();
        if let Some(mut s) = self.child.stderr.take() {
            std::io::Read::read_to_string(&mut s, &mut err)?;
        }
        if !self.child.wait()?.success() {
            return Err(EncodeError::FfmpegFailed(err.trim().to_string()));
        }
        Ok(EncodeSummary { frames: self.frames })
    }
}

/// Drops frames; counts them. For `bench`.
#[derive(Debug, Default)]
pub struct NullSink {
    frames: u64,
}

impl FrameSink for NullSink {
    fn write_frame(&mut self, _frame: &Frame) -> Result<(), EncodeError> {
        self.frames += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<EncodeSummary, EncodeError> {
        Ok(EncodeSummary { frames: self.frames })
    }
}

/// Keeps frames in memory. For tests and the conformance runner.
#[derive(Debug, Default)]
pub struct MemorySink {
    pub frames: Vec<Frame>,
}

impl FrameSink for MemorySink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), EncodeError> {
        self.frames.push(frame.clone());
        Ok(())
    }

    fn finish(&mut self) -> Result<EncodeSummary, EncodeError> {
        Ok(EncodeSummary { frames: self.frames.len() as u64 })
    }
}

pub fn write_png(frame: &Frame, path: &Path) -> Result<(), EncodeError> {
    let mut rgba = frame.data.clone();
    if frame.format == PixelFormat::Bgra8 {
        for px in rgba.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
    }
    let file = std::fs::File::create(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), frame.width, frame.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| EncodeError::Png(e.to_string()))?;
    w.write_image_data(&rgba).map_err(|e| EncodeError::Png(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_of_equal_frames_is_zero() {
        let a = Frame::solid(2, 2, [10, 20, 30, 255]);
        assert_eq!(a.mean_abs_diff(&a.clone()), Some(0.0));
        assert_eq!(a.mean_abs_diff(&Frame::solid(2, 2, [11, 20, 30, 255])), Some(0.25));
    }
}
