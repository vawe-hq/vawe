// Writes an artboard sheet (harness/lib/artboard.mjs) as an html page and as a PNG of that page.
import fs from 'node:fs';
import path from 'node:path';
import { REPO_ROOT } from '../lib/repo-server.mjs';
import { shootHtml } from '../lib/sheet-shot.mjs';
import { artboardHtml, artboardLayout } from '../lib/artboard.mjs';

const FONT = path.join(REPO_ROOT, 'assets', 'fonts', 'Inter.woff2');

/**
 * `items` are [{ left, right, png, fullPng? }]. Writes the page to `htmlPath` (image paths relative to it) and its screenshot to `png`;
 * returns the layout. `cols` overrides the columns rule.
 */
export async function writeArtboardSheet({ title, aspect, items, htmlPath, png, cols }) {
  const layout = artboardLayout({ count: items.length, aspect, ...(cols ? { cols } : {}) });
  const dir = path.dirname(htmlPath);
  const rel = (f) => path.relative(fs.realpathSync(dir), fs.realpathSync(f));
  const html = artboardHtml({ title, aspect, layout, fontHref: rel(FONT),
    items: items.map((it) => ({ left: it.left, right: it.right, src: rel(it.png), full: it.fullPng ? rel(it.fullPng) : undefined })) });
  fs.writeFileSync(htmlPath, html);
  await shootHtml(htmlPath, png, { width: layout.width, height: layout.height, files: [FONT, ...items.map((it) => it.png)] });
  return layout;
}
