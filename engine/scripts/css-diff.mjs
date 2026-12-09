#!/usr/bin/env node
// Renders every page in tests/css/pages with the engine and with Chrome (through `bin/vawe frame`),
// compares them with SSIM and writes tests/css/report.md, results.json and a side-by-side PNG per failure.
//
//   node scripts/css-diff.mjs [--engine <bin>] [--vawe <checkout>] [--filter <substr>] [--threshold 0.98]
//                             [--jobs 2] [--no-refs] [--max-load 40]
//
// Chrome refs are cached by page hash in tests/css/refs/<hash>.png and listed in refs/manifest.json.
// A page without a ref is skipped with --no-refs, otherwise it is rendered once (one batch, one at a time).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import crypto from 'node:crypto';
import { execFile } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const cssDir = path.join(repo, 'tests', 'css');
const pagesDir = path.join(cssDir, 'pages');
const refsDir = path.join(cssDir, 'refs');
const outDir = path.join(cssDir, 'out');
const diffDir = path.join(cssDir, 'diffs');
const W = 320;
const H = 180;
const FULL_W = 1920; // vawe pages lay out at 1920x1080; the 320x180 page sits in the top-left corner and both renders are cropped to it
const FULL_H = 1080;

const { values: opt } = parseArgs({
  options: {
    engine: { type: 'string', default: process.env.VAWE_ENGINE || path.join(repo, 'target', 'release', 'vawe-engine') },
    vawe: { type: 'string', default: process.env.VAWE_REPO || '~/Developer/code/shortwave/.claude/worktrees/vawe-photo-editing-a193e4' },
    filter: { type: 'string', default: '' },
    threshold: { type: 'string', default: '0.98' },
    jobs: { type: 'string', default: '2' },
    'max-load': { type: 'string', default: '40' },
    'no-refs': { type: 'boolean', default: false },
    help: { type: 'boolean', short: 'h', default: false },
  },
});
if (opt.help) {
  console.log(fs.readFileSync(fileURLToPath(import.meta.url), 'utf8').split('\n').slice(1, 9).map((l) => l.replace(/^\/\/ ?/, '')).join('\n'));
  process.exit(0);
}
const threshold = Number(opt.threshold);

const run = (cmd, args, o = {}) => new Promise((resolve) => {
  execFile(cmd, args, { maxBuffer: 1 << 24, timeout: 180000, ...o }, (err, stdout, stderr) => {
    resolve({ code: err ? (typeof err.code === 'number' ? err.code : 1) : 0, stdout, stderr, killed: !!err?.killed });
  });
});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const firstLine = (s) => (s.split('\n').map((l) => l.trim()).find((l) => /error|fix:|panic|unsupported/i.test(l)) || s.trim().split('\n')[0] || '').slice(0, 120);

function readChunks(buf) {
  if (buf.readUInt32BE(0) !== 0x89504e47) throw new Error('not a png');
  const info = { idat: [], plte: null };
  for (let pos = 8; pos < buf.length;) {
    const len = buf.readUInt32BE(pos);
    const type = buf.toString('latin1', pos + 4, pos + 8);
    const data = buf.subarray(pos + 8, pos + 8 + len);
    if (type === 'IHDR') {
      if (data[12] !== 0) throw new Error('interlaced png');
      Object.assign(info, { w: data.readUInt32BE(0), h: data.readUInt32BE(4), depth: data[8], ctype: data[9] });
    } else if (type === 'PLTE') info.plte = data;
    else if (type === 'IDAT') info.idat.push(data);
    pos += 12 + len;
  }
  if (info.depth !== 8) throw new Error(`png depth ${info.depth}`);
  return info;
}

function paeth(a, b, c) {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

function unfilter(raw, h, stride, ch) {
  const px = Buffer.alloc(h * stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)];
    for (let x = 0; x < stride; x++) {
      const a = x >= ch ? px[y * stride + x - ch] : 0;
      const b = y > 0 ? px[(y - 1) * stride + x] : 0;
      const c = x >= ch && y > 0 ? px[(y - 1) * stride + x - ch] : 0;
      const pred = [0, a, b, (a + b) >> 1, paeth(a, b, c)][f];
      px[y * stride + x] = (raw[y * (stride + 1) + 1 + x] + pred) & 255;
    }
  }
  return px;
}

