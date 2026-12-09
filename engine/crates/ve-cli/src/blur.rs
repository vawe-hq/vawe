use ve_comp::Shutter;
use ve_encode::Frame;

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

/// One output frame: `k` subframes across the shutter, averaged. `cap` 1 renders a single sharp frame. Stage times go to `stats`.
pub fn frame_with_blur(r: &mut dyn Renderer, t_ms: f64, fps: f64, cap: u32, stats: &mut StageTotals) -> Result<Frame, CliError> {
    stats.count_frame();
    if cap <= 1 {
        let frame = r.frame_at(t_ms)?;
        stats.add_subframes(&r.timings(), 1);
        return Ok(frame);
    }
    let px = r.travel_px(t_ms, t_ms + 1000.0 / fps)?;
    stats.add_subframes(&r.timings(), 0);
    let times = Shutter { angle_deg: SHUTTER_ANGLE_DEG, samples: subframes_for_travel(px, cap) }.sample_times(t_ms, fps);
    let frame = r.frame_blurred(&times)?;
    stats.add_subframes(&r.timings(), times.len() as u64);
    Ok(frame)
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
        let sharp = frame_with_blur(&mut fake, 100.0, 30.0, 1, &mut stats).unwrap();
        let blurred = frame_with_blur(&mut fake, 100.0, 30.0, 8, &mut stats).unwrap();
        assert_ne!(sharp, blurred);
    }
}
