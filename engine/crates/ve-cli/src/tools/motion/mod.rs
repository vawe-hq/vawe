//! `render --motion`: camera and object motion measured from the final frames, so any page kind (HTML, canvas, WebGPU, video) gets it.
//! It runs in the ordered sink, so the result is the same for any worker count.

pub mod blocks;
pub mod camera;
pub mod groups;
pub mod luma;

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use ve_encode::{EncodeError, EncodeSummary, Frame, FrameSink};

use crate::exit::CliError;
use blocks::{BLOCK, Block};
use camera::Sample;
use luma::Level;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Camera {
    /// Output pixels per second of the frame centre.
    pub tx: f64,
    pub ty: f64,
    /// Natural log of the zoom per second: 0 is no zoom, above 0 zooms in.
    pub scale: f64,
    /// Degrees per second, clockwise on screen.
    pub rot: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: u32,
    pub area: f64,
    pub cx: f64,
    pub cy: f64,
    /// Output pixels per second against the camera.
    pub vx: f64,
    pub vy: f64,
    pub speed: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameMotion {
    pub t: f64,
    pub camera: Camera,
    pub moving_share: f64,
    pub known_share: f64,
    pub groups: Vec<Group>,
}

pub struct MotionAnalyzer {
    fps: f64,
    first_frame: u64,
    size: (u32, u32),
    factor: usize,
    grid: (usize, usize),
    prev: Option<(Level, Level)>,
    tracker: groups::Tracker,
    pub frames: Vec<FrameMotion>,
    pub spent: Duration,
}

impl MotionAnalyzer {
    pub fn new(fps: f64, first_frame: u64) -> MotionAnalyzer {
        MotionAnalyzer {
            fps,
            first_frame,
            size: (0, 0),
            factor: 1,
            grid: (0, 0),
            prev: None,
            tracker: groups::Tracker::default(),
            frames: Vec::new(),
            spent: Duration::ZERO,
        }
    }

    pub fn push(&mut self, frame: &Frame) {
        let start = Instant::now();
        if self.prev.is_none() {
            self.size = (frame.width, frame.height);
            self.factor = luma::factor(frame.width, frame.height);
        }
        let plane = luma::blur(&luma::downscale(frame, self.factor));
        let half = Level::new(luma::half(&plane));
        let cur = Level::new(plane);
        self.grid = blocks::grid(&cur);
        let t = (self.first_frame + self.frames.len() as u64) as f64 / self.fps;
        let motion = match &self.prev {
            Some((prev, prev_half)) => self.measure(t, &blocks::match_blocks(&cur, prev, &half, prev_half)),
            None => self.still(t, &cur),
        };
        self.frames.push(motion);
        self.prev = Some((cur, half));
        self.spent += start.elapsed();
    }

    /// Frame 0 has no previous frame: no motion, and every textured block counts as known.
    fn still(&self, t: f64, cur: &Level) -> FrameMotion {
        let (cols, rows) = self.grid;
        FrameMotion { t, camera: Camera::default(), moving_share: 0.0, known_share: share(blocks::textured(cur), cols * rows), groups: Vec::new() }
    }

    fn measure(&mut self, t: f64, blocks: &[Block]) -> FrameMotion {
        let (cols, rows) = self.grid;
        let half_block = BLOCK as f64 / 2.0;
        let (cx, cy) = (cols as f64 * BLOCK as f64 / 2.0, rows as f64 * BLOCK as f64 / 2.0);
        let centre = |i: usize| ((i % cols) as f64 * BLOCK as f64 + half_block, (i / cols) as f64 * BLOCK as f64 + half_block);
        let samples: Vec<(usize, Sample)> = blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match *b {
                Block::Moved { u, v } => {
                    let (x, y) = centre(i);
                    Some((i, Sample { x: x - cx - u, y: y - cy - v, u, v }))
                }
                _ => None,
            })
            .collect();
        let model = camera::fit(&samples.iter().map(|(_, s)| *s).collect::<Vec<_>>());
        let mut residual = vec![None; blocks.len()];
        for (i, s) in &samples {
            let (mu, mv) = model.motion_at(s.x, s.y);
            let r = (s.u - mu, s.v - mv);
            if r.0.hypot(r.1) >= groups::MIN_SPEED {
                residual[*i] = Some(r);
            }
        }
        let moving = residual.iter().filter(|r| r.is_some()).count();
        let found = groups::components(&residual, cols, rows);
        let mean = |g: &[usize], f: &dyn Fn(usize) -> (f64, f64)| {
            let n = g.len() as f64;
            let (sx, sy) = g.iter().map(|&i| f(i)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            (sx / n, sy / n)
        };
        let screen_of = |i: usize| blocks[i].moved().unwrap_or_default();
        let residual_of = |i: usize| residual[i].unwrap_or_default();
        let screen: Vec<(f64, f64)> = found.iter().map(|g| mean(g, &screen_of)).collect();
        let ids = self.tracker.assign(&found, &screen, cols, rows, BLOCK);
        let (k, fps) = (self.factor as f64, self.fps);
        let mut groups: Vec<Group> = found
            .iter()
            .zip(&ids)
            .map(|(g, &id)| {
                let (x, y) = mean(g, &centre);
                // Median, not mean: blocks on the group's edge hold both the group and what it covers.
                let (vx, vy) = (camera::median(g.iter().map(|&i| residual_of(i).0).collect()), camera::median(g.iter().map(|&i| residual_of(i).1).collect()));
                let (vx, vy) = (vx * k * fps, vy * k * fps);
                Group { id, area: share(g.len(), blocks.len()), cx: x * k, cy: y * k, vx, vy, speed: vx.hypot(vy) }
            })
            .collect();
        groups.sort_by_key(|g| g.id);
        let zoom = (1.0 + model.a).hypot(model.b);
        let camera = Camera { tx: model.tx * k * fps, ty: model.ty * k * fps, scale: zoom.ln() * fps, rot: model.b.atan2(1.0 + model.a).to_degrees() * fps };
        FrameMotion { t, camera, moving_share: share(moving, samples.len()), known_share: share(samples.len(), blocks.len()), groups }
    }

    pub fn to_json(&self) -> String {
        let mut o = String::new();
        let _ = write!(
            o,
            "{{\"v\":1,\"fps\":{},\"w\":{},\"h\":{},\"grid\":[{},{}],\"frames\":[",
            num(self.fps),
            self.size.0,
            self.size.1,
            self.grid.0,
            self.grid.1
        );
        for (i, f) in self.frames.iter().enumerate() {
            let c = &f.camera;
            let _ = write!(
                o,
                "{}\n{{\"t\":{},\"camera\":{{\"tx\":{},\"ty\":{},\"scale\":{},\"rot\":{}}},\"moving_share\":{},\"known_share\":{},\"groups\":[",
                if i == 0 { "" } else { "," },
                num(f.t),
                num(c.tx),
                num(c.ty),
                num(c.scale),
                num(c.rot),
                num(f.moving_share),
                num(f.known_share)
            );
            for (j, g) in f.groups.iter().enumerate() {
                let _ = write!(
                    o,
                    "{}{{\"id\":{},\"area\":{},\"cx\":{},\"cy\":{},\"vx\":{},\"vy\":{},\"speed\":{}}}",
                    if j == 0 { "" } else { "," },
                    g.id,
                    num(g.area),
                    num(g.cx),
                    num(g.cy),
                    num(g.vx),
                    num(g.vy),
                    num(g.speed)
                );
            }
            o.push_str("]}");
        }
        o.push_str("\n]}\n");
        o
    }

    pub fn write(&self, path: &Path) -> Result<(), CliError> {
        std::fs::write(path, self.to_json()).map_err(|e| CliError::io(path, &e))
    }

    pub fn ms_per_frame(&self) -> f64 {
        self.spent.as_secs_f64() * 1000.0 / self.frames.len().max(1) as f64
    }
}

fn share(part: usize, whole: usize) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 / whole as f64 }
}

