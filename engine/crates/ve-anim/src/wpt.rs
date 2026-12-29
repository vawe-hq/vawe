//! Ports of web-platform-tests `web-animations/timing-model` (https://github.com/web-platform-tests/wpt).
//! The tables come from `animation-effects/simple-iteration-progress.html` and `current-iteration.html`; the rest are the
//! synchronous cases of `animation-effects/{active-time,local-time,phases-and-states}.html` and
//! `animations/{play-states,setting-the-current-time-of-an-animation,setting-the-playback-rate-of-an-animation,
//! finishing-an-animation,reversing-an-animation,pausing-an-animation,canceling-an-animation,updating-the-finished-state}.html`.
//! A test that waits for animation frames moves the timeline with `seek` instead.

use crate::css::{parse_keyframes_body, specs_from_longhands};
use crate::*;

#[derive(Clone, Copy, Debug)]
pub enum Exp {
    U,
    V(f64),
}

#[path = "wpt_tables.rs"]
mod tables;

const MS: f64 = 1000.0;

fn timing(duration: f64) -> Timing {
    Timing { duration_ms: duration, duration_auto: false, ..Timing::default() }
}

fn playing(t: Timing) -> (AnimationTimeline, AnimationId) {
    let mut tl = AnimationTimeline::new();
    let e = Effect::new(None, &[], t, Easing::Linear).unwrap();
    let id = tl.animate(e);
    (tl, id)
}

fn idle(t: Timing) -> (AnimationTimeline, AnimationId) {
    let mut tl = AnimationTimeline::new();
    let e = Effect::new(None, &[], t, Easing::Linear).unwrap();
    let id = tl.add(e, AnimationSource::Waapi);
    (tl, id)
}

fn ct(tl: &AnimationTimeline, id: AnimationId) -> Option<f64> {
    tl.current_time_of(id)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 || (a == b)
}

fn expect(label: &str, got: Option<f64>, want: Exp) {
    match (got, want) {
        (_, Exp::U) => panic!("{label}: the table gives no value but the helper checked one"),
        (Some(g), Exp::V(w)) if close(g, w) => {}
        (g, w) => panic!("{label}: got {g:?}, want {w:?}"),
    }
}

/// `assert_computed_timing_for_each_phase` of web-animations/resources/effect-tests.js.
fn each_phase(t: &Timing, rate: f64, prop: fn(&ComputedTiming) -> Option<f64>, before: Exp, active: Exp, after: Exp, label: &str) {
    let (mut tl, id) = playing(t.clone());
    tl.set_playback_rate(id, rate);
    let end_time = tl.computed_timing(id).end_time;
    let active_duration = tl.computed_timing(id).active_duration;
    let before_active = t.delay_ms.min(end_time).max(0.0);
    let active_after = (t.delay_ms + active_duration).min(end_time).max(0.0);
    let forwards = rate >= 0.0;
    let mut at = |time: f64| {
        tl.set_current_time(id, Some(time)).unwrap();
        prop(&tl.computed_timing(id))
    };
    expect(&format!("{label} before"), at(if forwards { before_active - 1.0 } else { before_active }), before);
    if active_duration > 0.0 {
        expect(&format!("{label} active boundary"), at(if forwards { before_active } else { active_after }), active);
    } else {
        assert!(matches!(active, Exp::U), "{label}: the table checks the active phase of a zero-length animation");
    }
    if active_duration != f64::INFINITY {
        expect(&format!("{label} after"), at(if forwards { active_after } else { active_after + 1.0 }), after);
    } else {
        assert!(matches!(after, Exp::U), "{label}: the table checks the after phase of an infinite animation");
    }
}

/// Iterations, iteration start, duration, delay, end delay, playback rate; then what the before, active and after phases give.
type Case = (f64, f64, f64, f64, f64, f64, Exp, Exp, Exp);

fn run_table(table: &[(&str, &[Case])], prop: fn(&ComputedTiming) -> Option<f64>) {
    for (desc, cases) in table {
        for (i, c) in cases.iter().enumerate() {
            let t = Timing {
                iterations: c.0,
                iteration_start: c.1,
                duration_ms: c.2,
                duration_auto: false,
                delay_ms: c.3,
                end_delay_ms: c.4,
                fill: FillMode::Both,
                ..Timing::default()
            };
            each_phase(&t, c.5, prop, c.6, c.7, c.8, &format!("{desc} #{i} {c:?}"));
        }
    }
}

