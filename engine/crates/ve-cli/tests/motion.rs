//! `render --motion` on the fixture pages of tests/pages/motion, rendered at 480x270 and 30 fps.
//! Expected values are output pixels: the pages lay out at 1920x1080, so design speeds are divided by 4.

use std::path::{Path, PathBuf};

use ve_cli::exit::CliError;
use ve_cli::pipeline::render_frames;
use ve_cli::render::{FrameRenderer, PageSource, RenderOpts, Renderer, plan_for};
use ve_cli::tools::motion::{FrameMotion, MotionAnalyzer, MotionSink};
use ve_encode::{NullSink, Quality};

fn page(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages/motion").join(format!("{name}.html"))
}

fn measure(name: &str, workers: usize, duration: Option<f64>) -> MotionAnalyzer {
    let path = page(name);
    let opts = RenderOpts {
        fps: 30.0,
        duration,
        from: None,
        to: None,
        size: (480, 270),
        quality: Quality::Draft,
        blur: 1,
        workers: Some(workers),
        videotoolbox: false,
        fake: false,
        search: String::new(),
        prores: false,
        root: None,
        timings: false,
        hash_frames: None,
        motion: None,
        still: None,
    };
    let source = PageSource::load(&path).unwrap();
    let plan = plan_for(&source, &opts).unwrap();
    let factory = || -> Result<Box<dyn Renderer>, CliError> { Ok(Box::new(FrameRenderer::new(&PageSource::load(&path)?, (480, 270))?)) };
    let mut null = NullSink::default();
    let mut sink = MotionSink { inner: &mut null, analyzer: MotionAnalyzer::new(plan.fps, plan.first_frame) };
    render_frames(&plan, &factory, &mut sink).unwrap_or_else(|e| panic!("{name}: {} ({})", e.error, e.fix));
    eprintln!("{name}: {:.3} ms per frame of motion at 480x270", sink.analyzer.ms_per_frame());
    sink.analyzer
}

/// Frames 2 to n-2: frame 0 is still, and the edges of a linear animation meet `both` fill.
fn inner(a: &MotionAnalyzer) -> &[FrameMotion] {
    &a.frames[2..a.frames.len() - 2]
}

fn mean(frames: &[FrameMotion], f: impl Fn(&FrameMotion) -> f64) -> f64 {
    frames.iter().map(f).sum::<f64>() / frames.len() as f64
}

fn close(name: &str, what: &str, got: f64, want: f64, tol: f64) {
    eprintln!("{name}: {what} {got:.3} (want {want})");
    assert!((got - want).abs() <= tol, "{name}: {what} is {got:.3}, want {want} +- {tol}");
}

fn assert_frame_zero_still(a: &MotionAnalyzer) {
    let f = &a.frames[0];
    assert_eq!((f.t, f.camera.tx, f.camera.ty, f.camera.scale, f.camera.rot, f.moving_share), (0.0, 0.0, 0.0, 0.0, 0.0, 0.0));
    assert!(f.groups.is_empty());
}

#[test]
fn pure_pan_reads_as_camera_translation_and_is_deterministic_for_one_and_three_workers() {
    let one = measure("pan", 1, Some(4.0));
    assert_frame_zero_still(&one);
    let frames: Vec<FrameMotion> = one.frames[2..58].to_vec();
    close("pan", "tx", mean(&frames, |f| f.camera.tx), -150.0, 4.0);
    close("pan", "ty", mean(&frames, |f| f.camera.ty), -60.0, 3.0);
    close("pan", "scale", mean(&frames, |f| f.camera.scale), 0.0, 0.01);
    close("pan", "rot", mean(&frames, |f| f.camera.rot), 0.0, 0.3);
    for f in &frames {
        assert!((f.camera.tx + 150.0).abs() < 10.0, "pan frame at {}: {:?}", f.t, f.camera);
        assert!(f.moving_share < 0.1, "pan frame at {}: moving {}", f.t, f.moving_share);
    }
    let still: Vec<FrameMotion> = one.frames[62..].to_vec();
    close("pan", "tx after the pan", mean(&still, |f| f.camera.tx.abs()), 0.0, 0.5);
    let three = measure("pan", 3, Some(4.0));
    assert_eq!(one.to_json(), three.to_json(), "1 and 3 workers differ");
    assert_eq!(one.to_json(), measure("pan", 1, Some(4.0)).to_json(), "two runs differ");
}

#[test]
fn pure_zoom_reads_as_scale_rate() {
    let a = measure("zoom", 1, None);
    let f = inner(&a);
    close("zoom", "scale", mean(f, |f| f.camera.scale), 0.2, 0.02);
    close("zoom", "tx", mean(f, |f| f.camera.tx), 0.0, 3.0);
    close("zoom", "rot", mean(f, |f| f.camera.rot), 0.0, 0.5);
}

#[test]
fn rotation_reads_as_degrees_per_second() {
    let a = measure("rotate", 1, None);
    let f = inner(&a);
    close("rotate", "rot", mean(f, |f| f.camera.rot), 20.0, 1.0);
    close("rotate", "scale", mean(f, |f| f.camera.scale), 0.0, 0.02);
    close("rotate", "tx", mean(f, |f| f.camera.tx), 0.0, 3.0);
}

