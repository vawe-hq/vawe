// A layout seek tells window.seek and the page's frame hooks that no pixels are read: vawe.layoutSeek is true inside a hook and false after,
// and a full seek leaves it false.
//   node --test tests/media/seek-layout.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { withHtml } from '../fixtures/open-html.mjs';

const html = `<!doctype html><script>
window.seen = [];
window.seek = () => { seen.push('seek:' + vawe.layoutSeek); };
vawe.onFrame(() => { seen.push(vawe.layoutSeek); });
</script>`;

test('window.seek and hooks see layoutSeek only during a layout seek', async () => {
  await withHtml(html, async (page) => {
    await page.evaluate(() => { window.seen.length = 0; });
    await page.seek(0.1);
    await page.seek(0.2, { layout: true });
    await page.seek(0.3);
    assert.deepEqual(await page.evaluate(() => window.seen), ['seek:false', false, 'seek:true', true, 'seek:false', false]);
    assert.equal(await page.evaluate(() => vawe.layoutSeek), false);
  });
});