#[test]
fn simple_iteration_progress_tables() {
    run_table(tables::SIMPLE_ITERATION_PROGRESS, |c| c.progress);
}

#[test]
fn current_iteration_tables() {
    run_table(tables::CURRENT_ITERATION, |c| c.current_iteration);
}

#[test]
fn current_iteration_is_null_in_before_and_after_phase_without_fill() {
    let (tl, id) = playing(Timing { delay_ms: 1.0, duration_ms: 100.0, duration_auto: false, ..Timing::default() });
    assert_eq!(tl.computed_timing(id).current_iteration, None);
    let (mut tl, id) = playing(Timing { delay_ms: 1.0, duration_ms: 100.0, duration_auto: false, ..Timing::default() });
    tl.finish(id).unwrap();
    assert_eq!(tl.computed_timing(id).current_iteration, None);
}

// ---- animation-effects/active-time.html ------------------------------------------------------------------------------

#[test]
fn active_time_in_before_phase() {
    for (fill, progress) in [(FillMode::None, None), (FillMode::Backwards, Some(0.0)), (FillMode::Forwards, None), (FillMode::Both, Some(0.0))] {
        let (tl, id) = playing(Timing { delay_ms: 1.0, fill, ..Timing::default() });
        assert_eq!(tl.computed_timing(id).progress, progress, "{fill:?}");
    }
}

#[test]
fn active_time_in_active_phase() {
    let (mut tl, id) = playing(timing(1000.0));
    tl.set_current_time(id, Some(500.0)).unwrap();
    assert_eq!(tl.computed_timing(id).progress, Some(0.5));
    let (mut tl, id) = playing(Timing { delay_ms: 500.0, ..timing(1000.0) });
    tl.set_current_time(id, Some(1000.0)).unwrap();
    assert_eq!(tl.computed_timing(id).progress, Some(0.5));
    let (tl, id) = playing(Timing { delay_ms: -500.0, ..timing(1000.0) });
    assert_eq!(tl.computed_timing(id).progress, Some(0.5));
}

#[test]
fn active_time_in_after_phase() {
    let (tl, id) = playing(Timing::default());
    assert_eq!(tl.computed_timing(id).progress, None);
    let (tl, id) = playing(Timing { fill: FillMode::Backwards, ..Timing::default() });
    assert_eq!(tl.computed_timing(id).progress, None);

    let cases: &[(f64, f64, f64, FillMode, f64, f64)] = &[
        (500.0, 0.0, 0.0, FillMode::Forwards, 2.0, 0.3),
        (500.0, 4000.0, 0.0, FillMode::Forwards, 2.0, 0.3),
        (500.0, -800.0, 0.0, FillMode::Forwards, 1.0, 0.5),
        (500.0, -2500.0, 0.0, FillMode::Forwards, 0.0, 0.0),
        (500.0, -4000.0, 0.0, FillMode::Forwards, 0.0, 0.0),
        (500.0, 0.0, 0.0, FillMode::Both, 2.0, 0.3),
    ];
    for (delay, end_delay, _, fill, iteration, progress) in cases {
        let (mut tl, id) = playing(Timing { delay_ms: *delay, end_delay_ms: *end_delay, iterations: 2.3, fill: *fill, ..timing(1000.0) });
        tl.finish(id).unwrap();
        let c = tl.computed_timing(id);
        assert_eq!(c.current_iteration, Some(*iteration), "{delay} {end_delay}");
        assert!(close(c.progress.unwrap(), *progress), "{delay} {end_delay}: {:?}", c.progress);
    }

    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, fill: FillMode::Forwards, ..timing(0.0) });
    tl.finish(id).unwrap();
    let c = tl.computed_timing(id);
    assert_eq!(c.current_iteration, Some(f64::INFINITY));
    assert_eq!(c.progress, Some(1.0));
}

#[test]
fn active_time_is_unresolved_when_local_time_is() {
    let t = timing(1.0);
    assert_eq!(t.compute(None, false).progress, None);
}

// ---- animation-effects/local-time.html -------------------------------------------------------------------------------

#[test]
fn local_time_is_the_current_time() {
    let (mut tl, id) = playing(timing(10.0 * MS));
    for s in [-1.0, 0.0, 5.0, 10.0, 20.0] {
        tl.set_current_time(id, Some(s * MS)).unwrap();
        assert_eq!(tl.computed_timing(id).local_time, Some(s * MS));
    }
    assert_eq!(timing(10.0 * MS).compute(None, false).local_time, None);
}

