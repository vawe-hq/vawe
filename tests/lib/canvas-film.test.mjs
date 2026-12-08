// tests/lib/canvas-film.test.mjs: a canvas that is only the ground (aria-hidden or data-chrome) does not make the film a canvas film.
//   node --test tests/lib/canvas-film.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { canvasCoversFrame, CANVAS_SHARE } from '../../harness/lib/canvas-film.mjs';

const canvas = ({ ground = false, hidden = false, w = 1920, h = 1080 } = {}) => ({
  getBoundingClientRect: () => ({ left: 0, top: 0, right: w, bottom: h }),
  closest: (sel) => (ground && /aria-hidden|data-chrome/.test(sel) ? {} : null),
  hidden,
});

function covers(canvases) {
  const saved = Object.fromEntries(['document', 'innerWidth', 'innerHeight', 'getComputedStyle'].map((k) => [k, globalThis[k]]));
  Object.assign(globalThis, {
    document: { querySelectorAll: () => canvases, body: { querySelectorAll: () => [] }, elementsFromPoint: () => [] }, innerWidth: 1920, innerHeight: 1080,
    getComputedStyle: (c) => ({ visibility: c.hidden ? 'hidden' : 'visible' }),
  });
  try { return canvasCoversFrame(CANVAS_SHARE); } finally { Object.assign(globalThis, saved); }
}

test('canvasCoversFrame: a picture canvas covering the frame counts; a hidden one, a small one and a ground one do not', () => {
  assert.equal(covers([canvas()]), true);
  assert.equal(covers([canvas({ hidden: true })]), false);
  assert.equal(covers([canvas({ w: 400, h: 300 })]), false);
  assert.equal(covers([canvas({ ground: true })]), false, 'a full-frame canvas under aria-hidden is the ground, with the copy in the DOM over it');
  assert.equal(covers([canvas({ ground: true }), canvas({ w: 1920, h: 1080 })]), true, 'a picture canvas beside a ground canvas still counts');
});