function decodePng(buf) {
  const { w, h, ctype, plte, idat } = readChunks(buf);
  const ch = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[ctype];
  const px = unfilter(zlib.inflateSync(Buffer.concat(idat)), h, w * ch, ch);
  const rgb = Buffer.alloc(w * h * 3);
  for (let i = 0; i < w * h; i++) {
    const src = ctype === 3 ? [plte[px[i] * 3], plte[px[i] * 3 + 1], plte[px[i] * 3 + 2]] : ch >= 3 ? [px[i * ch], px[i * ch + 1], px[i * ch + 2]] : [px[i * ch], px[i * ch], px[i * ch]];
    rgb.set(src, i * 3);
  }
  return { w, h, rgb };
}

function crop(img, w, h) {
  const rgb = Buffer.alloc(w * h * 3);
  for (let y = 0; y < h; y++) img.rgb.copy(rgb, y * w * 3, y * img.w * 3, (y * img.w + w) * 3);
  return { w, h, rgb };
}

function encodePng(w, h, rgb) {
  const raw = Buffer.alloc(h * (w * 3 + 1));
  for (let y = 0; y < h; y++) rgb.copy(raw, y * (w * 3 + 1) + 1, y * w * 3, (y + 1) * w * 3);
  const chunk = (type, data) => {
    const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
    const td = Buffer.concat([Buffer.from(type, 'latin1'), data]);
    const crc = Buffer.alloc(4); crc.writeUInt32BE(zlib.crc32(td) >>> 0);
    return Buffer.concat([len, td, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 2;
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk('IHDR', ihdr), chunk('IDAT', zlib.deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

// mean SSIM over the R, G and B planes: 7x7 uniform windows at every position (integral images)
function ssim(a, b) {
  const win = 7;
  const C1 = (0.01 * 255) ** 2;
  const C2 = (0.03 * 255) ** 2;
  const w = a.w;
  const h = a.h;
  const n = win * win;
  let total = 0;
  for (let c = 0; c < 3; c++) {
    const S = (f) => {
      const t = new Float64Array((w + 1) * (h + 1));
      for (let y = 0; y < h; y++) {
        let row = 0;
        for (let x = 0; x < w; x++) {
          row += f(y * w + x);
          t[(y + 1) * (w + 1) + x + 1] = t[y * (w + 1) + x + 1] + row;
        }
      }
      return t;
    };
    const sx = S((i) => a.rgb[i * 3 + c]);
    const sy = S((i) => b.rgb[i * 3 + c]);
    const sxx = S((i) => a.rgb[i * 3 + c] ** 2);
    const syy = S((i) => b.rgb[i * 3 + c] ** 2);
    const sxy = S((i) => a.rgb[i * 3 + c] * b.rgb[i * 3 + c]);
    const box = (t, x, y) => t[(y + win) * (w + 1) + x + win] - t[y * (w + 1) + x + win] - t[(y + win) * (w + 1) + x] + t[y * (w + 1) + x];
    let sum = 0;
    let count = 0;
    for (let y = 0; y + win <= h; y++) {
      for (let x = 0; x + win <= w; x++) {
        const mx = box(sx, x, y) / n;
        const my = box(sy, x, y) / n;
        const vx = box(sxx, x, y) / n - mx * mx;
        const vy = box(syy, x, y) / n - my * my;
        const cxy = box(sxy, x, y) / n - mx * my;
        sum += ((2 * mx * my + C1) * (2 * cxy + C2)) / ((mx * mx + my * my + C1) * (vx + vy + C2));
        count++;
      }
    }
    total += sum / count;
  }
  return total / 3;
}

function sideBySide(a, b) {
  const out = Buffer.alloc(W * 3 * H * 3);
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      for (let c = 0; c < 3; c++) {
        const va = a.rgb[(y * W + x) * 3 + c];
        const vb = b.rgb[(y * W + x) * 3 + c];
        out[(y * W * 3 + x) * 3 + c] = va;
        out[(y * W * 3 + W + x) * 3 + c] = vb;
        out[(y * W * 3 + 2 * W + x) * 3 + c] = 255 - Math.min(255, Math.abs(va - vb) * 4);
      }
    }
  }
  return encodePng(W * 3, H, out);
}

async function waitForLoad() {
  const max = Number(opt['max-load']);
  const deadline = Date.now() + 30 * 60 * 1000;
  while (os.loadavg()[0] > max && Date.now() < deadline) {
    console.log(`load ${os.loadavg()[0].toFixed(0)} is above ${max}, waiting`);
    await sleep(30000);
  }
}

const index = JSON.parse(fs.readFileSync(path.join(pagesDir, 'index.json'), 'utf8')).filter((e) => e.name.includes(opt.filter));
for (const d of [refsDir, outDir, diffDir]) fs.mkdirSync(d, { recursive: true });
const manifestPath = path.join(refsDir, 'manifest.json');
const manifest = fs.existsSync(manifestPath) ? JSON.parse(fs.readFileSync(manifestPath, 'utf8')) : {};
const hashOf = (name) => crypto.createHash('sha256').update(fs.readFileSync(path.join(pagesDir, `${name}.html`))).digest('hex').slice(0, 16);
const refPath = (name) => path.join(refsDir, `${hashOf(name)}.png`);

const missing = index.filter((e) => !fs.existsSync(refPath(e.name)));
if (missing.length && !opt['no-refs']) {
  console.log(`rendering ${missing.length} Chrome refs with bin/vawe frame`);
  await waitForLoad();
  let n = 0;
  for (const e of missing) {
    const out = refPath(e.name);
    const full = path.join(outDir, `chrome-${e.name}.png`);
    const r = await run('bin/vawe', ['frame', path.join(pagesDir, `${e.name}.html`), '--at', '0', '--out', full], { cwd: opt.vawe });
    n++;
    if (r.code !== 0 || !fs.existsSync(full)) console.log(`ref failed ${e.name}: ${firstLine(r.stdout + r.stderr)}`);
    else {
      const c = crop(decodePng(fs.readFileSync(full)), W, H);
      fs.writeFileSync(out, encodePng(W, H, c.rgb));
      manifest[e.name] = path.basename(out);
    }
    fs.rmSync(full, { force: true });
    if (n % 25 === 0) { console.log(`refs ${n}/${missing.length}`); fs.writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 1)}\n`); }
  }
}
for (const e of index) if (fs.existsSync(refPath(e.name))) manifest[e.name] = path.basename(refPath(e.name));
fs.writeFileSync(manifestPath, `${JSON.stringify(Object.fromEntries(Object.entries(manifest).sort()), null, 1)}\n`);

// The engine loads fonts from the page folder only, so each page is rendered from a copy whose font sits beside it.
const stageDir = path.join(outDir, 'stage');
fs.mkdirSync(stageDir, { recursive: true });
fs.cpSync(path.join(cssDir, 'assets'), path.join(stageDir, 'assets'), { recursive: true });
function staged(name) {
  const out = path.join(stageDir, `${name}.html`);
  fs.writeFileSync(out, fs.readFileSync(path.join(pagesDir, `${name}.html`), 'utf8').replaceAll('../assets/', 'assets/'));
  return out;
}

const results = [];
async function one(e) {
  const row = { ...e, ssim: 0, status: 'fail', note: '' };
  if (!fs.existsSync(refPath(e.name))) { row.status = 'no-ref'; row.note = 'no Chrome ref'; return row; }
  const png = path.join(outDir, `${e.name}.png`);
  fs.rmSync(png, { force: true });
  const r = await run(opt.engine, ['still', staged(e.name), '--t', '0', '--out', png, '--size', `${FULL_W}x${FULL_H}`], { timeout: 60000 });
  if (r.code !== 0) row.note = `engine exit ${r.code}${r.killed ? ' (timeout)' : ''}: ${firstLine(r.stderr + r.stdout)}`;
  if (!fs.existsSync(png)) { row.status = 'error'; return row; }
  try {
    const ref = decodePng(fs.readFileSync(refPath(e.name)));
    const got = crop(decodePng(fs.readFileSync(png)), W, H);
    if (ref.w !== W || ref.h !== H || got.w !== W || got.h !== H) throw new Error(`size ref ${ref.w}x${ref.h} engine ${got.w}x${got.h}`);
    row.ssim = ssim(ref, got);
    row.status = row.ssim >= threshold ? 'pass' : 'fail';
    if (row.status === 'fail') fs.writeFileSync(path.join(diffDir, `${e.name}.png`), sideBySide(ref, got));
    else fs.rmSync(path.join(diffDir, `${e.name}.png`), { force: true });
  } catch (err) { row.status = 'error'; row.note = `${row.note} ${err.message}`.trim(); }
  return row;
}
const queue = [...index];
await Promise.all(Array.from({ length: Number(opt.jobs) }, async () => {
  for (let e = queue.shift(); e; e = queue.shift()) {
    results.push(await one(e));
    if (results.length % 50 === 0) console.log(`compared ${results.length}/${index.length}`);
  }
}));

results.sort((a, b) => a.ssim - b.ssim || a.name.localeCompare(b.name));
const cell = (s) => String(s).replace(/\|/g, '\\|').replace(/\n/g, ' ');
const count = (s) => results.filter((r) => r.status === s).length;
const byProp = new Map();
for (const r of results) {
  const p = byProp.get(r.prop) || { n: 0, bad: 0, worst: 1 };
  p.n++; if (r.status !== 'pass') p.bad++; p.worst = Math.min(p.worst, r.ssim);
  byProp.set(r.prop, p);
}
const engineRev = (await run('git', ['-C', repo, 'rev-parse', '--short', 'HEAD'])).stdout.trim();
const lines = [
  '# CSS diff report: vawe-engine against Chrome',
  '',
  `Pages ${results.length}, pass ${count('pass')}, fail ${count('fail')}, error ${count('error')}, no ref ${count('no-ref')}. SSIM threshold ${threshold} (mean of R, G, B, 7x7 windows), the 320x180 corner of a 1920x1080 render at t=0.`,
  `Engine binary \`${path.relative(repo, opt.engine) || opt.engine}\`, repo at ${engineRev}. Regenerate: \`node scripts/gen-css-pages.mjs && node scripts/css-diff.mjs\`.`,
  'Side-by-side (Chrome, engine, difference x4) for each failure: `tests/css/diffs/<page>.png` (not committed).',
  '',
  '## By property (worst first)',
  '',
  '| property | pages | not passing | worst SSIM |',
  '|---|---|---|---|',
  ...[...byProp].sort((a, b) => a[1].worst - b[1].worst || a[0].localeCompare(b[0])).map(([p, v]) => `| ${p} | ${v.n} | ${v.bad} | ${v.worst.toFixed(4)} |`),
  '',
  '## Every page (worst first)',
  '',
  '| # | property | kind | value | SSIM | status | note | page |',
  '|---|---|---|---|---|---|---|---|',
  ...results.map((r, i) => `| ${i + 1} | ${r.prop} | ${r.kind} | \`${cell(r.value)}\` | ${r.ssim.toFixed(4)} | ${r.status} | ${cell(r.note)} | ${r.name} |`),
  '',
];
fs.writeFileSync(path.join(cssDir, 'report.md'), lines.join('\n'));
fs.writeFileSync(path.join(cssDir, 'results.json'), `${JSON.stringify(results.map((r) => ({ ...r, ssim: Number(r.ssim.toFixed(5)) })), null, 1)}\n`);
console.log(`pass ${count('pass')} fail ${count('fail')} error ${count('error')} no-ref ${count('no-ref')}; report at tests/css/report.md`);
