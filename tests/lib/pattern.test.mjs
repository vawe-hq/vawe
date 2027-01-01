import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cellSegments, meshPoint, tileTurns } from '../../core/surfaces/pattern.js';

test('cellSegments: nothing when the level misses, one crossing placed by height, two for a saddle', () => {
  assert.deepEqual(cellSegments([0, 0, 0, 0], 0.5, 0, 0, 10), []);
  assert.deepEqual(cellSegments([1, 0, 0, 0], 0.75, 0, 0, 10), [[[2.5, 0], [0, 2.5]]]);
  assert.equal(cellSegments([1, 0, 1, 0], 0.5, 0, 0, 10).length, 2);
});

test('meshPoint: the same seed and time give the same point, and it stays near its grid place', () => {
  const opts = { seed: 3, size: 100 };
  assert.deepEqual(meshPoint(2, 1, 1.5, opts), meshPoint(2, 1, 1.5, opts));
  const [x, y] = meshPoint(2, 1, 4, opts);
  assert.ok(Math.abs(x - 200) <= 51 && Math.abs(y - 100) <= 51);
});

test('tileTurns: still at first, one quarter after a wave has passed, two after the next', () => {
  assert.equal(tileTurns(0, 3, 2), 0);
  assert.equal(tileTurns(1.5, 0, 0), 1);
  assert.equal(tileTurns(3.1, 0, 0), 2);
});
