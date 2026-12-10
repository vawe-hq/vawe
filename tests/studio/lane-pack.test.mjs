import test from 'node:test';
import assert from 'node:assert/strict';
import { packLane, isCompact, COMPACT_PX } from '../../studio/ui/lane-pack.js';

test('clips that do not touch share one row', () => {
  const r = packLane([{ left: 0, width: 40 }, { left: 50, width: 40 }]);
  assert.deepEqual(r, { rows: 1, placed: [0, 0] });
});

test('clips that start together go to separate rows', () => {
  const r = packLane([{ left: 10, width: 36 }, { left: 10, width: 36 }, { left: 10, width: 36 }]);
  assert.equal(r.rows, 3);
  assert.deepEqual([...r.placed].sort(), [0, 1, 2]);
});

test('a clip fits in the first row that is free again', () => {
  const r = packLane([{ left: 0, width: 100 }, { left: 20, width: 30 }, { left: 60, width: 30 }, { left: 110, width: 10 }]);
  assert.deepEqual(r.placed, [0, 1, 1, 0]);
});

test('a gap of 2 px is kept between neighbours', () => {
  assert.deepEqual(packLane([{ left: 0, width: 40 }, { left: 41, width: 10 }]).placed, [0, 1]);
  assert.deepEqual(packLane([{ left: 0, width: 40 }, { left: 42, width: 10 }]).placed, [0, 0]);
});

test('past maxRows the clip overflows with -1', () => {
  const items = Array.from({ length: 5 }, () => ({ left: 0, width: 30 }));
  const r = packLane(items, 3);
  assert.equal(r.rows, 3);
  assert.equal(r.placed.filter((p) => p === -1).length, 2);
});

test('an empty lane is one row', () => {
  assert.deepEqual(packLane([]), { rows: 1, placed: [] });
});

test('the same input packs the same way', () => {
  const items = [{ left: 5, width: 20 }, { left: 5, width: 20 }, { left: 0, width: 80 }];
  assert.deepEqual(packLane(items), packLane(items));
});

test('compact is under the label width', () => {
  assert.equal(isCompact(COMPACT_PX - 1), true);
  assert.equal(isCompact(COMPACT_PX), false);
});
