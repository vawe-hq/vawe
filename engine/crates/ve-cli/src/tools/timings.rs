//! Per-stage ms from the renderer's `Timings`. A stage the renderer does not measure prints `n/a`.

use std::path::Path;

use ve_render::Timings;

use crate::exit::CliError;
use crate::render::{FrameRenderer, PageSource, RenderOpts, plan_for};

pub const STAGES: [&str; 7] = ["seek", "style", "layout", "paint", "draw+readback", "blur", "encode"];

/// The one place that maps renderer fields to stages: add a field of `Timings` here when the renderer measures one.
fn stage_ms(t: &Timings) -> [Option<f64>; 7] {
    let ms = |d: std::time::Duration| Some(d.as_secs_f64() * 1000.0);
    [ms(t.js), ms(t.style), ms(t.layout), ms(t.paint), ms(t.gpu), None, None]
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageTotals {
    sum: [f64; 7],
    seen: [bool; 7],
    frames: u32,
}

impl StageTotals {
    pub fn add(&mut self, t: &Timings) {
        for (i, v) in stage_ms(t).into_iter().enumerate() {
            if let Some(v) = v {
                self.sum[i] += v;
                self.seen[i] = true;
            }
        }
        self.frames += 1;
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// `seek 1.2, style 0.4, ..., blur n/a` as mean ms per frame.
    pub fn line(&self) -> String {
        let n = self.frames.max(1) as f64;
        STAGES.iter().enumerate().map(|(i, name)| if self.seen[i] { format!("{name} {:.2}", self.sum[i] / n) } else { format!("{name} n/a") }).collect::<Vec<_>>().join(", ")
    }
}

/// Renders `times` (seconds) in order with one renderer and returns the stage means.
pub fn sample(path: &Path, size: (u32, u32), times: &[f64]) -> Result<StageTotals, CliError> {
    let mut renderer = FrameRenderer::new(&PageSource::load(path)?, size)?;
    let mut totals = StageTotals::default();
    for t in times {
        renderer.frame_at(t * 1000.0)?;
        totals.add(&renderer.timings());
    }
    Ok(totals)
}

/// `--timings` of render: stage means over 10 frames spread across the rendered range.
pub fn print_render_sample(page: &Path, opts: &RenderOpts) -> Result<(), CliError> {
    let plan = plan_for(&PageSource::load(page)?, opts)?;
    let (from, to) = (plan.first_frame as f64 / plan.fps, (plan.first_frame + plan.frames) as f64 / plan.fps);
    let totals = sample(page, plan.size, &spread(from, to, 10))?;
    println!("ms per frame, mean of {} sampled frames: {}", totals.frames(), totals.line());
    Ok(())
}

/// `n` times spread over `[from, to)`.
pub fn spread(from: f64, to: f64, n: usize) -> Vec<f64> {
    (0..n).map(|i| from + (to - from) * i as f64 / n as f64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmeasured_stages_print_na_and_means_divide_by_frames() {
        let mut totals = StageTotals::default();
        let t = Timings { js: std::time::Duration::from_millis(4), ..Timings::default() };
        totals.add(&t);
        totals.add(&Timings { js: std::time::Duration::from_millis(2), ..Timings::default() });
        let line = totals.line();
        assert!(line.starts_with("seek 3.00, style 0.00,"), "{line}");
        assert!(line.ends_with("blur n/a, encode n/a"), "{line}");
        assert_eq!(spread(1.0, 2.0, 4), vec![1.0, 1.25, 1.5, 1.75]);
    }
}
