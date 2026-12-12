// harness/lib/motion-curve.mjs: pure velocity-curve analysis, easing/spring fitting, and motion parity math.
// Operates on normalized frame-to-frame motion energy samples `[{ t, v }]` extracted at 30/60 fps.

/** Computes normalized Pearson correlation between two equal-length numeric arrays in [-1, 1]. Pure. */
export function pearsonCorr(a, b) {
  const n = Math.min(a.length, b.length);
  if (n < 2) return 0;
  let ma = 0, mb = 0;
  for (let i = 0; i < n; i++) { ma += a[i]; mb += b[i]; }
  ma /= n; mb /= n;
  let num = 0, da = 0, db = 0;
  for (let i = 0; i < n; i++) {
    const xa = a[i] - ma, xb = b[i] - mb;
    num += xa * xb; da += xa * xa; db += xb * xb;
  }
  const den = Math.sqrt(da * db);
  return den > 1e-9 ? Number((num / den).toFixed(4)) : 0;
}

/** Resamples `[{ t, v }]` onto a uniform grid of `stepS` seconds from `0` to `duration`. Pure. */
export function resampleCurve(samples, duration, stepS = 0.05) {
  if (!Array.isArray(samples) || !samples.length || !(duration > 0)) return [];
  const sorted = [...samples].sort((a, b) => a.t - b.t);
  const out = [];
  let idx = 0;
  for (let t = 0; t <= duration + 1e-6; t += stepS) {
    while (idx + 1 < sorted.length && sorted[idx + 1].t < t) idx++;
    const cur = sorted[idx];
    const nxt = sorted[idx + 1];
    let v = cur.v;
    if (nxt && nxt.t > cur.t && t >= cur.t) {
      const u = (t - cur.t) / (nxt.t - cur.t);
      v = cur.v + (nxt.v - cur.v) * Math.max(0, Math.min(1, u));
    }
    out.push({ t: Number(t.toFixed(3)), v: Number(v.toFixed(4)) });
  }
  return out;
}

/** Finds local velocity peaks using greedy non-maximum suppression. Pure. */
export function findVelocityPeaks(samples, { minRatio = 0.25, minGapS = 0.35 } = {}) {
  if (!Array.isArray(samples) || !samples.length) return [];
  const maxV = samples.reduce((m, s) => Math.max(m, s.v), 0);
  if (!(maxV > 0)) return [];
  const thresh = maxV * minRatio;
  const cand = samples.filter((s) => s.v >= thresh).sort((a, b) => b.v - a.v);
  const peaks = [];
  for (const c of cand) {
    if (!peaks.some((p) => Math.abs(p.t - c.t) < minGapS)) peaks.push(c);
  }
  return peaks.sort((a, b) => a.t - b.t);
}

/** Detects dead-hold windows where velocity stays below `deadThresh` for at least `minHoldS` seconds. Pure. */
export function detectDeadHolds(samples, { deadThresh = 0.015, minHoldS = 0.6 } = {}) {
  if (!Array.isArray(samples) || samples.length < 2) return [];
  const holds = [];
  let start = null;
  for (let i = 0; i < samples.length; i++) {
    const low = samples[i].v <= deadThresh;
    if (low && start === null) start = samples[i].t;
    if ((!low || i === samples.length - 1) && start !== null) {
      const end = low ? samples[i].t : samples[i - 1].t;
      if (end - start >= minHoldS) holds.push({ start: Number(start.toFixed(2)), end: Number(end.toFixed(2)), dur: Number((end - start).toFixed(2)) });
      start = null;
    }
  }
  return holds;
}

/**
 * Classifies a velocity slice around a transition/entry into a canonical motion preset
 * (`whip-settle`, `spring-pop`, `glide-drift`, `snap-cut`, `static-hold`) with fitted physics parameters. Pure.
 */
