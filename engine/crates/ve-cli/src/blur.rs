use ve_comp::Shutter;

use crate::exit::CliError;
use crate::render::Renderer;
use crate::tools::timings::StageTotals;

/// Share of the frame interval the blur spans, 180 degrees: `SHUTTER` of render-page.mjs.
pub const SHUTTER_ANGLE_DEG: f64 = 180.0;
const STEP_PX: f64 = 3.0;

/// Powers of two, so that neighbouring subframes sit at most `STEP_PX` apart: `subframesForTravel` of render-page.mjs.
pub fn subframes_for_travel(px: f64, cap: u32) -> u32 {
    let shutter = SHUTTER_ANGLE_DEG / 360.0;
    let cap = cap.max(1);
    let mut k = 1u32;
    while k < cap && px * shutter / k as f64 > STEP_PX {
        k = (k * 2).min(cap);
    }
    k
}

/// The seek times of one output frame: `k` subframes across the shutter, or `t_ms` alone when `cap` is 1. The travel probe's
/// stage times go to `stats`.
pub fn subframe_times(r: &mut dyn Renderer, t_ms: f64, fps: f64, cap: u32, stats: &mut StageTotals) -> Result<Vec<f64>, CliError> {
    if cap <= 1 {
        return Ok(vec![t_ms]);
    }
    let px = r.travel_px(t_ms, t_ms + 1000.0 / fps)?;
    stats.add_subframes(&r.timings(), 0);
    Ok(Shutter { angle_deg: SHUTTER_ANGLE_DEG, samples: subframes_for_travel(px, cap) }.sample_times(t_ms, fps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeRenderer;

    #[test]
    fn subframe_counts_follow_travel_and_cap() {
        assert_eq!(subframes_for_travel(0.0, 16), 1);
        assert_eq!(subframes_for_travel(6.0, 16), 1);
        assert_eq!(subframes_for_travel(6.1, 16), 2);
        assert_eq!(subframes_for_travel(100.0, 16), 16);
        assert_eq!(subframes_for_travel(100.0, 6), 6);
        assert_eq!(subframes_for_travel(100.0, 1), 1);
    }

    #[test]
    fn blur_smears_a_moving_rect() {
        let mut fake = FakeRenderer::new((64, 36));
        let mut stats = StageTotals::default();
        assert_eq!(subframe_times(&mut fake, 100.0, 30.0, 1, &mut stats).unwrap(), vec![100.0]);
        let times = subframe_times(&mut fake, 100.0, 30.0, 8, &mut stats).unwrap();
        assert_eq!(times.len(), 2);
        let sharp = fake.frame_at(100.0).unwrap();
        let blurred = fake.frame_blurred(&times).unwrap();
        assert_ne!(sharp, blurred);
    }
}
