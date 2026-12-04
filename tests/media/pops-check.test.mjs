// The pops check on a real page: a one-frame appear and a one-frame jump are reported, a fade and a slide are not, a pop on a declared cut or under a waiver is not.
// Needs Chrome.
//   node --test tests/media/pops-check.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { readPops } from '../../harness/media/see/pops.mjs';

const PAGE = 'tests/fixtures/pages/pops.html';
const CUT = [{ at: 0.9 }];

test('a one-frame appear and jump are pops; a fade, a slide and a pop on a cut are not', async () => {
  const { pops } = await readPops(PAGE, { dur: 1.2, fps: 30, cuts: CUT });
  assert.deepEqual(pops.map((p) => [p.label.split(' ')[0], p.kind, +p.t.toFixed(2)]).sort(), [['div#appear', 'appears', 0.6], ['div#jump', 'moves', 0.6]]);
});

test('without the cut declared, the pop at 0.9 s is reported too', async () => {
  const { pops } = await readPops(PAGE, { dur: 1.2, fps: 30, cuts: [] });
  assert.ok(pops.some((p) => p.label.startsWith('div#cut') && p.kind === 'appears'));
});

test('a "pops" waiver with a reason that counts drops the pops in its window; another code does not', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pops-waiver-'));
  const reason = 'at 0.6 s the boxes stamp on in 1 frame, 300 px wide: the stamp is the point of the shot';
  const pageWith = (name, entry) => {
    const file = path.join(dir, `${name}.html`);
    const authoring = JSON.stringify({ allow: [entry], _why: { [entry]: reason } });
    fs.writeFileSync(file, fs.readFileSync(PAGE, 'utf8').replace('</head>', `<script type="application/json" id="authoring">${authoring}</script></head>`));
    return file;
  };
  try {
    assert.deepEqual((await readPops(pageWith('waived', 'pops@0.5-0.7'), { dur: 1.2, fps: 30, cuts: CUT })).pops, []);
    assert.equal((await readPops(pageWith('other', 'dead-stop@0.5-0.7'), { dur: 1.2, fps: 30, cuts: CUT })).pops.length, 2);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});