/// Three decimals, without trailing zeros or a negative zero.
fn num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.into() }
}

/// Passes every frame on to `inner` and measures it on the way, in frame order.
pub struct MotionSink<'a> {
    pub inner: &'a mut dyn FrameSink,
    pub analyzer: MotionAnalyzer,
}

impl FrameSink for MotionSink<'_> {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), EncodeError> {
        self.analyzer.push(frame);
        self.inner.write_frame(frame)
    }

    fn finish(&mut self) -> Result<EncodeSummary, EncodeError> {
        self.inner.finish()
    }

    fn abort(&mut self) {
        self.inner.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ve_encode::PixelFormat;

    /// A frame of hashed 6-pixel grey cells, its content shifted right by `dx` output pixels.
    fn textured(w: u32, h: u32, dx: i64) -> Frame {
        let cell = |x: i64, y: i64| {
            let mut v = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            v ^= v >> 13;
            v = v.wrapping_mul(0x5bd1_e995);
            (v >> 7) as u8
        };
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h as i64 {
            for x in 0..w as i64 {
                let g = cell((x - dx).div_euclid(6), y.div_euclid(6));
                data.extend_from_slice(&[g, g, g, 255]);
            }
        }
        Frame { width: w, height: h, format: PixelFormat::Rgba8, data }
    }

    #[test]
    fn a_pan_reads_as_camera_motion_and_frame_zero_is_still() {
        let mut a = MotionAnalyzer::new(30.0, 0);
        for i in 0..4 {
            a.push(&textured(480, 270, 4 * i));
        }
        assert_eq!(a.frames[0].camera, Camera::default());
        for f in &a.frames[1..] {
            assert!((f.camera.tx - 120.0).abs() < 6.0 && f.camera.ty.abs() < 6.0, "{:?}", f.camera);
            assert!(f.camera.scale.abs() < 0.02 && f.camera.rot.abs() < 0.5, "{:?}", f.camera);
            assert!(f.known_share > 0.8 && f.moving_share < 0.05 && f.groups.is_empty(), "{f:?}");
        }
        let json = a.to_json();
        assert!(json.starts_with("{\"v\":1,\"fps\":30,\"w\":480,\"h\":270,\"grid\":[30,16],\"frames\":[\n{\"t\":0,\"camera\":{\"tx\":0,"), "{json}");
    }

    /// CPU seconds of this process from `ps`, in 10 ms steps: wall time on a loaded machine counts other processes.
    fn cpu_ms() -> f64 {
        let out = std::process::Command::new("ps").args(["-o", "time=", "-p", &std::process::id().to_string()]).output().expect("ps runs");
        let text = String::from_utf8_lossy(&out.stdout);
        text.trim().split(':').fold(0.0, |acc, part| acc * 60.0 + part.parse::<f64>().expect("ps time")) * 1000.0
    }

    /// `cargo test --release -p ve-cli --lib motion_cost -- --ignored --nocapture`: CPU ms per 1080p frame.
    #[test]
    #[ignore]
    fn motion_cost_at_1080p() {
        const PASSES: usize = 20;
        let frames: Vec<Frame> = (0..30).map(|i| textured(1920, 1080, 9 * i)).collect();
        let per_frame = |start: f64| (cpu_ms() - start) / (PASSES * frames.len()) as f64;
        let start = cpu_ms();
        for _ in 0..PASSES {
            let mut a = MotionAnalyzer::new(60.0, 0);
            for f in &frames {
                a.push(f);
            }
        }
        let total = per_frame(start);
        let start = cpu_ms();
        for _ in 0..PASSES {
            for f in &frames {
                std::hint::black_box(luma::downscale(f, 8));
            }
        }
        eprintln!("motion: {total:.3} CPU ms per 1080p frame, of which downscale {:.3} ms", per_frame(start));
    }

    #[test]
    fn numbers_print_short_and_never_as_negative_zero() {
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(2.5), "2.5");
        assert_eq!(num(30.0), "30");
        assert_eq!(num(-1.23456), "-1.235");
    }
}
