import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { ffmpegOrDie } from '../../harness/lib/scratch.mjs';

const BIN = path.resolve(import.meta.dirname, '../../bin/vawe-dev');
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-loop-'));
const film = path.join(dir, 'film.mp4');
ffmpegOrDie(['-v', 'error', '-f', 'lavfi', '-i', 'testsrc=size=320x180:rate=30:duration=1', '-pix_fmt', 'yuv420p', film], film);
const loop = (args, env = {}) => spawnSync(process.execPath, [BIN, 'loop', ...args], { cwd: dir, encoding: 'utf8', env: { ...process.env, ...env } });

test.after(() => fs.rmSync(dir, { recursive: true, force: true }));

test('loop writes an animated webp at the asked width, relative to the caller', () => {
  const r = loop(['film.mp4', '--out', 'new/film.webp', '--w', '160', '--fps', '10']);
  assert.equal(r.status, 0, r.stderr);
  const bytes = fs.readFileSync(path.join(dir, 'new/film.webp'));
  assert.ok(bytes.includes('ANIM'), 'has no animation chunk');
  const canvas = bytes.indexOf('VP8X') + 12;
  assert.equal(bytes.readUIntLE(canvas, 3) + 1, 160);
});

test('loop refuses bad arguments with exit 2 and writes nothing', () => {
  for (const args of [['film.mp4'], ['film.mp4', '--out', 'a.gif'], ['film.mp4', '--out', '--w'], ['film.mp4', '--out', 'a.webp', '--w', '0'],
    ['film.mp4', '--out', 'a.webp', '--fps', '1.5'], ['film.mp4', 'more', '--out', 'a.webp'], ['missing.mp4', '--out', 'a.webp']]) {
    assert.equal(loop(args).status, 2, args.join(' '));
  }
  assert.equal(fs.existsSync(path.join(dir, 'a.webp')), false);
});

test('loop keeps the earlier file when ffmpeg fails', () => {
  fs.writeFileSync(path.join(dir, 'bad.mp4'), 'not a film');
  fs.writeFileSync(path.join(dir, 'kept.webp'), 'old');
  assert.notEqual(loop(['bad.mp4', '--out', 'kept.webp']).status, 0);
  assert.equal(fs.readFileSync(path.join(dir, 'kept.webp'), 'utf8'), 'old');
});

test('loop says which encoder is missing', { skip: process.platform === 'win32' }, () => {
  fs.writeFileSync(path.join(dir, 'ffmpeg'), '#!/bin/sh\necho " V..... libx264"\n', { mode: 0o755 });
  const r = loop(['film.mp4', '--out', 'a.webp'], { PATH: `${dir}${path.delimiter}${process.env.PATH}` });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /this ffmpeg has no libwebp_anim encoder/);
});
