import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ICONS, mixIcon, pathOf, iconPhase, ringAngle } from '../../core/motion/icons.js';

test('icons that change into each other have the same strokes and points', () => {
  for (const [a, b] of [['menu', 'close'], ['play', 'pause'], ['download', 'done']]) {
    assert.deepEqual(ICONS[a].map((s) => s.length), ICONS[b].map((s) => s.length), `${a} and ${b}`);
  }
});

test('mixIcon gives each icon at its end and the middle between', () => {
  assert.deepEqual(mixIcon(ICONS.menu, ICONS.close, 0), ICONS.menu);
  assert.deepEqual(mixIcon(ICONS.menu, ICONS.close, 1), ICONS.close);
  assert.deepEqual(mixIcon(ICONS.menu, ICONS.close, 0.5)[0][0], [5, 6.5]);
});

test('pathOf writes a path, closed on request', () => {
  assert.equal(pathOf([[1, 2], [3.333, 4]]), 'M1 2L3.33 4');
  assert.equal(pathOf([[1, 2], [3, 4]], true), 'M1 2L3 4Z');
});

test('iconPhase: once stays, toggle returns, loop keeps going', () => {
  assert.equal(iconPhase(999, { at: [1000] }), 0);
  assert.equal(iconPhase(9000, { at: [1000] }), 1);
  const toggle = { mode: 'toggle', at: [1000, 3000] };
  assert.equal(iconPhase(2000, toggle), 1);
  assert.equal(iconPhase(4000, toggle), 0);
  const loop = { mode: 'loop', at: [0], period: 2000 };
  assert.equal(iconPhase(0, loop), 0);
  assert.equal(iconPhase(900, loop), 1);
  assert.equal(iconPhase(1900, loop), 0);
  assert.equal(iconPhase(2900, loop), 1);
});

test('ringAngle is still before the strike and dies out after it', () => {
  assert.equal(ringAngle(500, { at: 600 }), 0);
  assert.ok(Math.abs(ringAngle(700, { at: 600 })) > 10);
  assert.ok(Math.abs(ringAngle(3600, { at: 600 })) < 0.1);
});
