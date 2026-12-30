import { test } from 'node:test';
import assert from 'node:assert/strict';
import { normalMap } from '../../core/surfaces/relight.js';

const ramp = (w, h) => Float32Array.from({ length: w * h }, (_, i) => (i % w) / (w - 1));
const pixel = (map, w, x, y) => [...map.slice((y * w + x) * 4, (y * w + x) * 4 + 4)];

test('normalMap: a flat picture faces straight out', () => {
  const [r, g] = pixel(normalMap(new Float32Array(64).fill(0.5), 8, 8), 8, 4, 4);
  assert.ok(Math.abs(r - 128) <= 1 && Math.abs(g - 128) <= 1);
});

test('normalMap: brighter to the right leans the normal to the left and keeps the height in blue', () => {
  const map = normalMap(ramp(32, 8), 32, 8, { form: 1, detail: 1 });
  const [r, g, b] = pixel(map, 32, 16, 4);
  assert.ok(r < 100);
  assert.ok(Math.abs(g - 128) <= 1);
  assert.ok(pixel(map, 32, 24, 4)[2] > b);
});
