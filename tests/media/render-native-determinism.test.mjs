// tests/media/render-native-determinism.test.mjs: the vawe-engine binary renders a fixture page twice with equal frame hashes.
//   node tests/media/render-native-determinism.test.mjs
// Skipped, with a note, when no binary is found (VAWE_ENGINE_BIN, the @vawe/engine-<platform> package, or PATH).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { engineBin } from '../../harness/lib/engine-locate.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const PAGE = path.join(ROOT, 'tests/fixtures/pages/native-seek.html');
const bin = engineBin();

function assert(cond, msg) { if (!cond) throw new Error(`FAIL: ${msg}`); }

if (spawnSync(bin, ['--help'], { encoding: 'utf8' }).error) {
  console.log('- render-native-determinism.test.mjs: skipped, no vawe-engine binary (set VAWE_ENGINE_BIN, install @vawe/engine-<platform>, or put it on PATH)');
  process.exit(0);
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'render-native-determinism-'));

function render(name) {
  const out = path.join(tmp, name);
  execFileSync(bin, ['render', PAGE, '--draft', '--fps', '10', '--size', '320x180', '--out', out], { encoding: 'utf8' });
  return out;
}

function frameHashes(mp4) {
  const out = execFileSync('ffmpeg', ['-v', 'error', '-i', mp4, '-f', 'framemd5', '-'], { encoding: 'utf8' });
  return out.split('\n').filter((l) => l && !l.startsWith('#')).map((l) => l.split(',').pop().trim());
}

try {
  const a = frameHashes(render('a.mp4'));
  const b = frameHashes(render('b.mp4'));
  assert(a.length === 5, `expected 5 frames, got ${a.length}`);
  assert(JSON.stringify(a) === JSON.stringify(b), `two native renders gave different frame hashes:\n${a}\n${b}`);
  assert(new Set(a).size > 1, 'every frame is identical, the page did not move with the seek time');
  console.log('✓ render-native-determinism.test.mjs: the native engine renders the fixture identically twice and moves with t');
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
