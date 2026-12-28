#!/usr/bin/env node
// usage: node engine/scripts/chrome-boxes.mjs <vawe-repo> <page.html> <seconds> <WxH> <out.json>
// Opens and seeks the page as `bin/vawe frame --at` does (the vawe harness, its pinned Chrome), then writes what
// scripts/box-dump.js measures there. `vawe-engine verify --boxes` runs it once per page, size and time and caches it.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [repo, pagePath, at, size, out, dumpFile] = process.argv.slice(2);
if (!out) {
  console.error('usage: node engine/scripts/chrome-boxes.mjs <vawe-repo> <page.html> <seconds> <WxH> <out.json> [box-dump.js]');
  process.exit(2);
}
const harness = (rel) => import(pathToFileURL(path.join(repo, 'harness', rel)).href);
const { openPage, seekAll, resolveFrame, settle, readPageMeta } = await harness('media/render-page.mjs');
const { clampToLastFrame } = await harness('media/see-views.mjs');
const { resolveDuration } = await harness('media/page-duration.mjs');
const dump = fs.readFileSync(dumpFile || path.join(path.dirname(new URL(import.meta.url).pathname), 'box-dump.js'), 'utf8');

const page = path.resolve(pagePath);
const dur = await resolveDuration(page);
const fps = Number(readPageMeta(page, 'fps')) || 30;
const t = dur > 0 ? clampToLastFrame(Number(at), dur, fps).t : 0;
const [w] = size.split('x').map(Number);
const opened = await openPage(page, resolveFrame(page, { final: true, w }), { warm: true, final: true });
try {
  if (!opened.reused) {
    await opened.page.goto(opened.url, { waitUntil: 'load' });
    await settle(opened.page);
    await opened.markWarm?.();
  }
  await seekAll(opened.page, t * 1000);
  const boxes = await opened.page.evaluate(`(${dump})()`);
  fs.writeFileSync(`${out}.part`, JSON.stringify(boxes));
  fs.renameSync(`${out}.part`, out);
} finally {
  await opened.close();
}
