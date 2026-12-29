// `vawe dev --small` encodes a draft to post: on per-pixel grain it must be much smaller than the plain draft
// and still close to the frames. Needs ffmpeg.
//   node --test tests/media/render-small.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { renderPage } from '../../harness/media/render-page.mjs';
import { VERBS } from '../../harness/cli/verbs.mjs';

const W = 480, H = 252;
// A print's grain: a fixed per-pixel pattern that does not change from frame to frame.
const PAGE = `<!doctype html><html><head><meta charset="utf-8"><meta name="duration" content="1">
<style>html,body{margin:0}canvas{display:block;width:100vw;height:100vh}</style></head><body><canvas width="${W}" height="${H}"></canvas><script>
const ctx = document.querySelector('canvas').getContext('2d'), image = ctx.createImageData(${W}, ${H});
for (let y = 0; y < ${H}; y++) for (let x = 0; x < ${W}; x++) {
  const grain = (x * x * 31 + y * y * 17 + x * y * 13) % 101 > 60 ? 1 : 0;
  image.data.set([grain * 190 + 10, grain * 150 + 82, 255 - grain * 30, 255], 4 * (y * ${W} + x));
}
window.seek = (t) => { ctx.putImageData(image, 0, 0); ctx.fillStyle = '#fff'; ctx.fillRect(40 + t * 200, 60, 80, 120); };
</script></body></html>`;

function psnr(a, b) {
  const r = spawnSync('ffmpeg', ['-i', a, '-i', b, '-lavfi', 'psnr', '-f', 'null', '-'], { encoding: 'utf8' });
  return Number(/average:([\d.]+)/.exec(r.stderr)?.[1]);
}

test('a small draft is under 60 percent of the plain draft and keeps the picture', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-small-'));
  try {
    const page = path.join(dir, 'page.html');
    fs.writeFileSync(page, PAGE);
    const [plain, small, master] = ['plain', 'small', 'master'].map((name) => path.join(dir, `${name}.mp4`));
    const size = { w: W, h: H, fps: 30, blur: 1, sidecars: false };
    await renderPage(page, plain, size);
    await renderPage(page, small, { ...size, small: true });
    await renderPage(page, master, { ...size, final: true });
    const [a, b] = [plain, small].map((f) => fs.statSync(f).size);
    assert.ok(b < a * 0.6, `small ${b} bytes, plain ${a} bytes`);
    const db = psnr(small, master);
    assert.ok(db > 25, `small draft PSNR ${db} dB`);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('dev --small reaches the encoder, and a plain dev does not', () => {
  const dev = VERBS.find((v) => v.name === 'dev');
  const encodeArgs = (v) => dev.build(v, ['tests/fixtures/pages/param-look.html']).find((s) => s.script === 'harness/media/render-page.mjs').args;
  assert.ok(encodeArgs({ small: true }).includes('--small'));
  assert.ok(!encodeArgs({}).includes('--small'));
});