// ---- animation-effects/phases-and-states.html ------------------------------------------------------------------------

fn assert_phases(t: Timing, rate: f64, cases: &[(f64, Phase)]) {
    let (mut tl, id) = playing(t);
    tl.set_playback_rate(id, rate);
    for (time, phase) in cases {
        tl.set_current_time(id, Some(*time)).unwrap();
        assert_eq!(tl.computed_timing(id).phase, *phase, "at {time}");
    }
}

#[test]
fn phase_calculation() {
    use Phase::{Active, After, Before};
    assert_phases(timing(1.0), 1.0, &[(-1.0, Before), (0.0, Active), (1.0, After)]);
    assert_phases(Timing { delay_ms: 1.0, ..timing(1.0) }, 1.0, &[(0.0, Before), (1.0, Active), (2.0, After)]);
    assert_phases(Timing { delay_ms: -1.0, ..timing(1.0) }, 1.0, &[(-2.0, Before), (-1.0, Before), (0.0, After)]);
    assert_phases(Timing { end_delay_ms: 1.0, ..timing(1.0) }, 1.0, &[(-1.0, Before), (0.0, Active), (1.0, After), (2.0, After)]);
    assert_phases(Timing { end_delay_ms: -1.0, ..timing(2.0) }, 1.0, &[(-1.0, Before), (0.0, Active), (0.9, Active), (1.0, After)]);
    assert_phases(Timing { end_delay_ms: -1.0, ..timing(1.0) }, 1.0, &[(-1.0, Before), (0.0, After), (1.0, After)]);
    assert_phases(Timing { end_delay_ms: -2.0, ..timing(1.0) }, 1.0, &[(-2.0, Before), (-1.0, Before), (0.0, After)]);
    assert_phases(Timing { delay_ms: 1.0, end_delay_ms: -1.0, ..timing(2.0) }, 1.0, &[(0.0, Before), (1.0, Active), (2.0, After)]);
    assert_phases(Timing { delay_ms: -1.0, end_delay_ms: -1.0, ..timing(1.0) }, 1.0, &[(-2.0, Before), (-1.0, Before), (0.0, After)]);
    assert_phases(Timing { delay_ms: -1.0, end_delay_ms: -2.0, ..timing(1.0) }, 1.0, &[(-3.0, Before), (-2.0, Before), (-1.0, Before), (0.0, After)]);
    assert_phases(timing(1.0), -1.0, &[(-1.0, Before), (0.0, Before), (1.0, Active), (2.0, After)]);
}

// ---- animations/play-states.html -------------------------------------------------------------------------------------

#[test]
fn play_states() {
    let (tl, id) = idle(timing(100.0 * MS));
    assert_eq!(ct(&tl, id), None);
    assert_eq!(tl.play_state(id), PlayState::Idle);

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.pause(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Paused);

    let (mut tl, id) = idle(timing(100.0 * MS));
    tl.set_current_time(id, Some(0.0)).unwrap();
    assert_eq!(tl.start_time_of(id), None);
    assert_eq!(tl.play_state(id), PlayState::Paused);

    let (mut tl, id) = idle(timing(100.0 * MS));
    tl.set_start_time(id, Some(tl.current_time()));
    assert!(ct(&tl, id).is_some());
    assert_eq!(tl.play_state(id), PlayState::Running);

    let table: &[(f64, f64, PlayState)] = &[
        (1.0, 100.0 * MS, PlayState::Finished),
        (0.0, 100.0 * MS, PlayState::Running),
        (-1.0, 100.0 * MS, PlayState::Running),
        (1.0, 0.0, PlayState::Running),
        (0.0, 0.0, PlayState::Running),
        (-1.0, 0.0, PlayState::Finished),
    ];
    for (rate, current, state) in table {
        let (mut tl, id) = idle(timing(100.0 * MS));
        tl.set_start_time(id, Some(tl.current_time()));
        tl.set_playback_rate(id, *rate);
        tl.set_current_time(id, Some(*current)).unwrap();
        assert_eq!(tl.play_state(id), *state, "rate {rate} time {current}");
    }

    let (tl, id) = playing(timing(0.0));
    assert_eq!(tl.play_state(id), PlayState::Finished);
    let (tl, id) = playing(timing(100.0 * MS));
    assert_eq!(tl.play_state(id), PlayState::Running);
}

// ---- animations/the-current-time-of-an-animation.html ----------------------------------------------------------------

