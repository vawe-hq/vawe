import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import assert from 'node:assert/strict';
import { pixelLint, cameraSpeed, motionPath, readPixelMotion } from '../../harness/lib/pixel-motion.mjs';
import { parseDecls } from '../../harness/lib/design-decls.mjs';
import { nativeRuns } from '../../harness/cli/engine.mjs';
import LIMITS from '../../taste/build/limits.json' with { type: 'json' };

const FPS = 30, W = 1920, H = 1080;
const still = { tx: 0, ty: 0, scale: 0, rot: 0 };
const drift = { tx: 30, ty: 0, scale: 0, rot: 0 };
const group = (id, speed, { area = 0.05, cx = 960, cy = 540 } = {}) => ({ id, area, cx, cy, vx: speed, vy: 0, speed });

/** A motion file of `seconds` at 30 fps; `at(t)` gives { camera, groups, known_share } of each frame. */
const film = (seconds, at) => ({
  v: 1, fps: FPS, w: W, h: H, grid: [32, 18],
  frames: Array.from({ length: Math.round(seconds * FPS) }, (_, i) => {
    const t = +(i / FPS).toFixed(4);
    const f = at(t, i);
    return { t, camera: f.camera ?? still, moving_share: 0, known_share: f.known ?? 0.9, groups: f.groups ?? [] };
  }),
});
const codes = (motion, opts) => pixelLint(motion, opts).map((f) => f.code);
const LIVE = LIMITS['live-hold'];

test('camera speed adds pan, zoom and turn at the frame corner, scaled to a 1080 frame', () => {
  assert.equal(cameraSpeed({ tx: 30, ty: 40, scale: 0, rot: 0 }, { w: W, h: H }), 50);
  assert.equal(cameraSpeed({ tx: 30, ty: 40 }, { w: 960, h: 540 }), 100);
  assert.ok(Math.abs(cameraSpeed({ scale: 0.01 }, { w: W, h: H }) - Math.hypot(W, H) / 200) < 1e-9);
});

test('a shot with a still camera fires camera-never-moves; a slow drift does not', () => {
  const alive = (t) => ({ groups: [group('a', 50 + 10 * Math.sin(t)), group('b', 20)] });
  const flagged = pixelLint(film(4, alive));
  assert.deepEqual(flagged.map((f) => f.code), ['camera-never-moves']);
  assert.match(flagged[0].what, /1 of 1 shot/);
  assert.equal(flagged[0].rule, 'constant-camera');
  assert.deepEqual(codes(film(4, (t) => ({ ...alive(t), camera: drift }))), []);
});

test('camera: still skips the camera check with a reason, and asks for one without', () => {
  const quiet = film(4, () => ({ groups: [group('a', 50), group('b', 20)] }));
  const reasoned = parseDecls('## Declared\n- camera: still (a locked-off product shot)\n');
  assert.equal(reasoned.cameraReason, 'a locked-off product shot');
  assert.deepEqual(codes(quiet, reasoned), []);
  const bare = parseDecls('## Declared\n- camera: still\n');
  const asked = pixelLint(quiet, bare);
  assert.deepEqual(asked.map((f) => f.code), ['camera-never-moves']);
  assert.match(asked[0].what, /no reason/);
});

test('a punchy shot needs no camera move; each long shot is judged on its own', () => {
  const at = () => ({ groups: [group('a', 50), group('b', 20)] });
  const cutAt = (c) => [film(5, (t) => ({ ...at(), camera: t >= c ? drift : still })), { shots: [{ start: 0, end: c }, { start: c, end: 5 }] }];
  assert.deepEqual(codes(...cutAt(1)), []);
  assert.deepEqual(codes(...cutAt(2)), ['camera-never-moves']);
});

test('a single mover with nothing else moving for over 1 s fires no-secondary, named by the smallest element box under it', () => {
  const motion = film(3, (t) => ({ camera: t < 0.5 ? drift : still, groups: [group('hero', 400, { area: 0.2, cx: 480, cy: 270 })] }));
  const boxes = { times: [0, 1, 2], width: 960, height: 540, area: 960 * 540, labels: ['div.card', 'canvas#stage'], tracks: [
    [[200, 100, 100, 100, 1, 1], [200, 100, 100, 100, 1, 1], [200, 100, 100, 100, 1, 1]],
    [[0, 0, 400, 300, 1, 1], [0, 0, 400, 300, 1, 1], [0, 0, 400, 300, 1, 1]],
  ] };
  const found = pixelLint(motion, { boxes }).filter((f) => f.code === 'no-secondary');
  assert.equal(found.length, 1);
  assert.equal(found[0].rule, 'one-hero-motion');
  assert.match(found[0].what, /^div\.card \(group hero at 25%, 25% of the frame\) moves alone for 2\.5 s/);
  assert.match(pixelLint(motion).find((f) => f.code === 'no-secondary').what, /^group hero at 25%, 25% of the frame/);
});

