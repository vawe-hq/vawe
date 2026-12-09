// Pure pacing-adaptive frame rate resolver for frame strips and see views.
// Picks 60fps on fast finals, 30fps on normal motion and drafts, and 12fps on static holds.

export const PACING_HOLD_FPS = 12;
export const PACING_NORMAL_FPS = 30;
export const PACING_FAST_FPS = 60;

export const AUTO_SPAN_FAST = 0.4;
export const AUTO_SPAN_NORMAL = 0.6;
export const AUTO_SPAN_HOLD = 1.0;

const FAST_PEAK_ENERGY = 8;
const FAST_CUT_S = 0.35;
const FAST_ACTIVE_SHARE = 0.65;
const ACTIVE_PEAK_MIN = 3;
const PROBE_HALF_S = 0.5;
const DEFAULT_FIXED_SPAN = 1;

const roundRate = (n) => Math.round(n * 100) / 100;

/** Parses `--fps` (`auto`, `native`, or a number > 0). Pure. */
export function parseFpsArg(raw) {
  if (raw === undefined || raw === null || raw === '' || raw === 'auto') return { mode: 'auto', fps: null };
  if (raw === 'native') return { mode: 'native', fps: null };
  const n = Number(raw);
  if (Number.isFinite(n) && n > 0) return { mode: 'fixed', fps: n };
  return { error: '--fps must be auto, native, or a number more than 0 (0.5 is one frame every 2 s)' };
}

/** Classifies local pacing over `[from, to)` from energy samples and optional cut length. Pure. */
export function classifyPacing({ energy = [], from = 0, to = 1, cutSpan = null, sourceFps = 30, floor = 0.6 } = {}) {
  const inside = energy.filter((p) => p.t >= from - 1e-9 && p.t < to - 1e-9);
  const peak = inside.length ? Math.max(...inside.map((p) => p.v)) : 0;
  const active = inside.filter((p) => p.v > floor).length;
  const activeShare = inside.length ? active / inside.length : 0;
  const cap = (target) => roundRate(Math.min(sourceFps, target));
  const fast = (cutSpan != null && cutSpan <= FAST_CUT_S) || peak >= FAST_PEAK_ENERGY || (activeShare >= FAST_ACTIVE_SHARE && peak >= ACTIVE_PEAK_MIN);
  if (fast) {
    const fps = cap(PACING_FAST_FPS);
    const span = fps >= 50 ? AUTO_SPAN_FAST : AUTO_SPAN_NORMAL;
    return { tier: 'fast', fps, span, peak: roundRate(peak), reason: `fast pacing, ${fps} fps` };
  }
  if (peak >= floor) {
    const fps = cap(PACING_NORMAL_FPS);
    return { tier: 'normal', fps, span: AUTO_SPAN_NORMAL, peak: roundRate(peak), reason: `normal pacing, ${fps} fps` };
  }
  const fps = cap(PACING_HOLD_FPS);
  return { tier: 'hold', fps, span: AUTO_SPAN_HOLD, peak: roundRate(peak), reason: `static hold, ${fps} fps` };
}

/** Resolves `{ tier, fps, span, reason }` for a strip centred on `at`. Pure. */
export function resolveStripRate({ fpsArg, spanArg, energy = [], at = 0, dur = 1, cutSpan = null, sourceFps = 30, floor = 0.6 } = {}) {
  const parsed = typeof fpsArg === 'object' && fpsArg !== null && 'mode' in fpsArg ? fpsArg : parseFpsArg(fpsArg);
  if (parsed.mode === 'fixed') {
    const fps = parsed.fps;
    return { tier: 'fixed', fps, span: spanArg ?? DEFAULT_FIXED_SPAN, reason: `fixed ${fps} fps` };
  }
  if (parsed.mode === 'native') {
    const fps = roundRate(sourceFps);
    const span = spanArg ?? (fps >= 50 ? AUTO_SPAN_FAST : AUTO_SPAN_NORMAL);
    return { tier: 'native', fps, span, reason: `native ${fps} fps` };
  }
  const probeFrom = Math.max(0, at - PROBE_HALF_S);
  const probeTo = Math.min(dur, at + PROBE_HALF_S);
  const pacing = classifyPacing({ energy, from: probeFrom, to: probeTo, cutSpan, sourceFps, floor });
  return { ...pacing, span: spanArg ?? pacing.span };
}