#[test]
fn current_time_from_timeline_start_and_rate() {
    let (mut tl, id) = idle(timing(100.0 * MS));
    tl.seek(40.0 * MS);
    tl.play(id).unwrap();
    assert_eq!(ct(&tl, id), Some(0.0));
    tl.set_start_time(id, None);
    assert_eq!(ct(&tl, id), Some(0.0));
    tl.set_playback_rate(id, 2.0);
    tl.set_start_time(id, Some(15.0 * MS));
    assert_eq!(ct(&tl, id), Some((40.0 * MS - 15.0 * MS) * 2.0));
    tl.seek(45.0 * MS);
    assert_eq!(ct(&tl, id), Some((45.0 * MS - 15.0 * MS) * 2.0));
}

#[test]
fn current_time_does_not_progress_at_rate_zero() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 0.0);
    tl.seek(5.0 * MS);
    assert_eq!(ct(&tl, id), Some(0.0));
    tl.seek(50.0 * MS);
    assert_eq!(ct(&tl, id), Some(0.0));
}

// ---- animations/setting-the-current-time-of-an-animation.html --------------------------------------------------------

#[test]
fn setting_current_time() {
    let mut tl = AnimationTimeline::new();
    let id = tl.add(Effect::new(None, &[], timing(100.0 * MS), Easing::Linear).unwrap(), AnimationSource::Waapi);
    assert!(tl.set_current_time(id, None).is_ok());

    let (mut tl, id) = playing(timing(100.0 * MS));
    assert!(tl.set_current_time(id, None).is_err());
    tl.pause(id).unwrap();
    assert!(tl.set_current_time(id, None).is_err());

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(200.0 * MS)).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(ct(&tl, id), Some(200.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(-100.0 * MS)).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Running);
    assert_eq!(ct(&tl, id), Some(-100.0 * MS));
    tl.seek(2000.0);
    assert!(ct(&tl, id).unwrap() > -100.0 * MS);

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, -1.0);
    tl.set_current_time(id, Some(-100.0 * MS)).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(ct(&tl, id), Some(-100.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 0.0);
    tl.set_current_time(id, Some(200.0 * MS)).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Running);
    tl.seek(32.0);
    assert_eq!(ct(&tl, id), Some(200.0 * MS));
    tl.set_current_time(id, Some(-200.0 * MS)).unwrap();
    tl.seek(64.0);
    assert_eq!(ct(&tl, id), Some(-200.0 * MS));
}

#[test]
fn setting_current_time_while_cancelled_keeps_the_start_time_unresolved() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.cancel(id);
    tl.set_current_time(id, Some(150.0 * MS)).unwrap();
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    assert_eq!(ct(&tl, id), Some(50.0 * MS));
    assert_eq!(tl.start_time_of(id), None);
}

// ---- animations/setting-the-playback-rate-of-an-animation.html -------------------------------------------------------

#[test]
fn playback_rate_scales_progress_of_current_time() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 2.0);
    let before = ct(&tl, id).unwrap();
    tl.seek(16.0);
    assert!(close(ct(&tl, id).unwrap() - before, 32.0));
}

#[test]
fn setting_playback_rate_preserves_current_time_and_state() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.set_playback_rate(id, 2.0);
    assert_eq!(ct(&tl, id), Some(50.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.pause(id).unwrap();
    tl.set_playback_rate(id, 2.0);
    assert_eq!(tl.play_state(id), PlayState::Paused);
    assert_eq!(ct(&tl, id), Some(50.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(150.0 * MS)).unwrap();
    tl.set_playback_rate(id, 2.0);
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(ct(&tl, id), Some(150.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(150.0 * MS)).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
    tl.set_playback_rate(id, -1.0);
    assert_eq!(tl.play_state(id), PlayState::Running);
    assert_eq!(ct(&tl, id), Some(150.0 * MS));
    tl.seek(32.0);
    assert!(ct(&tl, id).unwrap() < 150.0 * MS);

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.seek(10.0 * MS);
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.set_playback_rate(id, 0.0);
    assert_eq!(tl.play_state(id), PlayState::Running);
    tl.seek(40.0 * MS);
    assert_eq!(ct(&tl, id), Some(50.0 * MS));
}

// ---- animations/finishing-an-animation.html --------------------------------------------------------------------------

#[test]
fn finishing() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 0.0);
    assert!(tl.finish(id).is_err());

    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, ..timing(100.0 * MS) });
    assert!(tl.finish(id).is_err());

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.finish(id).unwrap();
    assert_eq!(ct(&tl, id), Some(100.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(101.0 * MS)).unwrap();
    tl.finish(id).unwrap();
    assert_eq!(ct(&tl, id), Some(100.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(100.0 * MS)).unwrap();
    tl.set_playback_rate(id, -1.0);
    tl.finish(id).unwrap();
    assert_eq!(ct(&tl, id), Some(0.0));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(100.0 * MS)).unwrap();
    tl.set_playback_rate(id, -1.0);
    tl.set_current_time(id, Some(-1000.0)).unwrap();
    tl.finish(id).unwrap();
    assert_eq!(ct(&tl, id), Some(0.0));
}

