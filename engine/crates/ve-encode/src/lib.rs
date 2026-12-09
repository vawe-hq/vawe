//! Frames out. `Frame` is the pixel type shared by ve-comp and the CLI; `FrameSink` is where finished frames go.

use std::collections::BTreeMap;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Final,
    Draft,
}

#[derive(Clone, Debug)]
pub struct EncodeConfig {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub format: PixelFormat,
    pub quality: Quality,
    pub videotoolbox: bool,
    /// An audio file muxed in as AAC, cut to the video length.
    pub audio: Option<PathBuf>,
    pub out: PathBuf,
}

const DITHER: &str = "noise=alls=3:allf=t:all_seed=7";

fn codec_args(quality: Quality, videotoolbox: bool) -> Vec<&'static str> {
    match (quality, videotoolbox) {
        (Quality::Draft, true) => vec!["-c:v", "h264_videotoolbox", "-b:v", "20M", "-pix_fmt", "yuv420p", "-movflags", "+faststart"],
        (Quality::Final, true) => vec!["-c:v", "h264_videotoolbox", "-b:v", "60M", "-pix_fmt", "yuv420p", "-movflags", "+faststart"],
        (Quality::Draft, false) => vec!["-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "ultrafast", "-crf", "20", "-movflags", "+faststart"],
        (Quality::Final, false) => vec![
            "-vf", DITHER, "-c:v", "libx264", "-pix_fmt", "yuv420p", "-profile:v", "high", "-preset", "fast", "-crf", "16", "-x264-params", "aq-mode=3", "-movflags", "+faststart",
        ],
    }
}

/// A path ffmpeg cannot read as an option: one that starts with `-` gets a `./`.
fn path_arg(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if text.starts_with('-') { format!("./{text}") } else { text }
}

/// The ffmpeg argument list for one encode; the x264 settings are those of `x264Args` in render-page.mjs of the vawe repo.
pub fn ffmpeg_args(cfg: &EncodeConfig) -> Vec<String> {
    let mut args: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", cfg.format.ffmpeg_name()].map(String::from).into();
    args.extend(["-s".into(), format!("{}x{}", cfg.width, cfg.height), "-framerate".into(), cfg.fps.to_string(), "-i".into(), "pipe:0".into()]);
    if let Some(audio) = &cfg.audio {
        args.extend(["-protocol_whitelist".into(), "file".into(), "-i".into(), path_arg(audio), "-map".into(), "0:v".into(), "-map".into(), "1:a".into(), "-c:a".into(), "aac".into(), "-shortest".into()]);
    }
    args.extend(codec_args(cfg.quality, cfg.videotoolbox).into_iter().map(String::from));
    args.push(path_arg(&cfg.out));
    args
}

/// Holds out-of-order items and releases them in index order, starting at 0.
#[derive(Debug)]
pub struct ReorderBuffer<T> {
    next: u64,
    pending: BTreeMap<u64, T>,
}

impl<T> Default for ReorderBuffer<T> {
    fn default() -> Self {
        ReorderBuffer { next: 0, pending: BTreeMap::new() }
    }
}

