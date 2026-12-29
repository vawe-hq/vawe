// Every encoded frame has its own time: a rounded timestamp makes a constant-rate read of the mp4 drop a frame. Needs ffmpeg.
//   node --test tests/media/encode-timestamps.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { renderPage } from '../../harness/media/render-page.mjs';

const FRAMES = 20;

for (const final of [false, true]) {
  for (const fps of [10, 24, 30, 60]) {
    test(`${final ? 'final' : 'draft'} at ${fps} fps: frame n is at n / fps`, async () => {
      const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pts-'));
      try {
        const out = path.join(dir, 'out.mp4');
        await renderPage('tests/fixtures/pages/seek-canvas.html', out, { final, fps, blur: 1, w: 160, h: 90, durArg: FRAMES / fps, sidecars: false });
        const pts = execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v', '-show_entries', 'packet=pts_time', '-of', 'csv=p=0', out], { encoding: 'utf8' })
          .trim().split('\n').map(Number).sort((a, b) => a - b);
        assert.deepEqual(pts.map((p) => Math.round(p * fps * 1000) / 1000), Array.from({ length: FRAMES }, (_, i) => i));
      } finally { fs.rmSync(dir, { recursive: true, force: true }); }
    });
  }
}
