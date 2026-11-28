#!/usr/bin/env node
// `vawe check idea <page.html>`: mark each part of the chosen idea in the page with data-idea="<name>" (two or three marks).
// It prints when each mark is on screen and the seconds where they share a frame. Advice only; exit 0.
import fs from 'node:fs';
import { openPage, seekAll, resolveFrame, settle } from './render-page.mjs';
import { ideaOverlap, ideaLines } from '../lib/idea-markers.mjs';

const page = process.argv[2];
if (!page || page.startsWith('--')) { console.error('usage: node harness/media/idea-markers.mjs <page.html>'); process.exit(2); }
const html = fs.readFileSync(page, 'utf8');
const duration = Number(/<meta name="duration" content="([\d.]+)"/.exec(html)?.[1] ?? 0);
const names = [...new Set([...html.matchAll(/data-idea="([\w-]+)"/g)].map((m) => m[1]))];
if (!names.length) { console.log('~ no data-idea marks: put data-idea="<name>" on the 2 or 3 elements the chosen idea needs (guides/PITCH.md)'); process.exit(0); }
if (!duration) { console.error('vawe check idea: the page has no duration meta'); process.exit(2); }

const STEP = 0.25;
const opened = await openPage(page, resolveFrame(page));
const tab = opened.page;
await tab.goto(opened.url, { waitUntil: 'load' });
await settle(tab);
const samples = [];
try {
  for (let t = 0; t <= duration; t += STEP) {
    await seekAll(tab, t * 1000);
    const visible = await tab.evaluate(() => [...document.querySelectorAll('[data-idea]')].filter((el) => {
      let o = 1;
      for (let n = el; n; n = n.parentElement) { const cs = getComputedStyle(n); if (cs.visibility === 'hidden' || cs.display === 'none') return false; o *= Number(cs.opacity); }
      const r = el.getBoundingClientRect();
      return o > 0.15 && r.width > 4 && r.height > 4 && r.right > 0 && r.bottom > 0 && r.left < innerWidth && r.top < innerHeight;
    }).map((el) => el.dataset.idea));
    samples.push({ t, visible });
  }
} finally { await opened.close?.(); }
console.log(ideaLines(ideaOverlap(samples, STEP), names).join('\n'));