impl<T> ReorderBuffer<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds item `index`; returns every item that is now next in order.
    pub fn push(&mut self, index: u64, item: T) -> Vec<T> {
        self.pending.insert(index, item);
        let mut ready = Vec::new();
        while let Some(item) = self.pending.remove(&self.next) {
            ready.push(item);
            self.next += 1;
        }
        ready
    }

    pub fn next_index(&self) -> u64 {
        self.next
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Pipes raw frames into one ffmpeg process.
pub struct FfmpegSink {
    child: Child,
    stdin: Option<ChildStdin>,
    size: (u32, u32),
    frames: u64,
}

impl FfmpegSink {
    pub fn spawn(cfg: &EncodeConfig) -> Result<FfmpegSink, EncodeError> {
        let mut child = Command::new("ffmpeg")
            .args(ffmpeg_args(cfg))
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

/// Reads a png as an 8-bit RGBA frame (gray, gray+alpha, RGB and indexed colour are expanded).
pub fn read_png(path: &Path) -> Result<Frame, EncodeError> {
    let file = std::fs::File::open(path)?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(file));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| EncodeError::Png(e.to_string()))?;
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or_else(|| EncodeError::Png("image too large".into()))?];
    let info = reader.next_frame(&mut buf).map_err(|e| EncodeError::Png(e.to_string()))?;
    let px = &buf[..info.buffer_size()];
    let data = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Indexed => return Err(EncodeError::Png("indexed png was not expanded".into())),
    };
    Ok(Frame { width: info.width, height: info.height, format: PixelFormat::Rgba8, data })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_and_audio_paths_never_read_as_options() {
        let args = ffmpeg_args(&EncodeConfig { out: PathBuf::from("-evil.mp4"), ..cfg(Quality::Draft, false, Some("-a.wav")) });
        assert_eq!(args.last().unwrap(), "./-evil.mp4");
        let i = args.iter().position(|a| a == "-protocol_whitelist").unwrap();
        assert_eq!(args[i + 1..i + 4], ["file", "-i", "./-a.wav"]);
        assert_eq!(ffmpeg_args(&EncodeConfig { out: PathBuf::from("/tmp/out.mp4"), ..cfg(Quality::Draft, false, None) }).last().unwrap(), "/tmp/out.mp4");
    }

    #[test]
    fn diff_of_equal_frames_is_zero() {
        let a = Frame::solid(2, 2, [10, 20, 30, 255]);
        assert_eq!(a.mean_abs_diff(&a.clone()), Some(0.0));
        assert_eq!(a.mean_abs_diff(&Frame::solid(2, 2, [11, 20, 30, 255])), Some(0.25));
    }

    #[test]
    fn png_round_trips() {
        let dir = std::env::temp_dir().join(format!("ve-encode-png-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.png");
        let f = Frame::solid(3, 2, [9, 8, 7, 255]);
        write_png(&f, &path).unwrap();
        assert_eq!(read_png(&path).unwrap(), f);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reorder_releases_in_index_order() {
        let mut r = ReorderBuffer::new();
        assert!(r.push(2, 'c').is_empty());
        assert!(r.push(1, 'b').is_empty());
        assert_eq!(r.push(0, 'a'), vec!['a', 'b', 'c']);
        assert_eq!(r.push(3, 'd'), vec!['d']);
        assert!(r.is_empty());
        assert_eq!(r.next_index(), 4);
    }

    fn cfg(quality: Quality, videotoolbox: bool, audio: Option<&str>) -> EncodeConfig {
        EncodeConfig { width: 64, height: 36, fps: 30.0, format: PixelFormat::Rgba8, quality, videotoolbox, audio: audio.map(PathBuf::from), out: PathBuf::from("o.mp4") }
    }

    #[test]
    fn final_args_match_vawe_master() {
        let a = ffmpeg_args(&cfg(Quality::Final, false, None)).join(" ");
        assert!(a.contains("-preset fast -crf 16 -x264-params aq-mode=3"), "{a}");
        assert!(a.contains("noise=alls=3:allf=t:all_seed=7"), "{a}");
        assert!(a.ends_with("o.mp4"));
    }

    #[test]
    fn draft_args_are_fast_and_flags_switch_codec_and_audio() {
        let a = ffmpeg_args(&cfg(Quality::Draft, false, None)).join(" ");
        assert!(a.contains("-preset ultrafast -crf 20") && !a.contains("noise="), "{a}");
        let v = ffmpeg_args(&cfg(Quality::Draft, true, Some("a.wav"))).join(" ");
        assert!(v.contains("h264_videotoolbox") && v.contains("-i a.wav") && v.contains("-shortest"), "{v}");
    }
}
