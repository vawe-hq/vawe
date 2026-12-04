// tests/media/camera-scaled-text.test.mjs: the draft's text probe reads the size a viewer sees. Needs Chrome.
//   node --test tests/media/camera-scaled-text.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { openPage, settle, resolveFrame } from '../../harness/media/render-page.mjs';
import { readLines, sampleLayout } from '../../harness/media/draft-check.mjs';

const PAGE = 'tests/fixtures/pages/camera-scaled-text.html';

test('a text under an individual scale property counts at its size on screen, a tilted line reports its angle, and a flex row of letters is one layout block', async () => {
  const opened = await openPage(PAGE, resolveFrame(PAGE, {}));
  try {
    await opened.page.goto(opened.url, { waitUntil: 'load' });
    await settle(opened.page);
    const { lines } = await readLines(opened.page);
    assert.equal(lines.find((l) => l.text === 'Zoomed label').fontPx, 40);
    const tilted = lines.find((l) => l.text === 'Tilted');
    assert.ok(Math.abs(tilted.tilted.angle - (6 * Math.PI) / 180) < 1e-6);
    assert.equal(tilted.ink, undefined);
    const [layout] = await sampleLayout(opened.page, [0], async () => {});
    assert.equal(layout.texts.find((t) => t.text === 'Zoomed label').fontPx, 40);
    assert.equal(new Set(['S', 'H', 'I', 'P'].map((c) => layout.texts.find((t) => t.text === c).block)).size, 1);
  } finally { await opened.close(); }
});
