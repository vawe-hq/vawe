import { test } from 'node:test';
import assert from 'node:assert/strict';
import { GRID, LOOK_GAP_MAX, lookGap, lookReport } from '../../harness/lib/look-gap.mjs';

const CELLS = GRID[0] * GRID[1];
const solid = (rgb) => Buffer.from(Array.from({ length: CELLS }, () => rgb).flat());

test('the same frame has no gap, black against white has the whole of L', () => {
  assert.equal(lookGap(solid([22, 26, 34]), solid([22, 26, 34])), 0);
  assert.ok(Math.abs(lookGap(solid([0, 0, 0]), solid([255, 255, 255])) - 100) < 0.1);
});

test('a cream ground in place of a slate one is far past the limit, a small shift is not', () => {
  assert.ok(lookGap(solid([22, 26, 34]), solid([244, 238, 224])) > LOOK_GAP_MAX);
  assert.ok(lookGap(solid([22, 26, 34]), solid([28, 32, 42])) < LOOK_GAP_MAX);
});

test('a frame of another size is refused', () => {
  assert.throws(() => lookGap(solid([0, 0, 0]), Buffer.alloc(3)), /two 16x9 rgb24 frames, got 432 and 3 bytes/);
});

test('the report lists the worst shot first and leaves out waived and later seconds', () => {
  const rows = [{ id: 'a', at: 1, gap: LOOK_GAP_MAX }, { id: 'b', at: 2, gap: 20 }, { id: 'c', at: 3, gap: 50 }, { id: 'd', at: 4, gap: 30 }, { id: 'e', at: 99, gap: null }];
  const { off, lines } = lookReport(rows, (at) => at === 4);
  assert.deepEqual(off.map((r) => r.id), ['c', 'b']);
  assert.match(lines[0], /^look: 2 of 4 shots match/);
  assert.match(lines.at(-1), /1 shots are after the end of the reference/);
});
