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

    /// Stops the sink after a failure and discards what it wrote.
    fn abort(&mut self) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Final,
    Draft,
    Small,
    /// ProRes 4444 with the alpha of the frames.
    Alpha,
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
    /// A second output from the same frames: ProRes 422 HQ tagged BT.709, the master of vawe's `--master prores`.
    pub prores: Option<PathBuf>,
    pub out: PathBuf,
}

/// `<out>.prores.mov`, next to the mp4.
pub fn prores_path(out: &Path) -> PathBuf {
    let s = out.to_string_lossy();
    PathBuf::from(format!("{}.prores.mov", s.strip_suffix(".mp4").unwrap_or(&s)))
}

// ffmpeg's RGB to YUV default is BT.601 and untagged: the matrix is named and the tags set.
const PRORES_ARGS: [&str; 20] = [
    "-map",
    "0:v",
    "-vf",
    "scale=out_color_matrix=bt709:out_range=tv,format=yuv422p10le,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv",
    "-c:v",
    "prores_ks",
    "-profile:v",
    "3",
    "-pix_fmt",
    "yuv422p10le",
    "-vendor",
    "apl0",
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];

const H264_BT709: &str = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv";
const H264_BT709_DITHERED: &str = "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,noise=alls=3:allf=t:all_seed=7,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv";

const COLOUR_TAGS: [&str; 8] = ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"];

const PRORES_4444_ARGS: [&str; 20] = [
    "-vf",
    "scale=out_color_matrix=bt709:out_range=tv,format=yuva444p10le,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv",
    "-c:v",
    "prores_ks",
    "-profile:v",
    "4",
    "-pix_fmt",
    "yuva444p10le",
    "-alpha_bits",
    "16",
    "-vendor",
    "apl0",
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];

fn h264_args(quality: Quality, videotoolbox: bool) -> Vec<&'static str> {
    let dithered = quality == Quality::Final && !videotoolbox;
    let codec: &[&str] = match (quality, videotoolbox) {
        (Quality::Draft, true) => &["-c:v", "h264_videotoolbox", "-b:v", "20M"],
        (Quality::Small, true) => &["-c:v", "h264_videotoolbox", "-b:v", "6M"],
        (_, true) => &["-c:v", "h264_videotoolbox", "-b:v", "60M"],
        (Quality::Draft, false) => &["-c:v", "libx264", "-preset", "ultrafast", "-crf", "20"],
        (Quality::Small, false) => &["-c:v", "libx264", "-profile:v", "high", "-preset", "fast", "-crf", "24"],
        // Preset faster leaves a 48 px flat band on the dark ramp of tests/media/render-banding.test.mjs.
        (_, false) => &["-c:v", "libx264", "-profile:v", "high", "-preset", "fast", "-crf", "16", "-x264-params", "aq-mode=3:threads=16"],
    };
    let filter = if dithered { H264_BT709_DITHERED } else { H264_BT709 };
    [&["-vf", filter], codec, &["-pix_fmt", "yuv420p"], &COLOUR_TAGS, &["-movflags", "+faststart"]].concat()
}

fn codec_args(quality: Quality, videotoolbox: bool) -> Vec<&'static str> {
    if quality == Quality::Alpha { PRORES_4444_ARGS.to_vec() } else { h264_args(quality, videotoolbox) }
}

/// A path ffmpeg cannot read as an option: one that starts with `-` gets a `./`.
fn path_arg(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    if text.starts_with('-') { format!("./{text}") } else { text }
}