#[test]
fn finishing_a_paused_animation_resolves_the_start_time() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.pause(id).unwrap();
    tl.finish(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(tl.start_time_of(id), Some(tl.current_time() - 100.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 2.0);
    tl.pause(id).unwrap();
    tl.finish(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(tl.start_time_of(id), Some(tl.current_time() - 50.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, -2.0);
    tl.pause(id).unwrap();
    tl.finish(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(tl.start_time_of(id), Some(tl.current_time()));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 0.5);
    tl.finish(id).unwrap();
    assert_eq!(tl.start_time_of(id), Some(tl.current_time() - 200.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.pause(id).unwrap();
    tl.play(id).unwrap();
    tl.finish(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Finished);
}

// ---- animations/reversing-an-animation.html --------------------------------------------------------------------------

#[test]
fn reversing() {
    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, ..timing(100.0 * MS) });
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.reverse(id).unwrap();
    assert_eq!(tl.playback_rate_of(id), -1.0);

    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, ..timing(100.0 * MS) });
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.pause(id).unwrap();
    tl.reverse(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Running);

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.reverse(id).unwrap();
    assert_eq!(ct(&tl, id), Some(50.0 * MS));

    for (rate, start, want) in [(1.0, 200.0, 100.0), (1.0, -200.0, 100.0), (-1.0, -200.0, 0.0), (-1.0, 200.0, 0.0)] {
        let (mut tl, id) = playing(timing(100.0 * MS));
        tl.set_playback_rate(id, rate);
        tl.set_current_time(id, Some(start * MS)).unwrap();
        tl.reverse(id).unwrap();
        assert_eq!(ct(&tl, id), Some(want * MS), "rate {rate} from {start}");
    }

    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, ..timing(100.0 * MS) });
    tl.set_current_time(id, Some(-200.0 * MS)).unwrap();
    assert!(tl.reverse(id).is_err());
    assert_eq!(tl.playback_rate_of(id), 1.0);

    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, ..timing(100.0 * MS) });
    tl.set_current_time(id, Some(-200.0 * MS)).unwrap();
    tl.set_playback_rate(id, 0.0);
    assert!(tl.reverse(id).is_ok());

    let (mut tl, id) = playing(Timing { iterations: f64::INFINITY, ..timing(100.0 * MS) });
    tl.set_playback_rate(id, -1.0);
    tl.set_current_time(id, Some(-200.0 * MS)).unwrap();
    tl.reverse(id).unwrap();
    assert_eq!(ct(&tl, id), Some(0.0));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.set_playback_rate(id, 0.0);
    tl.set_current_time(id, Some(50.0 * MS)).unwrap();
    tl.reverse(id).unwrap();
    assert_eq!(tl.playback_rate_of(id), 0.0);
    assert_eq!(ct(&tl, id), Some(50.0 * MS));
}

// ---- animations/pausing-an-animation.html, canceling-an-animation.html ----------------------------------------------

#[test]
fn pausing_and_cancelling() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    assert!(tl.start_time_of(id).is_some());
    tl.pause(id).unwrap();
    assert_eq!(tl.start_time_of(id), None);

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.seek(10.0);
    tl.pause(id).unwrap();
    let held = ct(&tl, id);
    tl.seek(5000.0);
    assert_eq!(ct(&tl, id), held);

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.cancel(id);
    assert_eq!(tl.start_time_of(id), None);
    assert_eq!(ct(&tl, id), None);
    assert_eq!(tl.play_state(id), PlayState::Idle);
    tl.pause(id).unwrap();
    assert_eq!(tl.play_state(id), PlayState::Paused);
}

// ---- animations/updating-the-finished-state.html ---------------------------------------------------------------------

