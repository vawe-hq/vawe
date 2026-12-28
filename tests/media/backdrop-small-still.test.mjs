// A picture under full size of a page with a backdrop-filter: Chrome's software compositor mirrors the blurred part, so
// the capture composites on the GPU there. Launches Chrome.
//   node --test tests/media/backdrop-small-still.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { needsGpuCompositing, openPage, resolveFrame, seekAll } from '../../harness/media/render-page.mjs';

const PAGE = 'tests/fixtures/pages/backdrop-half.html';

test('only a backdrop-filter page under full size leaves software compositing', () => {
  assert.equal(needsGpuCompositing(PAGE, 0.5), true);
  assert.equal(needsGpuCompositing(PAGE, 1), false);
  assert.equal(needsGpuCompositing('tests/fixtures/pages/seek-canvas.html', 0.5), false);
});

for (const w of [960, 1280]) {
  test(`a still ${w} px wide keeps the red bar on its own side of the glass`, async () => {
    const opened = await openPage(PAGE, resolveFrame(PAGE, { final: true, w }), { final: true });
    try {
      await opened.page.goto(opened.url, { waitUntil: 'load' });
      await seekAll(opened.page, 0);
      const shot = await opened.page.screenshot({ encoding: 'base64' });
      const row = await opened.page.evaluate(async (b64) => {
        const img = new Image();
        img.src = `data:image/png;base64,${b64}`;
        await img.decode();
        const c = new OffscreenCanvas(img.width, img.height).getContext('2d');
        c.drawImage(img, 0, 0);
        return [0.1, 0.4, 0.6, 0.9].map((x) => c.getImageData(Math.round(img.width * x), img.height >> 1, 1, 1).data[1] > 128);
      }, shot);
      assert.deepEqual(row, [false, true, true, true]);
    } finally { await opened.close(); }
  });
}
