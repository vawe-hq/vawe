//! Per-stage ms from the renderer's `Timings`. A stage the renderer does not measure prints `n/a`.

use std::time::Duration;

use ve_render::Timings;

pub const STAGES: [&str; 7] = ["seek", "style", "layout", "paint", "draw", "readback", "encode"];
pub const ENCODE: usize = 6;

/// The one place that maps renderer fields to stages: add a field of `Timings` here when the renderer measures one.
fn stage_ms(t: &Timings) -> [f64; 6] {
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    [ms(t.js), ms(t.style), ms(t.layout), ms(t.paint), ms(t.gpu), ms(t.readback)]
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StageTotals {
    sum: [f64; 7],
    seen: [bool; 7],
    /// Ms of `draw` on the CPU, less the ms of `seek` that workers take turns for.
    parallel: f64,
    frames: u32,
    subframes: u64,
}

impl StageTotals {
    /// One output frame drawn with one `frame_at`.
    pub fn add(&mut self, t: &Timings) {
        self.add_subframes(t, 1);
        self.frames += 1;
    }

    /// Times of work that drew `subframes` subframes of an output frame (0 for the travel probe); `count_frame` counts the output frame.
    pub fn add_subframes(&mut self, t: &Timings, subframes: u64) {
        for (i, v) in stage_ms(t).into_iter().enumerate() {
            self.sum[i] += v;
            self.seen[i] = true;
        }
        self.parallel += (t.filter.as_secs_f64() - t.webgl.as_secs_f64()) * 1000.0;
        self.subframes += subframes;
    }

    pub fn add_stage(&mut self, stage: usize, d: Duration) {
        self.sum[stage] += d.as_secs_f64() * 1000.0;
        self.seen[stage] = true;
    }

    pub fn count_frame(&mut self) {
        self.frames += 1;
    }

    pub fn merge(&mut self, other: &StageTotals) {
        for i in 0..STAGES.len() {
            self.sum[i] += other.sum[i];
            self.seen[i] |= other.seen[i];
        }
        self.parallel += other.parallel;
        self.frames += other.frames;
        self.subframes += other.subframes;
    }

    /// Ms of work that workers do side by side, and ms on the GPU or in WebGL, which they share.
    pub fn cpu_and_gpu(&self) -> (f64, f64) {
        (self.sum[..4].iter().sum::<f64>() + self.parallel, self.sum[4..6].iter().sum::<f64>() - self.parallel)
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn subframes(&self) -> u64 {
        self.subframes
    }

    /// `seek 1.2, style 0.4, ..., encode n/a` as mean ms per output frame.
    pub fn line(&self) -> String {
        let n = self.frames.max(1) as f64;
        STAGES
            .iter()
            .enumerate()
            .map(|(i, name)| if self.seen[i] { format!("{name} {:.2}", self.sum[i] / n) } else { format!("{name} n/a") })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unmeasured_stages_print_na_and_means_divide_by_frames() {
        let mut totals = StageTotals::default();
        totals.add(&Timings { js: Duration::from_millis(4), ..Timings::default() });
        totals.add(&Timings { js: Duration::from_millis(2), ..Timings::default() });
        let line = totals.line();
        assert!(line.starts_with("seek 3.00, style 0.00,"), "{line}");
        assert!(line.ends_with("readback 0.00, encode n/a"), "{line}");
    }

    #[test]
    fn subframes_add_to_one_output_frame_and_workers_merge() {
        let mut a = StageTotals::default();
        a.add_subframes(&Timings { gpu: Duration::from_millis(3), ..Timings::default() }, 0);
        a.add_subframes(&Timings { gpu: Duration::from_millis(5), readback: Duration::from_millis(1), ..Timings::default() }, 2);
        a.count_frame();
        let mut b = StageTotals::default();
        b.add_stage(ENCODE, Duration::from_millis(2));
        b.merge(&a);
        assert_eq!((b.frames(), b.subframes()), (1, 2));
        let line = b.line();
        assert!(line.contains("draw 8.00") && line.contains("readback 1.00") && line.ends_with("encode 2.00"), "{line}");
    }
}
