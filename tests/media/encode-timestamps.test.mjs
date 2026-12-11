// Every encoded frame has its own time: a float `setpts=N/fps/TB` gave frame 3 at 10 fps the pts of frame 2, so a
// constant-rate read of the mp4 dropped a frame. Needs ffmpeg.   node --test tests/media/encode-timestamps.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { ffmpegEncode } from '../../harness/media/render-page.mjs';

const FRAMES = 20;

for (const final of [false, true]) {
  for (const fps of [10, 24, 30, 60]) {
    test(`${final ? 'final' : 'draft'} at ${fps} fps: frame n is at n / fps`, () => {
      const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pts-'));
      try {
        execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', `testsrc=size=160x90:rate=${fps}`, '-frames:v', String(FRAMES), '-start_number', '0', path.join(dir, `f%06d.${final ? 'png' : 'jpg'}`)]);
        const out = path.join(dir, 'out.mp4');
        const r = ffmpegEncode(dir, fps, Array(FRAMES).fill(1), Array.from({ length: FRAMES + 1 }, (_, i) => i), out, { final });
        assert.equal(r.status, 0, r.stderr);
        const pts = execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v', '-show_entries', 'packet=pts_time', '-of', 'csv=p=0', out], { encoding: 'utf8' })
          .trim().split('\n').map(Number).sort((a, b) => a - b);
        assert.deepEqual(pts.map((p) => Math.round(p * fps * 1000) / 1000), Array.from({ length: FRAMES }, (_, i) => i));
      } finally { fs.rmSync(dir, { recursive: true, force: true }); }
    });
  }
}
