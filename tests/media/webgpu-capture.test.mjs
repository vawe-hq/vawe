// A final frame of a page that draws with WebGPU shows the drawing.
//   node --test tests/media/webgpu-capture.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { openPage, resolveFrame } from '../../harness/media/page-open.mjs';
import { pixelsAt } from '../fixtures/pixels.mjs';

const PAGE = 'tests/fixtures/pages/webgpu-clear.html';

test('a final frame of a WebGPU page shows what the page drew', async (t) => {
  const { page, close } = await openPage(PAGE, resolveFrame(PAGE, { final: true, w: 320 }));
  try {
    if (!(await page.evaluate(() => window.hasWebGpu))) return t.skip('no WebGPU adapter on this machine');
    await page.seek(0);
    assert.deepEqual(pixelsAt(await page.screenshot(), [[0.5, 0.5]]), [[0, 204, 0]]);
  } finally { await close(); }
});
