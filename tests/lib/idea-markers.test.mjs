// harness/lib/idea-markers.mjs: when each marked part of the idea is on screen and when they share a frame.
import test from 'node:test';
import assert from 'node:assert/strict';
import { ideaOverlap, ideaLines } from '../../harness/lib/idea-markers.mjs';

const at = (t, ...visible) => ({ t, visible });

test('marks that share frames give one joined range', () => {
  const r = ideaOverlap([at(1, 'date'), at(2, 'date', 'bloom'), at(2.25, 'date', 'bloom'), at(2.5, 'bloom'), at(3, 'date', 'bloom')], 0.25);
  assert.deepEqual(r.ideas, { date: [1, 3], bloom: [2, 3] });
  assert.deepEqual(r.together, [[2, 2.25], [3, 3]]);
});

test('marks that never share a frame are named in the lines', () => {
  const lines = ideaLines(ideaOverlap([at(1, 'date'), at(5, 'bloom')], 0.25), ['date', 'bloom']);
  assert.ok(lines.some((l) => /never on screen together/.test(l)));
});

test('a mark that is never visible is named', () => {
  const lines = ideaLines(ideaOverlap([at(1, 'date')], 0.25), ['date', 'bloom']);
  assert.ok(lines.some((l) => /never visible: bloom/.test(l)));
});
