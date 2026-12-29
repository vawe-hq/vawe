// A picture under full size of a page with a backdrop-filter keeps the blurred part on its own side.
//   node --test tests/media/backdrop-small-still.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { openPage, resolveFrame } from '../../harness/media/page-open.mjs';
import { pixelsAt } from '../fixtures/pixels.mjs';

const PAGE = 'tests/fixtures/pages/backdrop-half.html';

for (const w of [960, 1280]) {
  test(`a still ${w} px wide keeps the red bar on its own side of the glass`, async () => {
    const { page, close } = await openPage(PAGE, resolveFrame(PAGE, { final: true, w }));
    try {
      await page.seek(0);
      const row = pixelsAt(await page.screenshot(), [[0.1, 0.5], [0.4, 0.5], [0.6, 0.5], [0.9, 0.5]]);
      assert.deepEqual(row.map(([, green]) => green > 128), [false, true, true, true]);
    } finally { await close(); }
  });
}
