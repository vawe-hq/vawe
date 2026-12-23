#!/usr/bin/env node
// harness/media/extract-plate.mjs: extracts a clean upscaled background plate from a reference video at `--at <s>`.
// Optionally inpaints a foreground box via ffmpeg `delogo` (`--clean-box x,y,w,h` in normalized 0..1 coords).
//   node harness/media/extract-plate.mjs <ref.mp4> --at 0.45 --out plate.jpg [--size 1920x1080]
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

export function extractPlate(video, { at = 0.5, out, size = '1920x1080', cleanBox = null } = {}) {
  const [w, h] = String(size).split('x').map(Number);
  if (!(w > 0 && h > 0)) throw new Error(`invalid --size ${size}`);
  const filters = [`scale=${w}:${h}:flags=lanczos`];
  if (cleanBox) {
    const [nx, ny, nw, nh] = cleanBox.split(',').map(Number);
    if ([nx, ny, nw, nh].every(Number.isFinite)) {
      filters.push(`delogo=x=${Math.round(nx * w)}:y=${Math.round(ny * h)}:w=${Math.round(nw * w)}:h=${Math.round(nh * h)}`);
    }
  }
  fs.mkdirSync(path.dirname(path.resolve(out)), { recursive: true });
  const r = spawnSync('ffmpeg', [
    '-y', '-v', 'error', '-ss', String(at), '-i', video, '-frames:v', '1',
    '-vf', filters.join(','), '-q:v', '2', out,
  ], { encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`ffmpeg extract-plate failed: ${String(r.stderr || '').trim()}`);
  return out;
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2);
  const flag = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const valued = new Set(['--at', '--out', '--size', '--clean-box']);
  const video = argv.find((a, i) => !a.startsWith('--') && !valued.has(argv[i - 1]));
  const out = flag('--out');
  if (!video || !out) { console.error('usage: node harness/media/extract-plate.mjs <ref.mp4> --at <s> --out <plate.jpg> [--size 1920x1080] [--clean-box x,y,w,h]'); process.exit(2); }
  extractPlate(video, { at: Number(flag('--at') ?? 0.5), out, size: flag('--size') || '1920x1080', cleanBox: flag('--clean-box') || null });
  console.log(`✓ plate -> ${out}`);
}
