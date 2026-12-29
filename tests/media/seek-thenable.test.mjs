// window.seek and onFrame hooks may return anything: only a native Promise is awaited, so an arrow function that
// returns a GSAP-like timeline (a then() that never settles) cannot hang a render.
//   node --test tests/media/seek-thenable.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { withHtml } from '../fixtures/open-html.mjs';

const fixture = fs.readFileSync(new URL('../fixtures/pages/seek-returns-thenable.html', import.meta.url), 'utf8');
const asyncPage = `<!doctype html><div id="box"></div><script>
window.seek = async (t) => { await document.fonts.ready; document.getElementById('box').dataset.t = String(t); };
</script>`;

test('a seek that returns a never-settling thenable does not hang', async () => {
  await withHtml(fixture, async (page) => {
    const outcome = await Promise.race([
      page.seek(0.25).then(() => 'done'),
      new Promise((resolve) => setTimeout(() => resolve('hung'), 5000)),
    ]);
    assert.equal(outcome, 'done');
    assert.equal(await page.evaluate(() => document.getElementById('box').style.opacity), '0.75');
    assert.equal(await page.evaluate(() => document.getElementById('box').dataset.hook), '0.25');
  });
});

test('an async seek is still awaited', async () => {
  await withHtml(asyncPage, async (page) => {
    await page.seek(0.5);
    assert.equal(await page.evaluate(() => document.getElementById('box').dataset.t), '0.5');
  });
});
