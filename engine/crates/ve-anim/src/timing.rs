//! The Web Animations timing model: effect timing in, `ComputedTiming` out (web-animations-1 section 4).

use crate::easing::Easing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FillMode {
    Auto,
    None,
    Forwards,
    Backwards,
    Both,
}

impl FillMode {
    pub fn parse(s: &str) -> Option<FillMode> {
        Some(match s {
            "auto" => FillMode::Auto,
            "none" => FillMode::None,
            "forwards" => FillMode::Forwards,
            "backwards" => FillMode::Backwards,
            "both" => FillMode::Both,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            FillMode::Auto => "auto",
            FillMode::None => "none",
            FillMode::Forwards => "forwards",
            FillMode::Backwards => "backwards",
            FillMode::Both => "both",
        }
    }

    fn fills_backwards(self) -> bool {
        matches!(self, FillMode::Backwards | FillMode::Both)
    }

    fn fills_forwards(self) -> bool {
        matches!(self, FillMode::Forwards | FillMode::Both)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

impl Direction {
    pub fn parse(s: &str) -> Option<Direction> {
        Some(match s {
            "normal" => Direction::Normal,
            "reverse" => Direction::Reverse,
            "alternate" => Direction::Alternate,
            "alternate-reverse" => Direction::AlternateReverse,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Direction::Normal => "normal",
            Direction::Reverse => "reverse",
            Direction::Alternate => "alternate",
            Direction::AlternateReverse => "alternate-reverse",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Before,
    Active,
    After,
    Idle,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Before => "before",
            Phase::Active => "active",
            Phase::After => "after",
            Phase::Idle => "idle",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    pub delay_ms: f64,
    pub end_delay_ms: f64,
    /// `auto` durations compute as 0 and report as `auto`.
    pub duration_ms: f64,
    pub duration_auto: bool,
    pub iterations: f64,
    pub iteration_start: f64,
    pub direction: Direction,
    pub fill: FillMode,
    pub easing: Easing,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            delay_ms: 0.0,
            end_delay_ms: 0.0,
            duration_ms: 0.0,
            duration_auto: true,
            iterations: 1.0,
            iteration_start: 0.0,
            direction: Direction::Normal,
            fill: FillMode::Auto,
            easing: Easing::Linear,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComputedTiming {
    pub end_time: f64,
    pub active_duration: f64,
    pub local_time: Option<f64>,
    pub progress: Option<f64>,
    pub current_iteration: Option<f64>,
    pub phase: Phase,
}

impl Timing {
    pub fn active_duration(&self) -> f64 {
        if self.duration_ms == 0.0 || self.iterations == 0.0 { 0.0 } else { self.duration_ms * self.iterations }
    }

    pub fn end_time(&self) -> f64 {
        (self.delay_ms + self.active_duration() + self.end_delay_ms).max(0.0)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.duration_ms.is_nan() || self.duration_ms < 0.0 {
            return Err("duration must be non-negative".into());
        }
        if self.iterations.is_nan() || self.iterations < 0.0 {
            return Err("iterations must be non-negative".into());
        }
        if self.iteration_start.is_nan() || self.iteration_start < 0.0 {
            return Err("iterationStart must be non-negative".into());
        }
        if !self.delay_ms.is_finite() || !self.end_delay_ms.is_finite() {
            return Err("delay and endDelay must be finite".into());
        }
        Ok(())
    }

    /// `local_time` is the animation's current time; `backwards` is true when the animation plays with a negative rate.
    pub fn compute(&self, local_time: Option<f64>, backwards: bool) -> ComputedTiming {
        let active_duration = self.active_duration();
        let end_time = self.end_time();
        let mut out = ComputedTiming { end_time, active_duration, local_time, progress: None, current_iteration: None, phase: Phase::Idle };
        let Some(local) = local_time else { return out };

        let before_boundary = self.delay_ms.min(end_time).max(0.0);
        let after_boundary = (self.delay_ms + active_duration).min(end_time).max(0.0);
        out.phase = if local < before_boundary || (backwards && local == before_boundary) {
            Phase::Before
        } else if local > after_boundary || (!backwards && local == after_boundary) {
            Phase::After
        } else {
            Phase::Active
        };

        let fill_backwards = self.fill.fills_backwards();
        let fill_forwards = self.fill.fills_forwards();
        let active_time = match out.phase {
            Phase::Before => fill_backwards.then(|| (local - self.delay_ms).max(0.0)),
            Phase::Active => Some(local - self.delay_ms),
            Phase::After => fill_forwards.then(|| (local - self.delay_ms).min(active_duration).max(0.0)),
            Phase::Idle => None,
        };
        let Some(active_time) = active_time else { return out };

        let overall = if self.duration_ms == 0.0 {
            if out.phase == Phase::Before { 0.0 } else { self.iterations }
        } else {
            active_time / self.duration_ms
        } + self.iteration_start;

        let mut simple = if overall.is_infinite() { self.iteration_start % 1.0 } else { overall % 1.0 };
        if simple == 0.0 && matches!(out.phase, Phase::Active | Phase::After) && active_time == active_duration && self.iterations != 0.0 {
            simple = 1.0;
        }

        let current_iteration = if out.phase == Phase::After && self.iterations.is_infinite() {
            f64::INFINITY
        } else if simple == 1.0 {
            overall.floor() - 1.0
        } else {
            overall.floor()
        };
        out.current_iteration = Some(current_iteration);

        let reversed = match self.direction {
            Direction::Normal => false,
            Direction::Reverse => true,
            Direction::Alternate | Direction::AlternateReverse => {
                let mut d = if current_iteration.is_infinite() { self.iteration_start.floor() } else { current_iteration };
                if self.direction == Direction::AlternateReverse {
                    d += 1.0;
                }
                d % 2.0 != 0.0
            }
        };
        let directed = if reversed { 1.0 - simple } else { simple };
        let before_flag = (!reversed && out.phase == Phase::Before) || (reversed && out.phase == Phase::After);
        let transformed = self.easing.apply_with_flag(directed, before_flag);
        out.progress = Some(transformed);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(duration: f64) -> Timing {
        Timing { duration_ms: duration, duration_auto: false, ..Timing::default() }
    }

    #[test]
    fn active_duration_and_end_time() {
        let x = Timing { delay_ms: 100.0, end_delay_ms: 50.0, iterations: 3.0, ..t(200.0) };
        assert_eq!(x.active_duration(), 600.0);
        assert_eq!(x.end_time(), 750.0);
        assert_eq!(Timing { iterations: f64::INFINITY, ..t(0.0) }.active_duration(), 0.0);
        assert_eq!(Timing { iterations: f64::INFINITY, ..t(1.0) }.end_time(), f64::INFINITY);
        assert_eq!(Timing { delay_ms: -500.0, ..t(100.0) }.end_time(), 0.0);
    }

    #[test]
    fn phases_and_fill() {
        let x = Timing { delay_ms: 100.0, ..t(100.0) };
        assert_eq!(x.compute(Some(50.0), false).progress, None);
        assert_eq!(x.compute(Some(50.0), false).phase, Phase::Before);
        assert_eq!(x.compute(Some(150.0), false).progress, Some(0.5));
        assert_eq!(x.compute(Some(200.0), false).phase, Phase::After);
        assert_eq!(x.compute(Some(200.0), false).progress, None);
        let b = Timing { fill: FillMode::Both, ..x.clone() };
        assert_eq!(b.compute(Some(50.0), false).progress, Some(0.0));
        assert_eq!(b.compute(Some(500.0), false).progress, Some(1.0));
        assert_eq!(b.compute(None, false).phase, Phase::Idle);
    }

    #[test]
    fn boundaries_depend_on_direction() {
        let x = t(100.0);
        assert_eq!(x.compute(Some(0.0), false).phase, Phase::Active);
        assert_eq!(x.compute(Some(0.0), true).phase, Phase::Before);
        assert_eq!(x.compute(Some(100.0), false).phase, Phase::After);
        assert_eq!(x.compute(Some(100.0), true).phase, Phase::Active);
    }

    #[test]
    fn iterations_and_direction() {
        let x = Timing { iterations: 2.5, fill: FillMode::Forwards, ..t(100.0) };
        assert_eq!(x.compute(Some(150.0), false).progress, Some(0.5));
        assert_eq!(x.compute(Some(150.0), false).current_iteration, Some(1.0));
        assert_eq!(x.compute(Some(250.0), false).progress, Some(0.5));
        let end = x.compute(Some(900.0), false);
        assert_eq!(end.progress, Some(0.5));
        assert_eq!(end.current_iteration, Some(2.0));
        let alt = Timing { direction: Direction::Alternate, iterations: 2.0, fill: FillMode::Forwards, ..t(100.0) };
        assert_eq!(alt.compute(Some(125.0), false).progress, Some(0.75));
        assert_eq!(alt.compute(Some(200.0), false).progress, Some(0.0));
        let rev = Timing { direction: Direction::Reverse, ..t(100.0) };
        assert_eq!(rev.compute(Some(25.0), false).progress, Some(0.75));
    }

    #[test]
    fn whole_iteration_end_gives_progress_one() {
        let x = Timing { iterations: 2.0, fill: FillMode::Forwards, ..t(100.0) };
        let end = x.compute(Some(200.0), false);
        assert_eq!(end.progress, Some(1.0));
        assert_eq!(end.current_iteration, Some(1.0));
    }

    #[test]
    fn zero_duration_is_a_step() {
        let x = Timing { fill: FillMode::Both, delay_ms: 10.0, ..t(0.0) };
        assert_eq!(x.compute(Some(5.0), false).progress, Some(0.0));
        assert_eq!(x.compute(Some(10.0), false).progress, Some(1.0));
        let x = Timing { iterations: 3.0, fill: FillMode::Forwards, ..t(0.0) };
        let c = x.compute(Some(0.0), false);
        assert_eq!(c.progress, Some(1.0));
        assert_eq!(c.current_iteration, Some(2.0));
    }

    #[test]
    fn iteration_start_offsets_progress() {
        let x = Timing { iteration_start: 0.5, iterations: 1.0, fill: FillMode::Both, ..t(100.0) };
        assert_eq!(x.compute(Some(25.0), false).progress, Some(0.75));
        assert_eq!(x.compute(Some(50.0), false).current_iteration, Some(1.0));
    }

    #[test]
    fn infinite_iterations_run_on() {
        let x = Timing { iterations: f64::INFINITY, ..t(100.0) };
        let c = x.compute(Some(1_000_050.0), false);
        assert_eq!(c.phase, Phase::Active);
        assert_eq!(c.progress, Some(0.5));
        assert_eq!(c.current_iteration, Some(10_000.0));
    }
}
