// canvasCoversFrame: a full-frame canvas under the copy is a ground, not the picture.
//   node --test tests/media/canvas-film.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { withHtml } from '../fixtures/open-html.mjs';
import { canvasCoversFrame, canvasFilmAt, CANVAS_SHARE } from '../../harness/lib/canvas-film.mjs';

const SIZE = { width: 800, height: 450 };
const css = 'html,body{margin:0}canvas{position:absolute;inset:0;width:100%;height:100%}h1{position:absolute;left:40px;top:40px;margin:0;font:700 48px sans-serif}';
const onPage = (body, fn) => withHtml(`<!doctype html><style>${css}</style>${body}`, fn, SIZE);
const covers = (body) => onPage(body, (page) => page.evaluate(canvasCoversFrame, CANVAS_SHARE));

test('a ground canvas behind visible text is background: the DOM checks still run', async () => {
  assert.equal(await covers('<canvas></canvas><h1 style="z-index:1">Zero fees</h1>'), false);
  assert.equal(await covers('<canvas style="z-index:-1"></canvas><h1>Zero fees</h1>'), false);
});

test('pointer-events: none on the ground or the text does not hide the paint order', async () => {
  assert.equal(await covers('<canvas style="pointer-events:none"></canvas><h1 style="z-index:1">Zero fees</h1>'), false);
  assert.equal(await covers('<canvas></canvas><h1 style="z-index:1;pointer-events:none">Zero fees</h1>'), false);
  await onPage('<canvas></canvas><h1 style="z-index:1;pointer-events:none">Zero fees</h1>', async (page) => {
    await page.evaluate(canvasCoversFrame, CANVAS_SHARE);
    assert.equal(await page.evaluate(() => document.querySelector('h1').style.pointerEvents), 'none', 'the probe restores the style');
  });
});

test('a canvas that is the picture still skips the DOM checks', async () => {
  assert.equal(await covers('<canvas></canvas>'), true);
  assert.equal(await covers('<h1>Zero fees</h1><canvas></canvas>'), true);
  assert.equal(await covers('<canvas></canvas><h1 style="opacity:0;z-index:1">Zero fees</h1>'), true);
});

test('a small HUD label or aria-hidden or data-chrome text does not make a picture canvas a ground', async () => {
  assert.equal(await covers('<canvas></canvas><b style="position:absolute;z-index:1;right:8px;top:8px;font:10px sans-serif">LIVE</b>'), true);
  assert.equal(await covers('<canvas></canvas><h1 aria-hidden="true" style="z-index:1">Zero fees</h1>'), true);
  assert.equal(await covers('<canvas></canvas><h1 data-chrome style="z-index:1">Zero fees</h1>'), true);
});

test('canvasFilmAt: copy that fades in over a ground canvas is found at the seek where it shows', async () => {
  const body = `<canvas></canvas><h1 style="z-index:1;opacity:0">Zero fees</h1><script>window.show=(t)=>{document.querySelector('h1').style.opacity=t>=0.5?'1':'0'}</script>`;
  await onPage(body, async (page) => {
    const seek = (ms) => page.evaluate((t) => window.show(t / 1000), ms);
    assert.equal(await canvasFilmAt(page, [0], seek), true, 'at 0 s the copy is still invisible');
    assert.equal(await canvasFilmAt(page, [0, 0.5, 1], seek), false);
  });
});
