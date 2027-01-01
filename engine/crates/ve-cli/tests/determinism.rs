//! The same page renders to the same bytes in every run and for any worker count.

use std::path::{Path, PathBuf};

use ve_cli::exit::CliError;
use ve_cli::pipeline::render_frames;
use ve_cli::render::{FrameRenderer, PageSource, RenderOpts, Renderer, plan_for};
use ve_encode::{Frame, FrameSink, Quality};

const SIZE: (u32, u32) = (480, 270);

#[derive(Default)]
struct Hashes(Vec<u64>);

impl FrameSink for Hashes {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), ve_encode::EncodeError> {
        self.0.push(frame.data.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)));
        Ok(())
    }

    fn finish(&mut self) -> Result<ve_encode::EncodeSummary, ve_encode::EncodeError> {
        Ok(Default::default())
    }
}

fn page(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages").join(name)
}

fn hashes(path: &Path, workers: usize) -> Vec<u64> {
    hashes_from(path, workers, None)
}

fn hashes_from(path: &Path, workers: usize, from: Option<f64>) -> Vec<u64> {
    let opts = RenderOpts {
        fps: 30.0,
        from,
        to: None,
        size: SIZE,
        quality: Quality::Draft,
        blur: 4,
        workers: Some(workers),
        videotoolbox: false,
        fake: false,
        prores: false,
        alpha: false,
        timings: false,
        progress: false,
        hash_frames: None,
        motion: None,
        still: None,
    };
    let source = PageSource::load(path).unwrap();
    let plan = plan_for(&source, &opts).unwrap();
    let factory = || -> Result<Box<dyn Renderer>, CliError> { Ok(Box::new(FrameRenderer::new(&PageSource::load(path)?, SIZE)?)) };
    let mut sink = Hashes::default();
    render_frames(&plan, &factory, &mut sink).unwrap_or_else(|e| panic!("{}: {} ({})", path.display(), e.error, e.fix));
    sink.0
}

#[test]
fn a_3d_flip_with_motion_blur_renders_the_same_bytes_twice_and_on_three_workers() {
    let path = page("3d/flip.html");
    let first = hashes(&path, 1);
    assert_eq!(first.len(), 60);
    assert_eq!(first, hashes(&path, 1), "two runs differ");
    assert_eq!(first, hashes(&path, 3), "1 and 3 workers differ");
}

#[test]
fn a_word_that_was_shown_and_hidden_leaves_no_trace_in_later_frames() {
    let path = page("motion/shown-then-hidden.html");
    let whole = hashes(&path, 1);
    let late = hashes_from(&path, 1, Some(0.6));
    assert_eq!(whole[18..], late[..], "a frame depends on where the render starts");
}
