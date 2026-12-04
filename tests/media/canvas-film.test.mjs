// canvasCoversFrame: a full-frame canvas under the copy is a ground, not the picture. Needs Chrome.
//   node --test tests/media/canvas-film.test.mjs
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { launchPage } from '../../harness/lib/render-harness.mjs';
import { canvasCoversFrame, CANVAS_SHARE } from '../../harness/lib/canvas-film.mjs';

let session;
before(async () => { session = await launchPage({ width: 800, height: 450 }); });
after(async () => { await session?.close(); });

const covers = async (body) => {
  await session.page.setContent(`<style>html,body{margin:0}canvas{position:absolute;inset:0;width:100%;height:100%}h1{position:absolute;left:40px;top:40px;margin:0}</style>${body}`);
  return session.page.evaluate(canvasCoversFrame, CANVAS_SHARE);
};

test('a ground canvas behind visible text is background: the DOM checks still run', async () => {
  assert.equal(await covers('<canvas></canvas><h1>Zero fees</h1>'), false);
  assert.equal(await covers('<canvas style="z-index:-1"></canvas><h1>Zero fees</h1>'), false);
});

test('a canvas that is the picture still skips the DOM checks', async () => {
  assert.equal(await covers('<canvas></canvas>'), true);
  assert.equal(await covers('<h1>Zero fees</h1><canvas></canvas>'), true);
  assert.equal(await covers('<h1 style="opacity:0">Zero fees</h1><canvas></canvas>'), true);
});
