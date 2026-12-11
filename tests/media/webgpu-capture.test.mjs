// A final capture composites in software, which presents no WebGPU canvas: a page that draws with WebGPU is
// captured with GPU compositing instead, so its frame is not blank. Launches Chrome.
//   node --test tests/media/webgpu-capture.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { openPage, resolveFrame, seekAll, settle, usesWebGpu } from '../../harness/media/render-page.mjs';

const PAGE = 'tests/fixtures/pages/webgpu-clear.html';

test('usesWebGpu finds navigator.gpu and ignores a plain canvas page', () => {
  assert.equal(usesWebGpu(PAGE), true);
  assert.equal(usesWebGpu('tests/fixtures/pages/seek-canvas.html'), false);
});

test('a final frame of a WebGPU page shows what the page drew', async (t) => {
  const opened = await openPage(PAGE, resolveFrame(PAGE, { final: true, w: 320 }), { final: true });
  try {
    await opened.page.goto(opened.url, { waitUntil: 'load' });
    await settle(opened.page);
    if (!(await opened.page.evaluate(() => window.hasWebGpu))) return t.skip('this Chrome has no WebGPU adapter');
    await seekAll(opened.page, 0);
    const shot = await opened.page.screenshot({ encoding: 'base64' });
    const centre = await opened.page.evaluate(async (b64) => {
      const img = new Image();
      img.src = `data:image/png;base64,${b64}`;
      await img.decode();
      const c = new OffscreenCanvas(img.width, img.height).getContext('2d');
      c.drawImage(img, 0, 0);
      return [...c.getImageData(img.width >> 1, img.height >> 1, 1, 1).data.slice(0, 3)];
    }, shot);
    assert.deepEqual(centre, [0, 204, 0]);
  } finally { await opened.close(); }
});
