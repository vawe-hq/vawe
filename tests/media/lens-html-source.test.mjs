// htmlSource leaves out what has no box, so a film that stacks its shots pays only for the one on screen.
// Needs Chrome.   node --test tests/media/lens-html-source.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { gotoLoaded, openPage, resolveFrame } from '../../harness/media/render-page.mjs';

const PAGE = 'tests/fixtures/pages/lens-html-changing.html';
const SCREEN = `
  <p>shown</p>
  <section style="display:none"><p>hidden shot</p></section>
  <p style="visibility:hidden">keeps its space</p>
  <div style="display:none"><svg><defs><linearGradient id="ink"></linearGradient></defs></svg></div>
  <svg><g style="display:none"><text>hidden in svg</text></g></svg>`;

const drawnSvg = (html) => {
  const { set } = Object.getOwnPropertyDescriptor(HTMLImageElement.prototype, 'src');
  let drawn = '';
  Object.defineProperty(HTMLImageElement.prototype, 'src', { configurable: true, set(v) { drawn = decodeURIComponent(v); set.call(this, v); } });
  const screen = document.createElement('div');
  screen.style.cssText = 'width:200px;height:100px';
  screen.innerHTML = html;
  document.body.append(screen);
  const gl = { texImage2D() {}, generateMipmap() {} };
  return import('/core/surfaces/lens-source.js').then(({ htmlSource }) => htmlSource(screen).upload(gl)).then(() => drawn);
};

test('htmlSource leaves out hidden HTML and keeps hidden SVG definitions', async () => {
  const opened = await openPage(PAGE, resolveFrame(PAGE), { final: false });
  try {
    await gotoLoaded(opened.page, opened.url, PAGE);
    const svg = await opened.page.evaluate(drawnSvg, SCREEN);
    assert.match(svg, />shown</);
    assert.match(svg, />keeps its space</);
    assert.match(svg, /id="ink"/);
    assert.match(svg, />hidden in svg</);
    assert.doesNotMatch(svg, /hidden shot/);
  } finally { await opened.close(); }
});