/// The group nearest `want` in velocity in each frame, by id: the id must hold across frames.
fn tracked(name: &str, frames: &[FrameMotion], want: (f64, f64)) -> (f64, f64) {
    let mut ids = Vec::new();
    let mut v = Vec::new();
    for f in frames {
        let g = f
            .groups
            .iter()
            .min_by(|a, b| (a.vx - want.0).hypot(a.vy - want.1).total_cmp(&(b.vx - want.0).hypot(b.vy - want.1)))
            .unwrap_or_else(|| panic!("{name}: no group at {}: {f:?}", f.t));
        ids.push(g.id);
        v.push((g.vx, g.vy));
    }
    let first = ids[0];
    let held = ids.iter().filter(|&&id| id == first).count();
    assert!(held * 10 >= ids.len() * 9, "{name}: the group id changes: {ids:?}");
    let n = v.len() as f64;
    (v.iter().map(|p| p.0).sum::<f64>() / n, v.iter().map(|p| p.1).sum::<f64>() / n)
}

#[test]
fn two_movers_over_a_still_background_are_two_tracked_groups() {
    let a = measure("movers", 1, None);
    let f = inner(&a);
    close("movers", "camera tx", mean(f, |f| f.camera.tx), 0.0, 3.0);
    close("movers", "camera ty", mean(f, |f| f.camera.ty), 0.0, 3.0);
    let (ax, ay) = tracked("movers a", f, (150.0, 0.0));
    close("movers", "a vx", ax, 150.0, 15.0);
    close("movers", "a vy", ay, 0.0, 8.0);
    let (bx, by) = tracked("movers b", f, (-75.0, -75.0));
    close("movers", "b vx", bx, -75.0, 10.0);
    close("movers", "b vy", by, -75.0, 10.0);
    for frame in f {
        let mut areas: Vec<f64> = frame.groups.iter().map(|g| g.area).collect();
        areas.sort_by(|a, b| b.total_cmp(a));
        let extra: f64 = areas.iter().skip(2).sum();
        assert!(extra < 0.03, "movers at {}: groups beyond the two movers cover {extra}", frame.t);
    }
}

#[test]
fn a_still_page_with_animated_grain_reads_as_still() {
    let a = measure("grain", 1, Some(1.0));
    for f in &a.frames {
        assert!(f.camera.tx.hypot(f.camera.ty) < 3.0 && f.camera.scale.abs() < 0.01 && f.camera.rot.abs() < 0.3, "grain at {}: {:?}", f.t, f.camera);
        assert!(f.moving_share < 0.02 && f.groups.is_empty(), "grain at {}: moving {} groups {:?}", f.t, f.moving_share, f.groups);
    }
    eprintln!("grain: known share {:.3}", mean(&a.frames, |f| f.known_share));
}

#[test]
fn a_crossfade_is_not_large_motion() {
    let a = measure("crossfade", 1, None);
    for f in &a.frames {
        assert!(f.camera.tx.hypot(f.camera.ty) < 10.0 && f.camera.scale.abs() < 0.05 && f.camera.rot.abs() < 1.0, "crossfade at {}: {:?}", f.t, f.camera);
        let area: f64 = f.groups.iter().map(|g| g.area).sum();
        assert!(area < 0.1, "crossfade at {}: groups cover {area}", f.t);
    }
    eprintln!("crossfade: worst moving share {:.3}", a.frames.iter().map(|f| f.moving_share).fold(0.0, f64::max));
}

#[test]
fn a_canvas_2d_mover_is_one_group() {
    let a = measure("canvas", 1, None);
    let f = inner(&a);
    close("canvas", "camera tx", mean(f, |f| f.camera.tx), 0.0, 3.0);
    let (vx, vy) = tracked("canvas", f, (150.0, 0.0));
    close("canvas", "vx", vx, 150.0, 15.0);
    close("canvas", "vy", vy, 0.0, 8.0);
}

fn has_webgpu() -> bool {
    let probe = std::env::temp_dir().join(format!("ve-motion-gpu-{}.html", std::process::id()));
    std::fs::write(&probe, "<body><script>navigator.gpu.requestAdapter().then((a) => { window.found = !!a; });</script>").unwrap();
    let mut p = ve_js::JsPage::open(&probe, ve_js::PageOptions::default()).unwrap();
    let found = p.eval_json("new Promise((r) => { const w = () => (window.found === undefined ? setTimeout(w, 1) : r(window.found)); w(); })").unwrap();
    let _ = std::fs::remove_file(&probe);
    found == "true"
}

#[test]
fn a_webgpu_mover_is_one_group() {
    if !has_webgpu() {
        eprintln!("no WebGPU adapter on this machine: skipped");
        return;
    }
    let a = measure("webgpu", 1, None);
    let f = inner(&a);
    close("webgpu", "camera tx", mean(f, |f| f.camera.tx), 0.0, 3.0);
    let (vx, vy) = tracked("webgpu", f, (150.0, 0.0));
    close("webgpu", "vx", vx, 150.0, 15.0);
    close("webgpu", "vy", vy, 0.0, 8.0);
}
