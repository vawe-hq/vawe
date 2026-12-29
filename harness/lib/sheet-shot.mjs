// Pictures of html that is no film: a contact sheet or a graph, drawn by the engine at its own pixel size.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { EnginePage } from './engine-page.mjs';

function commonFolder(files) {
  const real = files.map((f) => fs.realpathSync(f));
  let dir = path.dirname(real[0]);
  while (!real.every((f) => f.startsWith(dir === path.sep ? dir : dir + path.sep))) dir = path.dirname(dir);
  return dir;
}

/** Writes `htmlPath` as a PNG of `width`x`height`. `files` are the pictures and fonts it links, so the engine may read them. */
export async function shootHtml(htmlPath, png, { width, height, files = [] }) {
  const page = await EnginePage.open(htmlPath, { width, height, duration: 1, root: commonFolder([htmlPath, ...files]) });
  try { await page.screenshot({ path: png }); } finally { await page.close(); }
}

/** Writes an SVG string as a PNG of the size its root element names. */
export async function shootSvg(svg, png) {
  const [width, height] = ['width', 'height'].map((side) => Math.ceil(Number(new RegExp(`^<svg[^>]*\\s${side}="([\\d.]+)"`).exec(svg)[1])));
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-svg-'));
  const html = path.join(dir, 'graph.html');
  try {
    fs.writeFileSync(html, `<!doctype html><meta charset="utf-8"><body style="margin:0">${svg}</body>`);
    await shootHtml(html, png, { width, height });
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}
