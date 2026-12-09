import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { parseFpsArg, classifyPacing, resolveStripRate, PACING_HOLD_FPS, PACING_NORMAL_FPS, PACING_FAST_FPS, AUTO_SPAN_FAST, AUTO_SPAN_NORMAL, AUTO_SPAN_HOLD } from '../../harness/media/see/pacing.mjs';

const series = (from, vals) => vals.map((v, i) => ({ t: +(from + i * 0.1).toFixed(3), v }));

test('parseFpsArg accepts auto, native, and positive numbers and rejects bad inputs', () => {
  assert.deepEqual(parseFpsArg(undefined), { mode: 'auto', fps: null });
  assert.deepEqual(parseFpsArg('auto'), { mode: 'auto', fps: null });
  assert.deepEqual(parseFpsArg('native'), { mode: 'native', fps: null });
  assert.deepEqual(parseFpsArg('30'), { mode: 'fixed', fps: 30 });
  assert.deepEqual(parseFpsArg(60), { mode: 'fixed', fps: 60 });
  assert.match(parseFpsArg(0).error, /--fps/);
  assert.match(parseFpsArg(-5).error, /--fps/);
  assert.match(parseFpsArg('fast').error, /--fps/);
});

test('classifyPacing picks 60fps for fast finals, 30fps for drafts and normal motion, and 12fps for static holds', () => {
  const fastEnergy = series(1, [0.1, 12, 10, 4, 0.2]);
  const fast60 = classifyPacing({ energy: fastEnergy, from: 1, to: 1.5, sourceFps: 60 });
  assert.equal(fast60.tier, 'fast');
  assert.equal(fast60.fps, PACING_FAST_FPS);
  assert.equal(fast60.span, AUTO_SPAN_FAST);

  const fast30 = classifyPacing({ energy: fastEnergy, from: 1, to: 1.5, sourceFps: 30 });
  assert.equal(fast30.tier, 'fast');
  assert.equal(fast30.fps, 30);
  assert.equal(fast30.span, AUTO_SPAN_NORMAL);

  const shortCut60 = classifyPacing({ energy: series(1, [0.2, 0.2]), from: 1, to: 1.5, cutSpan: 0.2, sourceFps: 60 });
  assert.equal(shortCut60.tier, 'fast');
  assert.equal(shortCut60.fps, 60);

  const normal60 = classifyPacing({ energy: series(1, [0.1, 2.0, 1.5, 0.2]), from: 1, to: 1.5, sourceFps: 60 });
  assert.equal(normal60.tier, 'normal');
  assert.equal(normal60.fps, PACING_NORMAL_FPS);
  assert.equal(normal60.span, AUTO_SPAN_NORMAL);

  const hold60 = classifyPacing({ energy: series(1, [0.1, 0.2, 0.1, 0.05]), from: 1, to: 1.5, sourceFps: 60 });
  assert.equal(hold60.tier, 'hold');
  assert.equal(hold60.fps, PACING_HOLD_FPS);
  assert.equal(hold60.span, AUTO_SPAN_HOLD);
});

test('resolveStripRate handles auto, native, fixed, and explicit span override', () => {
  const energy = series(0, [0.1, 0.1, 11, 9, 0.1]);
  const auto = resolveStripRate({ fpsArg: 'auto', energy, at: 0.25, dur: 2, sourceFps: 60 });
  assert.equal(auto.fps, 60);
  assert.equal(auto.span, AUTO_SPAN_FAST);

  const customSpan = resolveStripRate({ fpsArg: 'auto', spanArg: 0.8, energy, at: 0.25, dur: 2, sourceFps: 60 });
  assert.equal(customSpan.span, 0.8);

  const native30 = resolveStripRate({ fpsArg: 'native', energy, at: 1, dur: 2, sourceFps: 30 });
  assert.equal(native30.tier, 'native');
  assert.equal(native30.fps, 30);

  const fixed = resolveStripRate({ fpsArg: '24', energy, at: 1, dur: 2, sourceFps: 30 });
  assert.equal(fixed.tier, 'fixed');
  assert.equal(fixed.fps, 24);
  assert.equal(fixed.span, 1);
});

test('strip CLI defaults to pacing-adaptive 30/60fps and supports --fps native', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pacing-'));
  const mk = (name, rate) => {
    const f = path.join(dir, name);
    execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', `testsrc=size=160x90:rate=${rate}:duration=1.5`, '-pix_fmt', 'yuv420p', f]);
    return f;
  };
  const v30 = mk('d-draft.mp4', 30);
  const v60 = mk('f.mp4', 60);
  const r30 = spawnSync(process.execPath, ['harness/media/see.mjs', v30, '--moment', '0.7', '--out', path.join(dir, 'o30')], { encoding: 'utf8' });
  assert.equal(r30.status, 0, r30.stderr);
  assert.match(r30.stdout, /30 fps \(/);

  const r60 = spawnSync(process.execPath, ['harness/media/see.mjs', v60, '--moment', '0.7', '--fps', 'native', '--span', '0.2', '--out', path.join(dir, 'o60')], { encoding: 'utf8' });
  assert.equal(r60.status, 0, r60.stderr);
  assert.match(r60.stdout, /60 fps \(native 60 fps\)/);
  fs.rmSync(dir, { recursive: true, force: true });
});
