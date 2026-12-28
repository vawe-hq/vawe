//! What ffprobe says about a video file: the facts `<video>` exposes to scripts and layout, and the frame times.

use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug, PartialEq)]
pub struct VideoInfo {
    /// Display size: the coded size times the sample aspect ratio.
    pub width: u32,
    pub height: u32,
    pub duration: f64,
    /// Presentation time of every frame in seconds, ascending, relative to the first.
    pub frame_times: Vec<f64>,
    pub matrix: ColorMatrix,
    /// `yuvj420p` and kin: ffmpeg decodes them as full range, which Chrome does not.
    pub jpeg_range_format: Option<String>,
    pub has_alpha: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMatrix {
    Bt601,
    Bt709,
}

impl ColorMatrix {
    pub fn ffmpeg_name(self) -> &'static str {
        match self {
            ColorMatrix::Bt601 => "bt601",
            ColorMatrix::Bt709 => "bt709",
        }
    }
}

pub fn probe(path: &Path) -> Result<VideoInfo, String> {
    let out = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .arg("packet=pts_time:stream=width,height,pix_fmt,sample_aspect_ratio,start_time:format=duration,start_time")
        .args(["-of", "flat"])
        .arg(path)
        .output()
        .map_err(|e| format!("ffprobe did not start: {e}"))?;
    if !out.status.success() {
        return Err(format!("ffprobe: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    parse(&String::from_utf8_lossy(&out.stdout))
}

fn parse(text: &str) -> Result<VideoInfo, String> {
    let mut frame_times = Vec::new();
    let (mut w, mut h, mut sar) = (0u32, 0u32, (1.0, 1.0));
    let mut pix_fmt = String::new();
    let (mut duration, mut start) = (f64::NAN, 0.0f64);
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim_matches('"');
        if key.starts_with("packets.packet.") && key.ends_with(".pts_time") {
            if let Ok(t) = value.parse::<f64>() {
                frame_times.push(t);
            }
        } else if key.ends_with(".width") {
            w = value.parse().unwrap_or(0);
        } else if key.ends_with(".height") {
            h = value.parse().unwrap_or(0);
        } else if key.ends_with(".sample_aspect_ratio") {
            if let Some((a, b)) = value.split_once(':')
                && let (Ok(a), Ok(b)) = (a.parse::<f64>(), b.parse::<f64>())
                && a > 0.0
                && b > 0.0
            {
                sar = (a, b);
            }
        } else if key.ends_with(".pix_fmt") {
            pix_fmt = value.to_string();
        } else if key == "format.duration" {
            duration = value.parse().unwrap_or(f64::NAN);
        } else if key == "format.start_time" {
            start = value.parse().unwrap_or(0.0);
        }
    }
    if w == 0 || h == 0 || frame_times.is_empty() {
        return Err("no video stream with frames".into());
    }
    frame_times.sort_by(|a, b| a.total_cmp(b));
    for t in &mut frame_times {
        *t -= start;
    }
    let last = frame_times[frame_times.len() - 1];
    let duration = if duration.is_finite() && duration > 0.0 { duration } else { last };
    // Chrome (measured in 854x480, 1278x718, 1280x720 clips) picks the matrix by frame height and ignores the stream's colour tag.
    let matrix = if h >= 720 { ColorMatrix::Bt709 } else { ColorMatrix::Bt601 };
    Ok(VideoInfo {
        width: (w as f64 * sar.0 / sar.1).round().max(1.0) as u32,
        height: h,
        duration,
        frame_times,
        matrix,
        jpeg_range_format: pix_fmt.strip_prefix("yuvj").map(|rest| format!("yuv{rest}")),
        has_alpha: pix_fmt.contains("yuva") || pix_fmt.contains("rgba") || pix_fmt.contains("bgra") || pix_fmt.contains("gbrap"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_times_are_sorted_and_relative_to_the_start() {
        let text = "packets.packet.0.pts_time=\"1.100000\"\npackets.packet.1.pts_time=\"1.200000\"\npackets.packet.2.pts_time=\"1.000000\"\nstreams.stream.0.width=320\nstreams.stream.0.height=180\nstreams.stream.0.sample_aspect_ratio=\"2:1\"\nformat.start_time=\"1.000000\"\nformat.duration=\"0.300000\"\n";
        let info = parse(text).unwrap();
        assert_eq!(info.width, 640);
        assert_eq!(info.height, 180);
        assert_eq!(info.matrix, ColorMatrix::Bt601);
        assert_eq!(parse(&text.replace("height=180", "height=720")).unwrap().matrix, ColorMatrix::Bt709);
        assert!((info.frame_times[1] - 0.1).abs() < 1e-9 && info.frame_times[0] == 0.0);
    }

    #[test]
    fn a_file_without_frames_is_an_error() {
        assert!(parse("streams.stream.0.width=320\nstreams.stream.0.height=180\n").is_err());
    }
}
