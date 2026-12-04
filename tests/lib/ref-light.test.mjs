import test from 'node:test';
import assert from 'node:assert/strict';
import { measureLight, lightOfFrame } from '../../harness/lib/ref-measure/light.mjs';

const W = 160, H = 90;
const canvas = (fn) => {
  const g = new Uint8Array(W * H);
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) g[y * W + x] = fn(x / W, y / H);
  return g;
};
const film = (gray, n = 6) => ({ w: W, h: H, n, frame: () => gray });

test('left half bright points left', () => {
  const l = measureLight(film(canvas((x) => (x < 0.5 ? 220 : 30))));
  assert.ok(l.direction.x < -0.9, JSON.stringify(l));
  assert.ok(Math.abs(l.direction.y) < 0.2);
});

test('top bright points up (y is down)', () => {
  const l = measureLight(film(canvas((x, y) => 40 + 180 * (1 - y))));
  assert.ok(l.direction.y < -0.9, JSON.stringify(l));
});

test('a uniform frame has no light', () => {
  assert.equal(measureLight(film(canvas(() => 128))), null);
});

test('a flat frame under the range threshold has no light', () => {
  assert.equal(measureLight(film(canvas((x) => 120 + 10 * x))), null);
});

test('fewer than 3 frames has no light', () => {
  assert.equal(measureLight(film(canvas((x) => (x < 0.5 ? 220 : 30)), 2)), null);
});

test('a hard edge is harder than a ramp', () => {
  const hard = lightOfFrame(canvas((x) => (x < 0.5 ? 220 : 30)), W, H).softness;
  const soft = lightOfFrame(canvas((x) => 220 - 190 * x), W, H).softness;
  assert.ok(hard < 0.5 && soft > 0.9 && soft > hard, `${hard} ${soft}`);
});
