// A frame is a pure function of t: seeking past the end of a fill:none animation and back must show the
// same styles as a fresh page seeked once.
//   node --test tests/media/seek-fill-none.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { withHtml } from '../fixtures/open-html.mjs';

const html = `<!doctype html><html><head><style>
@keyframes css-hide { from { opacity: 0.2 } to { opacity: 0.2 } }
#css { animation: css-hide 1s linear; }
</style></head><body>
<div id="css">css</div><div id="waapi">waapi</div>
<script>
document.getElementById('waapi').animate([{ opacity: 0.3 }, { opacity: 0.3 }], { duration: 1000, fill: 'none' });
</script></body></html>`;

const opacities = (page) => page.evaluate(() => ['css', 'waapi'].map((id) => getComputedStyle(document.getElementById(id)).opacity));

test('seeking back into a finished fill:none animation applies it again', async () => {
  await withHtml(html, async (page) => {
    await page.seek(0.25);
    assert.deepEqual(await opacities(page), ['0.2', '0.3']);
    await page.seek(5);
    assert.deepEqual(await opacities(page), ['1', '1']);
    await page.seek(0.25);
    assert.deepEqual(await opacities(page), ['0.2', '0.3']);
  });
  await withHtml(html, async (page) => {
    await page.seek(5);
    await page.seek(0.25);
    assert.deepEqual(await opacities(page), ['0.2', '0.3']);
  });
});

test('an animation the page cancelled or removed stays gone on later seeks', async () => {
  await withHtml(html, async (page) => {
    await page.seek(0.25);
    assert.deepEqual(await opacities(page), ['0.2', '0.3']);

    await page.evaluate(() => {
      for (const id of ['css', 'waapi']) for (const a of document.getElementById(id).getAnimations()) a.cancel();
    });
    await page.seek(0.25);
    assert.deepEqual(await opacities(page), ['1', '1']);

    await page.evaluate(() => document.getElementById('css').remove());
    await page.seek(0.5);
    assert.equal(await page.evaluate(() => document.getAnimations().length), 0);
  });
});
