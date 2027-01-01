import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { findSound, closestNames } from '../../harness/lib/sound-kit.mjs';
import { loadIndex } from '../../harness/lib/sound-index.mjs';
import { cueRows } from '../../harness/lib/timeline.mjs';
import { readStaticPageAudio, writeStems, cueSpreadWarnings } from '../../harness/media/page-audio.mjs';
import { decodeMono, envelopeOf, SR } from '../../harness/lib/audio-onsets.mjs';
import { loudestAt } from '../../harness/lib/sound-measure.mjs';

const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'sound-kit-'));
const touch = (dir, ...files) => {
  fs.mkdirSync(dir, { recursive: true });
  for (const f of files) fs.writeFileSync(path.join(dir, f), 'x');
  return dir;
};

function kit() {
  const root = tmp();
  touch(path.join(root, 'sounds'), 'pop-small-in.mp3', 'pop-big-in.mp3', 'whoosh-fast.mp3');
  const effects = ['pop-small-in', 'pop-big-in', 'whoosh-fast'].map((n) => ({ file: `sounds/${n}.mp3`, sync: 0.1 }));
  fs.writeFileSync(path.join(root, 'sounds/index.json'), JSON.stringify({ effects }));
  return root;
}

test('a name is looked up in assets/sfx, then the named folder, then the kit', () => {
  const root = kit();
  const dir = tmp();
  const folders = [path.join(dir, 'assets/sfx'), path.join(dir, 'mine')];
  assert.deepEqual(findSound('pop-small-in', folders, root), { file: path.join(root, 'sounds/pop-small-in.mp3'), sync: 0.1 });
  touch(folders[1], 'pop-small-in.wav', 'pop-small-in.txt');
  assert.deepEqual(findSound('pop-small-in', folders, root), { file: path.join(folders[1], 'pop-small-in.wav'), sync: null });
  touch(folders[0], 'pop-small-in.m4a');
  assert.deepEqual(findSound('pop-small-in', folders, root), { file: path.join(folders[0], 'pop-small-in.m4a'), sync: null });
  assert.equal(findSound('pop-small', folders, root), null);
});

test('the closest names share the most words, then differ by the fewest letters', () => {
  assert.deepEqual(closestNames('pop-smal-in', [], kit()).slice(0, 2), ['pop-small-in', 'pop-big-in']);
  assert.deepEqual(closestNames('pop', [touch(tmp(), 'pip.wav')], kit()).slice(0, 3), ['pop-big-in', 'pop-small-in', 'pip']);
});

function page(body, head = '') {
  const file = path.join(tmp(), 'page.html');
  fs.writeFileSync(file, `<meta name="duration" content="5">${head}${body}`);
  return file;
}
const row = (name) => loadIndex('.').effects.find((e) => e.file === `sounds/${name}.mp3`);

test('a kit sound starts its sync before the second, and loses its head when that is before 0', () => {
  const { sync } = row('whoosh-fast-hard');
  assert.ok(sync > 0.05);
  const [mid, early, trimmed] = readStaticPageAudio(page(`<audio data-sfx="whoosh-fast-hard" data-at="2"></audio>
    <audio data-sfx="whoosh-fast-hard" data-at="0.02"></audio><audio data-sfx="whoosh-fast-hard" data-at="2" data-trim="0.05"></audio>`)).specs;
  assert.deepEqual([mid.at, mid.trim, mid.hit], [+(2 - sync).toFixed(4), 0, 2]);
  assert.deepEqual([early.at, early.trim], [0, +(sync - 0.02).toFixed(4)]);
  assert.equal(trimmed.at, +(2 - (sync - 0.05)).toFixed(4));
});

test('the page folder named by <meta name="sounds"> gives a file with no sync: it starts on the second', () => {
  const file = page('<audio data-sfx="whoosh-fast-hard" data-at="2"></audio>', '<meta name="sounds" content="mine">');
  touch(path.join(path.dirname(file), 'mine'), 'whoosh-fast-hard.wav');
  const [spec] = readStaticPageAudio(file).specs;
  assert.deepEqual([spec.src, spec.at, spec.hit], [path.join(path.dirname(file), 'mine/whoosh-fast-hard.wav'), 2, undefined]);
});

test('an unknown name, a missing folder, a stretch and a second source are refused', () => {
  const bad = (body, head) => () => readStaticPageAudio(page(body, head));
  assert.throws(bad('<audio data-sfx="whoosh-fast-hardd" data-at="1"></audio>'), /no sound has that name\. Closest: whoosh-fast-hard /);
  assert.throws(bad('<audio data-sfx="whoosh-fast-hard"></audio>', '<meta name="sounds" content="nowhere">'), /nowhere does not exist/);
  assert.throws(bad('<audio data-sfx="whoosh-fast-hard" data-at="1" data-dur="2"></audio>'), /a stretch moves the hit/);
  assert.throws(bad('<audio data-sfx="whoosh-fast-hard" data-synth="tap" data-at="1"></audio>'), /give one of data-sfx, src and data-synth/);
});

test('in the mix the loudest moment of a kit sound lands on the asked second, its quiet lead-in kept', () => {
  assert.ok(row('riser-2s-soft').measure.leadingSilenceS > 0.1);
  const { specs } = readStaticPageAudio(page('<audio data-sfx="riser-2s-soft" data-at="3"></audio>'));
  const { mix } = writeStems({ specs, duration: 4, dir: tmp() });
  const heard = loudestAt(envelopeOf(decodeMono(mix, SR).samples));
  assert.ok(Math.abs(heard - 3) <= 0.02, `loudest at ${heard} s`);
});

test('the timeline lists a kit sound by its name on the asked second, and asks no fit of a long one', () => {
  const { specs } = readStaticPageAudio(page('<audio data-sfx="riser-4s-soft" data-at="4.5"></audio>'));
  const [cue] = cueRows(specs, []);
  assert.deepEqual([cue.voice, cue.at], ['riser-4s-soft', 4.5]);
  assert.deepEqual(cueSpreadWarnings(specs.map((spec) => ({ spec, seconds: 4.5, peakDb: -6 }))), []);
});