test('two movers offset in time, with a slow camera, fire nothing', () => {
  const motion = film(4, (t) => ({ camera: drift, groups: [group('a', t < 2.5 ? 300 : 0), group('b', t > 0.4 ? 120 : 0)] }));
  assert.deepEqual(codes(motion), []);
});

test('three groups that start and stop on the same frame fire lockstep; a stagger of two frames does not', () => {
  const trio = (gap) => film(3, (t, i) => ({ camera: drift, groups: ['a', 'b', 'c'].map((id, k) => group(id, i >= 20 + k * gap && i < 50 + k * gap ? 200 : 0)) }));
  const found = pixelLint(trio(0)).filter((f) => f.code === 'lockstep');
  assert.equal(found.length, 1);
  assert.match(found[0].what, /^3 parts start at 0\.67 s/);
  assert.deepEqual(codes(trio(2)), []);
});

test('a group that stops from over the jolt limit in one step fires dead-stop, and the stop is no jerk; an eased stop fires neither', () => {
  const stop = film(3, (t, i) => ({ camera: drift, groups: [group('a', i < 40 ? LIVE.jolt_px_per_s + 100 : 0), group('b', 30)] }));
  const found = pixelLint(stop);
  assert.deepEqual(found.map((f) => f.code), ['dead-stop']);
  assert.match(found[0].what, /from 700 px\/s/);
  const eased = film(3, (t, i) => ({ camera: drift, groups: [group('a', Math.max(0, 700 - Math.max(0, i - 30) * 60)), group('b', 30)] }));
  assert.deepEqual(codes(eased), []);
});

test('a speed jump from one frame to the next fires jerk', () => {
  const jump = film(3, (t, i) => ({ camera: drift, groups: [group('a', i < 40 ? 100 : 900), group('b', 30)] }));
  assert.deepEqual(codes(jump), ['jerk']);
});

test('nothing moving for over 0.5 s fires dead-hold; a long hold whose frames have low known_share does not', () => {
  const hold = (known) => film(4, (t) => (t >= 1 && t < 3 ? { camera: still, known, groups: [] } : { camera: drift, groups: [group('a', 80), group('b', 30)] }));
  const found = pixelLint(hold(0.9));
  assert.deepEqual(found.map((f) => f.code), ['dead-hold']);
  assert.match(found[0].what, /^nothing moves for 2\.0 s from 1\.00 s/);
  assert.deepEqual(codes(hold(0.2)), []);
});

test('a camera over 400 px/s fires camera-too-fast; a frame next to a cut does not', () => {
  const whip = film(4, (t) => ({ camera: t >= 2 && t < 2.5 ? { tx: 900 } : drift, groups: [group('a', 80), group('b', 30)] }));
  assert.deepEqual(codes(whip), ['camera-too-fast']);
  const cut = film(4, (t) => ({ camera: Math.abs(t - 2) < 0.02 ? { tx: 5000 } : drift, groups: [group('a', 80), group('b', 30)] }));
  assert.deepEqual(codes(cut, { shots: [{ start: 0, end: 2 }, { start: 2, end: 4 }] }), []);
});

test('a dev draft names its motion file beside the mp4; a window and a ship name none', () => {
  const page = 'templates/swiss-concert/page.html';
  assert.equal(motionPath('out/x-draft.mp4'), 'out/x.motion.json');
  assert.equal(nativeRuns('dev', {}, page, 'x')[0].motion, 'out/x.motion.json');
  assert.equal(nativeRuns('dev', { from: 1 }, page, 'x')[0].motion, undefined);
  assert.equal(nativeRuns('ship', {}, page, 'x')[0].motion, undefined);
});

test('a motion file older than the page or of another version is not read', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pixel-'));
  const page = path.join(dir, 'page.html');
  const file = path.join(dir, 'x.motion.json');
  fs.writeFileSync(page, '<meta name="duration" content="1">');
  fs.writeFileSync(file, JSON.stringify(film(1, () => ({}))));
  assert.ok(readPixelMotion(file, page));
  fs.utimesSync(file, new Date(0), new Date(0));
  assert.equal(readPixelMotion(file, page), null);
  fs.writeFileSync(file, JSON.stringify({ ...film(1, () => ({})), v: 2 }));
  assert.equal(readPixelMotion(file, page), null);
  fs.rmSync(dir, { recursive: true, force: true });
});