/// The ffmpeg arguments for one encode.
/// Preset `faster` measured a third less x264 CPU than `fast` at equal SSIM and PSNR on vawe films; x264 bytes depend on `threads`.
pub fn ffmpeg_args(cfg: &EncodeConfig) -> Vec<String> {
    let mut args: Vec<String> = ["-y", "-hide_banner", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", cfg.format.ffmpeg_name()].map(String::from).into();
    args.extend(["-s".into(), format!("{}x{}", cfg.width, cfg.height), "-framerate".into(), cfg.fps.to_string(), "-i".into(), "pipe:0".into()]);
    if let Some(audio) = &cfg.audio {
        args.extend([
            "-protocol_whitelist".into(),
            "file".into(),
            "-i".into(),
            path_arg(audio),
            "-map".into(),
            "0:v".into(),
            "-map".into(),
            "1:a".into(),
            "-c:a".into(),
            "aac".into(),
            "-shortest".into(),
        ]);
    }
    args.extend(codec_args(cfg.quality, cfg.videotoolbox).into_iter().map(String::from));
    args.push(path_arg(&cfg.out));
    if let Some(prores) = &cfg.prores {
        args.extend(PRORES_ARGS.map(String::from));
        args.push(path_arg(prores));
    }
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
    stderr: Option<std::thread::JoinHandle<String>>,
    outputs: Vec<PathBuf>,
    size: (u32, u32),
    frames: u64,
    done: bool,
}

const STDERR_TAIL: usize = 2000;

fn tail(s: &str) -> String {
    let s = s.trim();
    let start = s.len().saturating_sub(STDERR_TAIL);
    let start = (start..=s.len()).find(|i| s.is_char_boundary(*i)).unwrap_or(s.len());
    s[start..].to_string()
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
        // A full stderr pipe would stall ffmpeg, so a thread drains it for the whole run.
        let stderr = child.stderr.take().map(|mut s| {
            std::thread::spawn(move || {
                let mut text = String::new();
                let mut bytes = Vec::new();
                let _ = std::io::Read::read_to_end(&mut s, &mut bytes);
                text.push_str(&String::from_utf8_lossy(&bytes));
                text
            })
        });
        Ok(FfmpegSink {
            child,
            stdin,
            stderr,
            outputs: std::iter::once(cfg.out.clone()).chain(cfg.prores.clone()).collect(),
            size: (cfg.width, cfg.height),
            frames: 0,
            done: false,
        })
    }

    fn remove_outputs(&self) {
        for out in &self.outputs {
            let _ = std::fs::remove_file(out);
        }
    }

    fn collect_stderr(&mut self) -> String {
        self.stderr.take().and_then(|h| h.join().ok()).map(|t| tail(&t)).unwrap_or_default()
    }

    /// Stops ffmpeg, deletes the partial output and returns the error with ffmpeg's last words.
    fn fail(&mut self, reason: &str) -> EncodeError {
        drop(self.stdin.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
        let err = self.collect_stderr();
        self.remove_outputs();
        self.done = true;
        if err.is_empty() { EncodeError::FfmpegFailed(reason.to_string()) } else { EncodeError::FfmpegFailed(format!("{reason}: {err}")) }
    }
}

impl Drop for FfmpegSink {
    fn drop(&mut self) {
        if !self.done {
            self.abort();
        }
    }
}

impl FrameSink for FfmpegSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), EncodeError> {
        if (frame.width, frame.height) != self.size {
            return Err(EncodeError::SizeMismatch { got: (frame.width, frame.height), want: self.size });
        }
        let Some(stdin) = self.stdin.as_mut() else { return Err(EncodeError::FfmpegFailed("sink already finished".into())) };
        if let Err(e) = stdin.write_all(&frame.data) {
            return Err(self.fail(&format!("pipe closed: {e}")));
        }
        self.frames += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<EncodeSummary, EncodeError> {
        drop(self.stdin.take());
        let status = match self.child.wait() {
            Ok(s) => s,
            Err(e) => return Err(self.fail(&format!("wait: {e}"))),
        };
        let err = self.collect_stderr();
        self.done = true;
        if !status.success() {
            self.remove_outputs();
            return Err(EncodeError::FfmpegFailed(err));
        }
        Ok(EncodeSummary { frames: self.frames })
    }

    fn abort(&mut self) {
        if !self.done {
            let _ = self.fail("aborted");
        }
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
        EncodeConfig {
            width: 64,
            height: 36,
            fps: 30.0,
            format: PixelFormat::Rgba8,
            quality,
            videotoolbox,
            audio: audio.map(PathBuf::from),
            prores: None,
            out: PathBuf::from("o.mp4"),
        }
    }

