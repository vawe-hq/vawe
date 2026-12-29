// A frame hook that first puts text in a web font measures that font on the first seek, not the fallback, so the first frame matches every later one.
//   node --test tests/media/seek-late-font.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { EnginePage } from '../../harness/lib/engine-page.mjs';

test('the first seek measures a frame hook text in its web font, not the fallback', async () => {
  const page = await EnginePage.open('tests/fixtures/pages/font-late-hook.html', { width: 1920, height: 1080, root: process.cwd() });
  try {
    const width = async () => { await page.seek(0); return page.evaluate(() => document.getElementById('word').dataset.width); };
    const first = await width();
    assert.equal(await width(), first);
    const fallback = await page.evaluate(() => { const word = document.getElementById('word'); word.style.fontFamily = 'monospace'; return String(word.firstChild.offsetWidth); });
    assert.notEqual(first, fallback);
  } finally { await page.close(); }
});
