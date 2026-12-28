#!/usr/bin/env node
// Places the letter H at every font size from 8 to 200 px, in sans-serif, serif and monospace, with
// line-height normal and 1.3, two lines per sample, renders the pages with the engine and with Chrome
// and reports how many sizes put both baselines on the same pixel as Chrome.
//
//   node engine/scripts/text-sizes.mjs [--engine <bin>] [--vawe <checkout>] [--list]
//
// Pages go to tests/text-sizes/pages, Chrome refs are cached by page hash in tests/text-sizes/refs.
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dir = path.join(repo, 'tests', 'text-sizes');
const pagesDir = path.join(dir, 'pages');
const refsDir = path.join(dir, 'refs');
const outDir = path.join(dir, 'out');
const W = 1920;
const H = 1080;
const FAMILIES = ['sans-serif', 'serif', 'monospace'];
const LINE_HEIGHTS = ['normal', '1.3'];

const { values: opt } = parseArgs({
  options: {
    engine: { type: 'string', default: process.env.VAWE_ENGINE || path.join(repo, 'target', 'release', 'vawe-engine') },
    vawe: { type: 'string', default: path.join(repo, '..') },
    list: { type: 'boolean', default: false },
  },
});

function pack(sizes) {
  const pages = [];
  let page = [];
  let x = 4;
  let y = 4;
  let row = 0;
  for (const s of sizes) {
    const w = Math.ceil(0.8 * s) + 8;
    const h = Math.ceil(2.7 * s) + 6;
    if (x + w > W - 4) { x = 4; y += row; row = 0; }
    if (y + h > H - 4) { pages.push(page); page = []; x = 4; y = 4; row = 0; }
    page.push({ s, x, y, w, h });
    x += w;
    row = Math.max(row, h);
  }
  if (page.length) pages.push(page);
  return pages;
}

function html(family, lh, samples) {
  const divs = samples.map((p) => `<div style="left:${p.x}px;top:${p.y}px;font-size:${p.s}px">H<br>H</div>`).join('\n');
  return `<!doctype html>
<html data-aspect="16:9">
<head>
<meta charset="utf-8">
<meta name="duration" content="1">
<meta name="aspect" content="16:9">
<style>
html,body{margin:0;width:${W}px;height:${H}px;background:#fff}
div{position:absolute;font-family:${family};line-height:${lh};color:#000}
</style>
</head>
<body>
${divs}
</body>
</html>
`;
}

function readPng(file) {
  const buf = fs.readFileSync(file);
  let pos = 8;
  const idat = [];
  let w = 0;
  let h = 0;
  let ctype = 0;
  while (pos < buf.length) {
    const len = buf.readUInt32BE(pos);
    const type = buf.toString('latin1', pos + 4, pos + 8);
    const data = buf.subarray(pos + 8, pos + 8 + len);
    if (type === 'IHDR') { w = data.readUInt32BE(0); h = data.readUInt32BE(4); ctype = data[9]; if (data[8] !== 8 || data[12] !== 0) throw new Error(`${file}: unsupported png`); }
    if (type === 'IDAT') idat.push(data);
    pos += 12 + len;
  }
  const ch = { 0: 1, 2: 3, 4: 2, 6: 4 }[ctype];
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = w * ch;
  const px = Buffer.alloc(h * stride);
  for (let yy = 0; yy < h; yy++) {
    const f = raw[yy * (stride + 1)];
    for (let i = 0; i < stride; i++) {
      const a = i >= ch ? px[yy * stride + i - ch] : 0;
      const b = yy > 0 ? px[(yy - 1) * stride + i] : 0;
      const c = i >= ch && yy > 0 ? px[(yy - 1) * stride + i - ch] : 0;
      const p = a + b - c;
      const paeth = Math.abs(p - a) <= Math.abs(p - b) && Math.abs(p - a) <= Math.abs(p - c) ? a : Math.abs(p - b) <= Math.abs(p - c) ? b : c;
      px[yy * stride + i] = (raw[yy * (stride + 1) + 1 + i] + [0, a, b, (a + b) >> 1, paeth][f]) & 255;
    }
  }
  const dark = (xx, yy) => { const o = yy * stride + xx * ch; return ch >= 3 ? (765 - px[o] - px[o + 1] - px[o + 2]) / 765 : (255 - px[o]) / 255; };
  return { w, h, dark };
}

// The bottom edges of the inked row runs inside a sample, to a fraction of a pixel.
function bottoms(img, p) {
  const rows = [];
  for (let yy = p.y; yy < Math.min(p.y + p.h, img.h); yy++) {
    let m = 0;
    for (let xx = p.x; xx < Math.min(p.x + p.w, img.w); xx++) m = Math.max(m, img.dark(xx, yy));
    rows.push(m);
  }
  const edges = [];
  for (let i = 0; i < rows.length; i++) {
    if (rows[i] > 0.1 && !(rows[i + 1] > 0.1)) edges.push(p.y + i + Math.min(1, rows[i]));
  }
  return edges;
}

fs.mkdirSync(pagesDir, { recursive: true });
fs.mkdirSync(refsDir, { recursive: true });
fs.mkdirSync(outDir, { recursive: true });
const sizes = Array.from({ length: 193 }, (_, i) => i + 8);
const sets = [];
for (const family of FAMILIES) {
  for (const lh of LINE_HEIGHTS) {
    pack(sizes).forEach((samples, i) => {
      const name = `${family}-lh-${lh}-${i + 1}`;
      const file = path.join(pagesDir, `${name}.html`);
      fs.writeFileSync(file, html(family, lh, samples));
      const hash = crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex').slice(0, 16);
      sets.push({ family, lh, name, file, ref: path.join(refsDir, `${hash}.png`), samples });
    });
  }
}
if (opt.list) { for (const s of sets) console.log(s.name, s.samples.length); process.exit(0); }

for (const set of sets.filter((s) => !fs.existsSync(s.ref))) {
  if (!opt.vawe) throw new Error(`no Chrome ref for ${set.name}: pass --vawe or set VAWE_REPO`);
  console.log(`chrome ref ${set.name}`);
  execFileSync('bin/vawe', ['frame', set.file, '--at', '0', '--out', set.ref], { cwd: opt.vawe, stdio: 'ignore' });
}

const tally = new Map();
const off = [];
for (const set of sets) {
  const got = path.join(outDir, `${set.name}.png`);
  execFileSync(opt.engine, ['still', set.file, '--t', '0', '--out', got, '--size', `${W}x${H}`], { stdio: 'ignore' });
  const [ref, eng] = [readPng(set.ref), readPng(got)];
  const key = `${set.family} lh ${set.lh}`;
  const t = tally.get(key) || { n: 0, first: 0, both: 0 };
  for (const p of set.samples) {
    const [a, b] = [bottoms(ref, p), bottoms(eng, p)];
    const ok = a.length === 2 && b.length === 2 && a.map((v, i) => Math.abs(v - b[i]) < 0.5);
    t.n++;
    if (ok && ok[0]) t.first++;
    if (ok && ok[0] && ok[1]) t.both++;
    else off.push(`${key} ${p.s}px chrome ${a.map((v) => (v - p.y).toFixed(2)).join('/')} engine ${b.map((v) => (v - p.y).toFixed(2)).join('/')}`);
  }
  tally.set(key, t);
}
for (const [key, t] of tally) console.log(`${key}: ${t.both}/${t.n} sizes match on both lines, ${t.first}/${t.n} on the first baseline`);
fs.writeFileSync(path.join(dir, 'off.txt'), `${off.join('\n')}\n`);
console.log(`sizes off: tests/text-sizes/off.txt (${off.length})`);
