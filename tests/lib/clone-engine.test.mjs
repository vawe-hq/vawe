import test from 'node:test';
import assert from 'node:assert/strict';
import { analyzeMotionProfile, compareMotionProfiles, detectDeadHolds, fitMotionPreset, pearsonCorr } from '../../harness/lib/motion-curve.mjs';
import { choreograph, handoffEnter, handoffExit, spring, whipSettle } from '../../core/motion/physics.js';
import { compositeScore } from '../../harness/media/verify-clone.mjs';
import { coordinateDescent, readPageParams, writePageParams } from '../../harness/media/tune-params.mjs';
import { paramsNearTimestamp, parseParityOutput } from '../../harness/media/auto-polish.mjs';

test('pearsonCorr and compareMotionProfiles score identical curves at 1.0 and shifted curves lower', () => {
  assert.equal(pearsonCorr([0, 0.2, 1.0, 0.4, 0], [0, 0.2, 1.0, 0.4, 0]), 1);
  const ref = Array.from({ length: 40 }, (_, i) => ({ t: i * 0.05, v: Math.exp(-Math.pow((i * 0.05 - 1.0) / 0.15, 2)) }));
  const same = compareMotionProfiles(ref, ref, 2.0);
  assert.equal(same.corr, 1);
  assert.equal(same.peakErrorMs, 0);
  const shifted = ref.map((s) => ({ t: s.t + 0.25, v: s.v }));
  const cmp = compareMotionProfiles(shifted, ref, 2.0);
  assert.ok(cmp.corr < 0.7);
  assert.ok(cmp.peakErrorMs >= 200);
});

test('fitMotionPreset classifies whip-settle, spring-pop, and static-hold', () => {
  const staticSlice = [{ t: 0, v: 0.005 }, { t: 0.1, v: 0.004 }, { t: 0.2, v: 0.006 }];
  assert.equal(fitMotionPreset(staticSlice).preset, 'static-hold');
  const springSlice = [
    { t: 0.0, v: 0.1 }, { t: 0.1, v: 1.0 }, { t: 0.2, v: 0.3 },
    { t: 0.3, v: 0.2 }, { t: 0.4, v: 0.42 }, { t: 0.5, v: 0.15 },
  ];
  assert.equal(fitMotionPreset(springSlice).preset, 'spring-pop');
  assert.equal(detectDeadHolds([{ t: 0, v: 0 }, { t: 0.4, v: 0.005 }, { t: 0.8, v: 0.005 }, { t: 1.0, v: 0.5 }]).length, 1);
  const profile = analyzeMotionProfile(springSlice, [{ start: 0, end: 0.5 }]);
  assert.equal(profile.seamCurves[0].preset, 'spring-pop');
});

test('core/motion/physics.js spring, whipSettle, handoff, and choreograph are pure and bounded', () => {
  assert.equal(spring(0), 0);
  assert.ok(spring(0.22, { stiffness: 320, damping: 14 }) > 1.0, 'underdamped spring overshoots 1.0');
  assert.ok(Math.abs(spring(2.5) - 1.0) < 0.01, 'spring settles to 1.0');
  assert.equal(whipSettle(0, 0.5), 0);
  assert.equal(whipSettle(0.5, 0.5), 1);
  assert.ok(whipSettle(0.15, 0.5) > 0.7, 'whipSettle front-loads travel');
  assert.equal(handoffExit(0.5, 1.0, 0.2), 0);
  assert.equal(handoffExit(1.0, 1.0, 0.2), 1);
  assert.equal(handoffEnter(0.9, 1.0), 0);
  assert.ok(handoffEnter(1.15, 1.0) > 0.8);
  const ch = choreograph(1.2, 1.0);
  assert.ok(ch.hero > ch.secondary(0) && ch.secondary(0) > ch.secondary(1));
  assert.ok(ch.drift > 0);
});

test('compositeScore weights available axes into 0-100', () => {
  assert.equal(compositeScore({ ssimMean: 1, motionCorr: 1, colorScore: 1, beatScore: 1, ocrScore: 1 }), 100);
  assert.equal(compositeScore({ ssimMean: 0.8, motionCorr: 0.8, colorScore: 0.8, beatScore: null, ocrScore: null }), 80);
});

test('coordinateDescent minimizes convex loss and readPageParams/writePageParams round-trip', async () => {
  const res = await coordinateDescent(
    { a: 0, b: 10 },
    { a: { min: -5, max: 10, step: 2 }, b: { min: 0, max: 12, step: 2 } },
    (p) => Math.pow(p.a - 4, 2) + Math.pow(p.b - 6, 2),
    { rounds: 3 },
  );
  assert.equal(res.best.a, 4);
  assert.equal(res.best.b, 6);
  assert.equal(res.bestLoss, 0);

  const html = '<script>const PARAMS = { t5: 5.4, zoom: 1.85 };</script>';
  assert.deepEqual(readPageParams(html), { t5: 5.4, zoom: 1.85 });
  const updated = writePageParams(html, { t5: 5.15, zoom: 2.0 });
  assert.deepEqual(readPageParams(updated), { t5: 5.15, zoom: 2.0 });
});

test('auto-polish parses parity stdout and matches nearby timing PARAMS', () => {
  const sample = `✓ in-RAM parity (223 frames @ 15 fps, 320x180) in 2.3s: 60.0/100\n  1. Stills SSIM:    0.639 · worst: 2.00s (0.49), 3.00s (0.51), 9.00s (0.55)\n  2. Motion Parity:  corr 0.472 · worst: 7s`;
  const parsed = parseParityOutput(sample);
  assert.equal(parsed.composite, 60.0);
  assert.equal(parsed.ssimMean, 0.639);
  assert.equal(parsed.motionCorr, 0.472);
  assert.deepEqual(parsed.worstTimes, [{ t: 2, ssim: 0.49 }, { t: 3, ssim: 0.51 }, { t: 9, ssim: 0.55 }]);
  const near = paramsNearTimestamp({ tPanRight: 1.92, tLogo: 10.72, zoomScale: 2.8 }, 2.0, 1.0);
  assert.deepEqual(near, [{ key: 'tPanRight', val: 1.92 }]);
});