#[test]
fn updating_the_timing_does_not_move_the_hold() {
    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.cancel(id);
    tl.set_current_time(id, Some(75.0 * MS)).unwrap();
    tl.play(id).unwrap();
    tl.effect_mut(id).unwrap().timing.duration_ms = 50.0 * MS;
    assert_eq!(ct(&tl, id), Some(75.0 * MS));

    let (mut tl, id) = playing(timing(100.0 * MS));
    tl.cancel(id);
    tl.set_current_time(id, Some(150.0 * MS)).unwrap();
    tl.effect_mut(id).unwrap().timing.duration_ms = 200.0 * MS;
    tl.seek(16.0);
    assert_eq!(ct(&tl, id), Some(150.0 * MS));
}

#[test]
fn a_running_animation_holds_at_its_end_until_the_timeline_goes_back() {
    let (mut tl, id) = playing(timing(100.0));
    tl.seek(60.0);
    assert_eq!(tl.play_state(id), PlayState::Running);
    tl.seek(500.0);
    assert_eq!(tl.play_state(id), PlayState::Finished);
    assert_eq!(ct(&tl, id), Some(100.0));
    tl.seek(10.0);
    assert_eq!(ct(&tl, id), Some(10.0));
}

// ---- vawe's own use: pause, then set currentTime ---------------------------------------------------------------------

#[test]
fn vawe_seek_pattern_is_pure() {
    let mut tl = AnimationTimeline::new();
    let kf = |o: f64, v: &str| KeyframeInput { offset: Some(o), props: vec![("opacity".into(), v.into())], ..Default::default() };
    let timing = Timing { delay_ms: 500.0, fill: FillMode::Both, ..timing(1000.0) };
    let e = Effect::new(Some(ve_dom::NodeId(7)), &[kf(0.0, "0"), kf(1.0, "1")], timing, Easing::Linear).unwrap();
    let id = tl.animate(e);
    let value_at = |tl: &mut AnimationTimeline, t: f64| {
        tl.seek(t);
        tl.pause(id).unwrap();
        tl.set_current_time(id, Some(t)).unwrap();
        tl.sample(&NoContext)[0].value.css()
    };
    let a = value_at(&mut tl, 1000.0);
    let _ = value_at(&mut tl, 4000.0);
    let _ = value_at(&mut tl, 0.0);
    assert_eq!(value_at(&mut tl, 1000.0), a);
    assert_eq!(a, "0.5");
    assert_eq!(value_at(&mut tl, 9000.0), "1");
    assert_eq!(value_at(&mut tl, 100.0), "0");
}

#[test]
fn css_animation_sync_starts_retimes_and_cancels() {
    let mut tl = AnimationTimeline::new();
    tl.register_css_keyframes("in", parse_keyframes_body("from { opacity: 0 } to { opacity: 1 }"));
    let node = ve_dom::NodeId(2);
    let specs = specs_from_longhands(&|n| match n {
        "animation-name" => Some("in".to_string()),
        "animation-duration" => Some("1s".to_string()),
        "animation-fill-mode" => Some("both".to_string()),
        "animation-timing-function" => Some("linear".to_string()),
        _ => None,
    });
    tl.sync_css_animations(node, &specs, &NoContext);
    assert_eq!(tl.animations_of(node).len(), 1);
    let id = tl.animations_of(node)[0];
    tl.pause(id).unwrap();
    tl.set_current_time(id, Some(250.0)).unwrap();
    assert_eq!(tl.sample(&NoContext)[0].value.css(), "0.25");
    tl.sync_css_animations(node, &specs, &NoContext);
    assert_eq!(tl.animations_of(node), vec![id]);
    tl.sync_css_animations(node, &[], &NoContext);
    assert!(tl.animations_of(node).is_empty());
    assert!(tl.sample(&NoContext).is_empty());
}

#[test]
fn a_finished_animation_runs_again_when_the_timeline_goes_back() {
    let node = ve_dom::NodeId(1);
    let mut tl = AnimationTimeline::new();
    let frames = [
        KeyframeInput { props: vec![("opacity".into(), "0".into())], ..Default::default() },
        KeyframeInput { props: vec![("opacity".into(), "1".into())], ..Default::default() },
    ];
    let timing = Timing { duration_ms: 1000.0, fill: FillMode::Both, ..Default::default() };
    tl.animate(Effect::new(Some(node), &frames, timing, Easing::Linear).unwrap());
    let mut at = |ms: f64| {
        tl.seek(ms);
        tl.sample(&NoContext)[0].value.css()
    };
    assert_eq!([at(1500.0), at(500.0), at(1000.0), at(250.0), at(0.0)], ["1", "0.5", "1", "0.25", "0"]);
}
