// A smaller final must not bring banding back. The score: average 64 rows of a dark ramp and find the
// longest run of pixels that rounds to one quarter luma step. The page dithers its ramp; plain 8-bit x264
// smooths the dither away into bands, the master and the web copy must not.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { renderPage } from '../../harness/media/render-page.mjs';

const W = 960, H = 540, ROWS = 64;

const PAGE = `<!doctype html><html><head><meta charset="utf-8"><meta name="duration" content="0.5">
<style>html,body{margin:0;background:#000}canvas{display:block;width:100vw;height:100vh}</style></head>
<body><canvas width="${W}" height="${H}"></canvas><script type="module">
import { rng } from '/core/motion/springs.js';
const ctx = document.querySelector('canvas').getContext('2d');
window.seek = (t) => {
  const random = rng(1 + Math.round(t * 1000)), image = ctx.createImageData(${W}, ${H});
  for (let i = 0; i < image.data.length; i += 4) {
    const x = ((i / 4) % ${W}) / ${W};
    image.data.set([11 + 17 * x + random(), 16 + 21 * x + random(), 32 + 40 * x + random(), 255].map(Math.floor), i);
  }
  ctx.putImageData(image, 0, 0);
};
</script></body></html>`;

// The Y plane as coded: a gray conversion of a tagged stream rescales the range and changes the run lengths.
function longestFlatRun(file) {
  const px = execFileSync('ffmpeg', ['-v', 'error', '-ss', '0.2', '-i', file, '-frames:v', '1', '-vf', `crop=${W - 200}:${ROWS}:100:200,extractplanes=y,format=gray16le`, '-f', 'rawvideo', '-'], { maxBuffer: 1 << 25 });
  const w = W - 200;
  let longest = 0, run = 0, prev = null;
  for (let x = 0; x < w; x++) {
    let sum = 0;
    for (let y = 0; y < ROWS; y++) sum += px.readUInt16LE((y * w + x) * 2) / 257;
    const q = Math.round((sum / ROWS) * 4);
    run = q === prev ? run + 1 : 1;
    prev = q;
    longest = Math.max(longest, run);
  }
  return longest;
}

test('the master and the web copy keep a dark ramp free of bands', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-banding-'));
  try {
    const page = path.join(dir, 'page.html'), master = path.join(dir, 'master.mp4');
    fs.writeFileSync(page, PAGE);
    const { web } = await renderPage(page, master, { final: true, fps: 60, blur: 1, w: W, h: H, sidecars: false });
    const plain = path.join(dir, 'plain.mp4');
    execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', `color=c=black:s=${W}x${H}:r=60:d=0.5`,
      '-vf', `format=rgb24,geq=r='trunc(11+17*X/W+random(0))':g='trunc(16+21*X/W+random(1))':b='trunc(32+40*X/W+random(2))'`,
      '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '16', plain]);
    const banded = longestFlatRun(plain);
    assert.ok(banded >= 30, `the undithered control should band: longest flat run ${banded} px`);
    for (const f of [master, web]) {
      const flat = longestFlatRun(f);
      assert.ok(flat <= banded / 2, `${path.basename(f)}: longest flat run ${flat} px, banded control ${banded} px`);
    }
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});