    #[test]
    fn final_args_keep_the_quality_of_vawe_master() {
        let a = ffmpeg_args(&cfg(Quality::Final, false, None)).join(" ");
        assert!(a.contains("-profile:v high -preset fast -crf 16 -x264-params aq-mode=3:threads=16"), "{a}");
        assert!(a.contains("noise=alls=3:allf=t:all_seed=7"), "{a}");
        assert!(a.ends_with("o.mp4"));
    }

    #[test]
    fn every_mp4_is_converted_to_bt709_and_tagged() {
        for quality in [Quality::Draft, Quality::Small, Quality::Final] {
            for videotoolbox in [false, true] {
                let a = ffmpeg_args(&cfg(quality, videotoolbox, None)).join(" ");
                assert!(a.contains("-vf scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"), "{a}");
                assert!(a.contains("-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv"), "{a}");
            }
        }
    }

    #[test]
    fn prores_is_a_second_bt709_tagged_output_next_to_the_mp4() {
        assert_eq!(prores_path(Path::new("out/x.mp4")), PathBuf::from("out/x.prores.mov"));
        assert_eq!(prores_path(Path::new("out/x")), PathBuf::from("out/x.prores.mov"));
        let mut c = cfg(Quality::Final, false, Some("a.wav"));
        c.prores = Some(prores_path(&c.out));
        let a = ffmpeg_args(&c);
        let at = a.iter().position(|x| x == "o.mp4").unwrap();
        let (first, second) = (a[..=at].join(" "), a[at + 1..].join(" "));
        assert!(first.contains("libx264") && !first.contains("prores"), "{first}");
        assert!(second.starts_with("-map 0:v -vf scale=out_color_matrix=bt709:out_range=tv,format=yuv422p10le,setparams="), "{second}");
        assert!(second.contains("-c:v prores_ks -profile:v 3 -pix_fmt yuv422p10le -vendor apl0"), "{second}");
        assert!(second.contains("-colorspace bt709 -color_primaries bt709 -color_trc bt709 -color_range tv"), "{second}");
        assert!(second.ends_with("o.prores.mov"), "{second}");
    }

    #[test]
    fn prores_file_is_written_when_ffmpeg_is_there() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ve-encode-prores-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = cfg(Quality::Draft, false, None);
        c.out = dir.join("o.mp4");
        c.prores = Some(prores_path(&c.out));
        let mut sink = FfmpegSink::spawn(&c).unwrap();
        for _ in 0..3 {
            sink.write_frame(&Frame::solid(64, 36, [1, 2, 3, 255])).unwrap();
        }
        sink.finish().unwrap();
        assert!(std::fs::metadata(dir.join("o.prores.mov")).unwrap().len() > 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn draft_args_are_fast_and_flags_switch_codec_and_audio() {
        let a = ffmpeg_args(&cfg(Quality::Draft, false, None)).join(" ");
        assert!(a.contains("-preset ultrafast -crf 20") && !a.contains("noise="), "{a}");
        let v = ffmpeg_args(&cfg(Quality::Draft, true, Some("a.wav"))).join(" ");
        assert!(v.contains("h264_videotoolbox") && v.contains("-i a.wav") && v.contains("-shortest"), "{v}");
    }

    #[test]
    fn a_dying_ffmpeg_gives_its_stderr_and_leaves_no_output() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ve-encode-fail-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("o.mp4");
        let mut c = cfg(Quality::Draft, false, Some("/nonexistent/audio.wav"));
        c.out = out.clone();
        let mut sink = FfmpegSink::spawn(&c).unwrap();
        let frame = Frame::solid(64, 36, [1, 2, 3, 255]);
        let mut err = None;
        for _ in 0..200 {
            if let Err(e) = sink.write_frame(&frame) {
                err = Some(e);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let msg = match err {
            Some(e) => e.to_string(),
            None => sink.finish().unwrap_err().to_string(),
        };
        assert!(msg.contains("audio.wav"), "{msg}");
        assert!(!out.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
