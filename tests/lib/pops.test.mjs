import test from 'node:test';
import assert from 'node:assert/strict';
import { confirmPops, findPops, groupPops, popLine } from '../../harness/lib/pops.mjs';

const W = 1920, H = 1080, FPS = 30, N = 12;
const frame = (tracks, parent = tracks.map(() => -1)) => ({
  times: Array.from({ length: N }, (_, k) => +(k / FPS).toFixed(4)), tracks, labels: tracks.map((_, i) => `el${i}`), parent, area: W * H, width: W, height: H,
});
const still = (o = {}) => Array.from({ length: N }, () => [400, 300, 200, 100, o.alpha ?? 1, o.alpha ?? 1]);
const alphaAt = (fn) => Array.from({ length: N }, (_, k) => [400, 300, 200, 100, fn(k), fn(k)]);
const xAt = (fn) => Array.from({ length: N }, (_, k) => [fn(k), 300, 200, 100, 1, 1]);

test('findPops: an element that is hidden, then fully visible in the next frame, appears', () => {
  const pops = findPops(frame([alphaAt((k) => (k < 5 ? 0 : 1))]), { fps: FPS });
  assert.deepEqual(pops.map((p) => [p.kind, p.label]), [['appears', 'el0']]);
  assert.ok(Math.abs(pops[0].t - 5 / FPS) < 1e-3);
});

test('findPops: a fade over several frames is no pop, a vanish in one frame is', () => {
  assert.deepEqual(findPops(frame([alphaAt((k) => Math.min(1, Math.max(0, (k - 3) / 4)))]), { fps: FPS }), []);
  assert.equal(findPops(frame([alphaAt((k) => (k < 6 ? 1 : 0))]), { fps: FPS })[0].kind, 'vanishes');
});

test('findPops: a jump in place is a pop, a smooth move of the same distance is not', () => {
  const jump = findPops(frame([xAt((k) => (k < 6 ? 400 : 700))]), { fps: FPS });
  assert.deepEqual(jump.map((p) => [p.kind, p.by]), [['moves', 300]]);
  assert.deepEqual(findPops(frame([xAt((k) => 400 + k * 27)]), { fps: FPS }), []);
});

test('findPops: a step under 3% of the frame height is no jump', () => {
  assert.deepEqual(findPops(frame([xAt((k) => (k < 6 ? 400 : 420))]), { fps: FPS }), []);
});

test('findPops: a change of size in one frame is reported as a resize', () => {
  const grow = Array.from({ length: N }, (_, k) => [400, 300, k < 6 ? 200 : 500, 100, 1, 1]);
  assert.deepEqual(findPops(frame([grow]), { fps: FPS }).map((p) => [p.kind, p.by]), [['resizes', 300]]);
});

test('findPops: a pop inside a declared cut, widened by 1.5 frames, is not reported', () => {
  const tracks = [alphaAt((k) => (k < 5 ? 0 : 1))];
  assert.equal(findPops(frame(tracks), { fps: FPS, cuts: [{ at: 5 / FPS }] }).length, 0);
  assert.equal(findPops(frame(tracks), { fps: FPS, cuts: [{ at: 5 / FPS, start: 4.5 / FPS, end: 5.5 / FPS }] }).length, 0);
  assert.equal(findPops(frame(tracks), { fps: FPS, cuts: [{ at: 9 / FPS }] }).length, 1);
});

test('findPops: a child of a parent that pops is not listed, and the parent moving carries the child', () => {
  const parent = alphaAt((k) => (k < 5 ? 0 : 1));
  const child = alphaAt((k) => (k < 5 ? 0 : 1));
  assert.deepEqual(findPops(frame([parent, child], [-1, 0]), { fps: FPS }).map((p) => p.label), ['el0']);
  const carrier = xAt((k) => (k < 6 ? 400 : 800));
  const riding = xAt((k) => (k < 6 ? 420 : 820));
  assert.deepEqual(findPops(frame([carrier, riding], [-1, 0]), { fps: FPS }).map((p) => p.label), ['el0']);
});

test('findPops: a data-world element changing in one frame is a cut, and its children with it', () => {
  const world = alphaAt((k) => (k < 5 ? 0 : 1));
  const child = alphaAt((k) => (k < 5 ? 0 : 1));
  const boxes = { ...frame([world, child], [-1, 0]), world: [true, false] };
  assert.deepEqual(findPops(boxes, { fps: FPS }), []);
});

test('findPops: a hairline, a hidden element and a full-frame ground are not read as popping', () => {
  const dot = Array.from({ length: N }, (_, k) => [400, 300, 4, 4, k < 5 ? 0 : 1, 1]);
  const ground = Array.from({ length: N }, (_, k) => [k < 6 ? 0 : 50, 0, 1900, 1070, 1, 1]);
  assert.deepEqual(findPops(frame([dot, ground, still({ alpha: 0 })]), { fps: FPS }), []);
});

test('popLine: names the second, the frame, the element and what jumped by how much', () => {
  const [p] = findPops(frame([xAt((k) => (k < 6 ? 400 : 700))]), { fps: FPS });
  assert.equal(popLine(groupPops([p])[0], FPS), '0.20 s (f6)  el0  jumps 300 px in one frame');
});

const letter = (k0) => Array.from({ length: N }, (_, k) => [100 + k0 * 60, 300, 58, 60, k < k0 ? 0 : 1, 1]);

test('groupPops: a typed line of letters in one parent is one row, however many letters', () => {
  const line = Array.from({ length: N }, () => [100, 300, 300, 40, 1, 1]);
  const letters = [3, 4, 5, 6, 7].map(letter);
  const boxes = { ...frame([line, ...letters], [-1, 0, 0, 0, 0, 0]), labels: ['p.line', ...letters.map(() => 'span.g "a"')] };
  const rows = groupPops(findPops(boxes, { fps: FPS }));
  assert.equal(rows.length, 1);
  assert.equal(rows[0].n, 5);
  assert.match(popLine(rows[0], FPS), /5 x span\.g to /);
});

test('groupPops: one element that appears and later vanishes is two rows, never one row of mixed kinds', () => {
  const rows = groupPops(findPops(frame([alphaAt((k) => (k >= 3 && k < 6 ? 1 : 0))]), { fps: FPS }));
  assert.deepEqual(rows.map((r) => r.kind), ['appears', 'vanishes']);
});

test('groupPops: pops more than 0.25 s apart are separate rows', () => {
  const rows = groupPops([{ t: 0.1, k: 3, label: 'canvas#a', parent: '', kind: 'appears', by: 1 }, { t: 1.2, k: 36, label: 'canvas#a', parent: '', kind: 'appears', by: 1 }]);
  assert.equal(rows.length, 2);
});

const series = (spike) => Array.from({ length: N - 1 }, (_, j) => ({ t: (j + 1) / FPS, v: spike[j + 1] ?? 0.02 }));

test('confirmPops: a DOM pop whose frame shows no spike in the picture is dropped, a clear spike is kept', () => {
  const pops = findPops(frame([alphaAt((k) => (k < 5 ? 0 : 1))]), { fps: FPS });
  assert.equal(confirmPops(pops, series({ 4: 8.6, 5: 8.8, 6: 8.7 }), FPS).length, 0);
  assert.equal(confirmPops(pops, series({ 5: 3.8 }), FPS).length, 1);
  assert.equal(confirmPops(pops, series({ 5: 0.1 }), FPS).length, 0);
});