export function fitMotionPreset(slice) {
  if (!Array.isArray(slice) || slice.length < 3) return { preset: 'snap-cut', whipS: 0.12, settleS: 0.35, stiffness: 260, damping: 24 };
  let peakIdx = 0;
  let maxV = 0;
  let meanV = 0;
  for (let i = 0; i < slice.length; i++) {
    meanV += slice[i].v;
    if (slice[i].v > maxV) { maxV = slice[i].v; peakIdx = i; }
  }
  meanV /= slice.length;
  if (maxV < 0.02) return { preset: 'static-hold', whipS: 0, settleS: 0, stiffness: 120, damping: 26 };
  const t0 = slice[0].t;
  const tPeak = slice[peakIdx].t;
  const tEnd = slice[slice.length - 1].t;
  const whipS = Number(Math.max(0.05, tPeak - t0).toFixed(2));
  const settleS = Number(Math.max(0.08, tEnd - tPeak).toFixed(2));
  // Check for secondary rebound peak after primary peak -> spring-pop
  let rebound = false;
  for (let i = peakIdx + 2; i < slice.length - 1; i++) {
    if (slice[i].v > slice[i - 1].v && slice[i].v > slice[i + 1].v && slice[i].v >= maxV * 0.28) {
      rebound = true;
      break;
    }
  }
  const ratio = maxV / Math.max(1e-4, meanV);
  if (rebound) return { preset: 'spring-pop', whipS, settleS, stiffness: 320, damping: 18 };
  if (ratio >= 2.2 && whipS <= settleS * 0.85) return { preset: 'whip-settle', whipS, settleS, stiffness: 280, damping: 26 };
  if (ratio >= 2.8) return { preset: 'snap-cut', whipS, settleS, stiffness: 420, damping: 32 };
  return { preset: 'glide-drift', whipS, settleS, stiffness: 160, damping: 24 };
}

/** Summarizes a reference video's full motion profile: fitted presets per seam, peaks, and dead holds. Pure. */
export function analyzeMotionProfile(samples, seams = []) {
  const maxV = samples.reduce((m, s) => Math.max(m, s.v), 0) || 1;
  const norm = samples.map((s) => ({ t: s.t, v: Number((s.v / maxV).toFixed(4)) }));
  const peaks = findVelocityPeaks(norm);
  const deadHolds = detectDeadHolds(norm);
  const seamCurves = seams.map((seam, i) => {
    const slice = norm.filter((s) => s.t >= seam.start - 0.05 && s.t <= seam.end + 0.15);
    return { index: i + 1, window: `${seam.start.toFixed(2)}-${seam.end.toFixed(2)}`, ...fitMotionPreset(slice) };
  });
  return { peakCount: peaks.length, peaks, deadHolds, seamCurves };
}

/**
 * Compares two motion velocity curves `ours` vs `ref` over `duration`:
 * returns correlation [0..1], mean peak-timing error in ms, and top 3 worst mismatch seconds. Pure.
 */
export function compareMotionProfiles(oursSamples, refSamples, duration, { stepS = 0.05 } = {}) {
  const ours = resampleCurve(oursSamples, duration, stepS);
  const ref = resampleCurve(refSamples, duration, stepS);
  if (!ours.length || !ref.length) return { corr: 0, peakErrorMs: null, deadHoldsOurs: 0, deadHoldsRef: 0, worstWindows: [] };
  const maxO = ours.reduce((m, s) => Math.max(m, s.v), 0) || 1;
  const maxR = ref.reduce((m, s) => Math.max(m, s.v), 0) || 1;
  const oNorm = ours.map((s) => ({ t: s.t, v: s.v / maxO }));
  const rNorm = ref.map((s) => ({ t: s.t, v: s.v / maxR }));
  const corr = Math.max(0, pearsonCorr(oNorm.map((s) => s.v), rNorm.map((s) => s.v)));

  const oPeaks = findVelocityPeaks(oNorm);
  const rPeaks = findVelocityPeaks(rNorm);
  const errs = [];
  for (const rp of rPeaks) {
    if (!oPeaks.length) break;
    const nearest = oPeaks.reduce((best, cur) => (Math.abs(cur.t - rp.t) < Math.abs(best.t - rp.t) ? cur : best), oPeaks[0]);
    const ms = Math.abs(nearest.t - rp.t) * 1000;
    if (ms <= 600) errs.push(ms);
  }
  const peakErrorMs = errs.length ? Math.round(errs.reduce((a, b) => a + b, 0) / errs.length) : null;

  // Per-1-second bucket L1 velocity error to locate worst motion drift windows.
  const buckets = [];
  for (let sec = 0; sec < duration; sec += 1) {
    let diff = 0, cnt = 0;
    for (let i = 0; i < rNorm.length; i++) {
      if (rNorm[i].t >= sec && rNorm[i].t < sec + 1) {
        diff += Math.abs(oNorm[i].v - rNorm[i].v);
        cnt++;
      }
    }
    if (cnt) buckets.push({ t: sec, err: Number((diff / cnt).toFixed(3)) });
  }
  const worstWindows = buckets.sort((a, b) => b.err - a.err).slice(0, 3);
  return {
    corr: Number(corr.toFixed(3)),
    peakErrorMs,
    deadHoldsOurs: detectDeadHolds(oNorm).length,
    deadHoldsRef: detectDeadHolds(rNorm).length,
    worstWindows,
  };
}
