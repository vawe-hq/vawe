// splitGlyphs (core/text/split.js): the split text rests exactly where the unsplit text does.
//   node --test tests/media/split-glyphs.test.mjs
// tests/fixtures/pages/split-glyphs.html sets one line in Fraunces (a kerned serif) and splits it by `?by=`.
import test from 'node:test';
import assert from 'node:assert/strict';
import { EnginePage } from '../../harness/lib/engine-page.mjs';
import { decodePng } from '../fixtures/pixels.mjs';

const PAGE = 'tests/fixtures/pages/split-glyphs.html';
const open = (params) => EnginePage.open(PAGE, { width: 1600, height: 600, scale: 1, params, root: '.', duration: 1 });

async function shot(...params) {
  const page = await open(params);
  try { return await page.screenshot(); } finally { await page.close(); }
}

function diffRatio(a, b) {
  const [p, q] = [decodePng(a).pixels, decodePng(b).pixels];
  let ink = 0, off = 0;
  for (let i = 0; i < p.length; i += 3) {
    if (p[i] < 128 || q[i] < 128) ink++;
    if (Math.abs(p[i] - q[i]) > 64) off++;
  }
  return { ink, off, ratio: off / ink };
}

test('a word split by char rests pixel for pixel like the unsplit word', async (t) => {
  const d = diffRatio(await shot('by=char'), await shot());
  t.diagnostic(`differing ink pixels ${d.off} of ${d.ink} (${(d.ratio * 100).toFixed(3)} percent)`);
  assert.ok(d.ratio < 0.005, `${d.off} of ${d.ink} ink pixels differ`);
});

test('a text split by word rests like the unsplit text', async () => {
  const d = diffRatio(await shot('by=word'), await shot());
  assert.ok(d.ratio < 0.005, `${d.off} of ${d.ink} ink pixels differ`);
});

test('a wrapped line with nested markup rests like the unsplit one', async () => {
  const html = 'html=Two <em>wavy</em> lines of AVATAR To  wrap here';
  const d = diffRatio(await shot('by=char', html), await shot(html));
  assert.ok(d.ink > 20000 && d.ratio < 0.005, `${d.off} of ${d.ink} ink pixels differ`);
});

test('a split text still rests like the unsplit text after its font size changes (a viewport-sized font)', async () => {
  const d = diffRatio(await shot('by=char', 'size=110px'), await shot('size=110px'));
  assert.ok(d.ratio < 0.005, `${d.off} of ${d.ink} ink pixels differ`);
});

// These three run inside the page.
function splitGaps() {
  const [a, v, t, o] = ['A', 'V', 'T', 'o'].map((c) => window.__glyphs.find((s) => s.textContent === c));
  const left = (s) => s.getBoundingClientRect().left;
  return { av: left(v) - left(a), to: left(o) - left(t) };
}
function unsplitGaps() {
  const node = document.getElementById('t').firstChild;
  const x = (i) => { const r = document.createRange(); r.setStart(node, i); r.setEnd(node, i + 1); return r.getBoundingClientRect().left; };
  return { av: x(1) - x(0), to: x(4) - x(3) };
}
function loneAdvance() { const r = document.createRange(); r.selectNodeContents(document.getElementById('t')); return r.getBoundingClientRect().width; }

async function evalOn(params, fn) {
  const page = await open(params);
  try { return await page.evaluate(fn); } finally { await page.close(); }
}

test('a kerning pair keeps its kerned gap: the letter spans are placed at the shaped x, not the unkerned advance', async () => {
  const split = await evalOn(['by=char', 'text=AV To'], splitGaps);
  const natural = await evalOn(['text=AV To'], unsplitGaps);
  const lone = await evalOn(['text=A'], loneAdvance);
  assert.ok(Math.abs(split.av - natural.av) < 0.05, `AV gap ${split.av} vs unsplit ${natural.av}`);
  assert.ok(Math.abs(split.to - natural.to) < 0.05, `To gap ${split.to} vs unsplit ${natural.to}`);
  assert.ok(split.av < lone - 5, `AV is tighter (${split.av}) than the unkerned A advance (${lone})`);
});

test('a split in the first script rests like the unsplit text: the engine loads the faces before the scripts run', async () => {
  const d = diffRatio(await shot('early=1'), await shot());
  assert.ok(d.ratio < 0.005, `${d.off} of ${d.ink} ink pixels differ`);
});
