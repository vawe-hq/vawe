// A frame hook that first puts text in a web font measures the fallback in Chrome, because the face starts loading
// only then: the seek runs the hook again once the face is in, so the first frame matches every later one. Launches Chrome.
//   node --test tests/media/seek-late-font.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import puppeteer from 'puppeteer';
import { serveRepo, REPO_ROOT, pageArgs } from '../../harness/lib/render-harness.mjs';
import { seekTo, installPageFrame, awaitFonts } from '../../core/engine/page-seek.js';

const FONT_DELAY_MS = 300;

test('the first seek measures a frame hook text in its web font, not the fallback', async () => {
  const server = await serveRepo({ root: REPO_ROOT });
  const browser = await puppeteer.launch({ headless: true, args: pageArgs(true) });
  try {
    const page = await browser.newPage();
    await page.setRequestInterception(true);
    page.on('request', (req) => (req.url().endsWith('/Anybody.woff2') ? setTimeout(() => req.continue(), FONT_DELAY_MS) : req.continue()));
    await page.evaluateOnNewDocument(`window.__pageSeek = ${seekTo}; window.__pageFonts = ${awaitFonts}; (${installPageFrame})(${JSON.stringify({ aspect: '16:9', width: 1920, height: 1080 })});`);
    await page.goto(`http://127.0.0.1:${server.port}/tests/fixtures/pages/font-late-hook.html`, { waitUntil: 'load' });
    await page.waitForFunction(() => (window.__vaweFrameHooks || []).length > 0);
    const width = () => page.evaluate(() => document.getElementById('word').dataset.width);
    await page.evaluate(() => window.__pageSeek(0));
    const first = await width();
    assert.equal(await page.evaluate(() => document.fonts.check('800 120px Anybody')), true, 'the face loaded during the seek');
    await page.evaluate(() => window.__pageSeek(0));
    assert.equal(first, await width());
  } finally {
    await browser.close();
    server.close();
  }
});
