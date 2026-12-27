import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const still = path.join(import.meta.dirname, '../../harness/media/still.mjs');

const PAGE = `<!doctype html><html data-aspect="16:9"><head><meta charset="utf-8"><meta name="duration" content="1"></head><body data-world="a"><script type="module">
import '/core/engine/page-api.js';
import { lens, canvasSource, OFF } from '/core/surfaces/lens.js';
const src = Object.assign(document.createElement('canvas'), { width: 1920, height: 1080 });
const c = src.getContext('2d');
c.fillStyle = '#fff';
c.fillRect(800, 400, 300, 300);
const cam = lens(canvasSource(src), { ...OFF, bloom: { strength: 1, radius: 34, threshold: 0.2, knee: 0.3 }, halation: { strength: 1, radius: 90, threshold: 0.2, knee: 0.3, tint: [1, 0.5, 0.3] } });
const pixels = () => {
  const { gl, canvas } = cam, px = new Uint8Array(canvas.width * canvas.height * 4);
  gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, px);
  return px;
};
await cam.draw(0);
const error = cam.gl.getError(), first = pixels();
await cam.draw(0);
const second = pixels();
const differ = first.filter((v, i) => v !== second[i]).length;
if (error || differ) throw new Error('first draw: gl error ' + error + ', ' + differ + ' bytes differ from the second');
</script></body></html>`;

test('the first frame of a lens with bloom and halation is the same as a later one', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-lens-first-'));
  const page = path.join(dir, 'page.html');
  fs.writeFileSync(page, PAGE);
  const r = spawnSync(process.execPath, [still, page, '--at', '0', '--out', path.join(dir, 'p.png')], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  fs.rmSync(dir, { recursive: true, force: true });
});
