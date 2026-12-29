// A page that draws one flat colour in every frame (white text on white) fails a draft and a sheet with one line, never "ok"; a missing font is refused by name.
// Needs ffmpeg.   node --test tests/media/render-flat.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { frameProblems, oneFlatColour, parseBlankRanges } from '../../harness/media/frame-problems.mjs';

const PAGE = 'tests/fixtures/flat/white-on-white.html';
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-flat-'));
const tmp = (name) => path.join(dir, name);
process.on('exit', () => fs.rmSync(dir, { recursive: true, force: true }));
const run = (script, args) => spawnSync(process.execPath, [script, ...args], { encoding: 'utf8' });

test('a draft whose frames are all one colour fails and says what to check', () => {
  const r = run('harness/media/render-page.mjs', [PAGE, tmp('draft.mp4')]);
  assert.equal(r.status, 3, r.stdout + r.stderr);
  assert.match(r.stderr, /^error: every frame is one flat colour: the page drew nothing; check that every font, image and script the page loads exists/m);
});

test('the flat-colour line ends with the blank meta; a --from/--to sub-range draft does not refuse', () => {
  const r = run('harness/media/render-page.mjs', [PAGE, tmp('whole.mp4')]);
  assert.match(r.stderr, /declare it with <meta name="blank" content="0-[\d.]+">\s*$/m);
  const sub = run('harness/media/render-page.mjs', [PAGE, tmp('sub.mp4'), '--from', '0', '--dur', '0.3']);
  assert.equal(sub.status, 0, sub.stdout + sub.stderr);
});

for (const face of ['used', 'unused']) {
  test(`an ${face} face whose file is missing is refused and names the font generator`, () => {
    const r = run('harness/media/render-page.mjs', [`tests/fixtures/flat/${face}-font.html`, tmp(`${face}.mp4`)]);
    assert.equal(r.status, 3, r.stdout + r.stderr);
    assert.match(r.stderr, /^error: .*font not loaded: Gone: .*; fonts missing from assets\/fonts \(gone-not-generated\.woff2\): run `node generators\/media\/fonts\.mjs`/m);
  });
}

test('a sheet whose tiles are all one colour, or whose face is missing, fails the same way', () => {
  const flat = run('harness/media/sheet.mjs', [PAGE, '--out', tmp('sheet.png')]);
  assert.equal(flat.status, 2, flat.stdout + flat.stderr);
  assert.match(flat.stderr, /^error: every tile is one flat colour: the page drew nothing; check that every font/m);
  const face = run('harness/media/sheet.mjs', ['tests/fixtures/flat/used-font.html', '--out', tmp('sheet.png')]);
  assert.match(face.stderr, /^error: .*fonts missing from assets\/fonts \(gone-not-generated\.woff2\)/m);
});

test('flat frames of different colours are a film of colour blocks, not a page that drew nothing', () => {
  const flat = (y) => ({ flat: true, avg: [y, 128, 128] });
  assert.equal(oneFlatColour([flat(250), flat(250), flat(251)]), true);
  assert.equal(oneFlatColour([flat(250), flat(180)]), false);
  assert.equal(oneFlatColour([flat(250), { flat: false, avg: [250, 128, 128] }]), false);
});

test('a declared blank film is not refused, and a half-flat film only advises', () => {
  const opts = { frames: 4, fps: 4, from: 0 };
  assert.deepEqual(frameProblems([true, true, true, true], { ...opts, declared: [[0, 1]] }), []);
  assert.equal(frameProblems([true, true, false, false], { ...opts, declared: [] }).some((l) => l.startsWith('every frame')), false);
});

test('parseBlankRanges reads every blank meta and data-blank', () => {
  const html = '<html data-blank="9-10"><meta name="blank" content="0-0.4"><meta name="blank" content="4.8-5, 6-7">';
  assert.deepEqual(parseBlankRanges(html), [[0, 0.4], [4.8, 5], [6, 7], [9, 10]]);
  assert.deepEqual(parseBlankRanges('<meta name="blank" content="1-2">'), [[1, 2]]);
  assert.deepEqual(parseBlankRanges('<p>none</p>'), []);
});
