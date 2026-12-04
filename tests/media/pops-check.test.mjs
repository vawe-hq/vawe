// The pops check on a real page: a one-frame appear and a one-frame jump are reported, a fade and a slide are not, a pop on a declared cut is not.
// Needs Chrome.
//   node --test tests/media/pops-check.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { readPops } from '../../harness/media/see/pops.mjs';

const PAGE = 'tests/fixtures/pages/pops.html';

test('a one-frame appear and jump are pops; a fade, a slide and a pop on a cut are not', async () => {
  const pops = await readPops(PAGE, { dur: 1.2, fps: 30, cuts: [{ at: 0.9 }] });
  assert.deepEqual(pops.map((p) => [p.label.split(' ')[0], p.kind, +p.t.toFixed(2)]).sort(), [['div#appear', 'appears', 0.6], ['div#jump', 'moves', 0.6]]);
});

test('without the cut declared, the pop at 0.9 s is reported too', async () => {
  const pops = await readPops(PAGE, { dur: 1.2, fps: 30, cuts: [] });
  assert.ok(pops.some((p) => p.label.startsWith('div#cut') && p.kind === 'appears'));
});
