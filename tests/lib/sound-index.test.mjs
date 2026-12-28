import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { parseSilences, summarise } from '../../harness/lib/sound-measure.mjs';
import { loadIndex, pick, problems, advice, thinActions, actionCounts, audioLine } from '../../harness/lib/sound-index.mjs';

function fixture(effects, files = []) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sound-index-'));
  fs.mkdirSync(path.join(dir, 'sounds'));
  for (const f of files) fs.writeFileSync(path.join(dir, 'sounds', f), 'x');
  fs.writeFileSync(path.join(dir, 'sounds', 'index.json'), JSON.stringify({ version: 1, effects }));
  return dir;
}
const GOOD = { durationS: 0.3, peakDb: -3, leadingSilenceS: 0.01, trailingSilenceS: 0.02, silenceShare: 0.1 };
const fx = (action, file, extra = {}) => ({ action, file: `sounds/${file}`, licence: 'cc0', credit: 'c', measure: GOOD, ...extra });

test('a missing index is an empty library', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'sound-index-'));
  assert.deepEqual(loadIndex(dir).effects, []);
  assert.equal(pick(loadIndex(dir), 'tap', 1), null);
});

test('pick is deterministic per seed and stays inside the action', () => {
  const dir = fixture([fx('tap', 'a.mp3'), fx('tap', 'b.mp3'), fx('tap', 'c.mp3'), fx('pop', 'p.mp3')]);
  const index = loadIndex(dir);
  for (const seed of [0, 1, 'x', 'film:2']) {
    assert.equal(pick(index, 'tap', seed).file, pick(index, 'tap', seed).file);
    assert.equal(pick(index, 'tap', seed).action, 'tap');
  }
  assert.ok(new Set([...Array(30).keys()].map((s) => pick(index, 'tap', s).file)).size > 1);
});

test('pick returns null for an action with no effect', () => {
  const index = loadIndex(fixture([fx('tap', 'a.mp3')]));
  assert.equal(pick(index, 'whoosh', 1), null);
  assert.equal(pick(index, 'nonsense', 1), null);
});

test('problems flags each bad case and passes a good index', () => {
  const dir = fixture([
    fx('tap', 'ok.mp3'),
    fx('tap', 'gone.mp3'),
    fx('zap', 'z.mp3'),
    fx('pop', 'l.mp3', { licence: 'nc' }),
    fx('click', 'by.mp3', { licence: 'by', credit: '' }),
  ], ['ok.mp3', 'z.mp3', 'l.mp3', 'by.mp3']);
  const found = problems(loadIndex(dir), dir);
  assert.equal(found.length, 4);
  assert.ok(found.some((p) => p.includes('gone.mp3') && p.includes('missing')));
  assert.ok(found.some((p) => p.includes('unknown action')));
  assert.ok(found.some((p) => p.includes('bad licence')));
  assert.ok(found.some((p) => p.includes('needs a credit')));
  const good = fixture([fx('tap', 'ok.mp3')], ['ok.mp3']);
  assert.deepEqual(problems(loadIndex(good), good), []);
});

test('actionCounts and audioLine', () => {
  const index = loadIndex(fixture([fx('tap', 'a.mp3'), fx('tap', 'b.mp3'), fx('pop', 'p.mp3')]));
  assert.deepEqual(actionCounts(index), [['pop', 1], ['tap', 2]]);
  assert.equal(audioLine(index.effects[0], 2.4), '<audio data-at="2.4" src="assets/sfx/a.mp3"></audio>');
});

test('advice flags each measured fault and passes a good effect', () => {
  const bad = (m) => advice({ effects: [fx('tap', 'a.mp3', { measure: { ...GOOD, ...m } })] });
  assert.deepEqual(advice({ effects: [fx('tap', 'a.mp3')] }), []);
  assert.match(bad({ peakDb: -0.5 })[0], /clips/);
  assert.deepEqual(bad({ peakDb: -1 }), []);
  assert.match(bad({ silenceShare: 0.41 })[0], /silence: trim/);
  assert.deepEqual(bad({ silenceShare: 0.4 }), []);
  assert.deepEqual(bad({ silenceShare: 0.9, durationS: 0.2 }), []);
  assert.match(bad({ leadingSilenceS: 0.16 })[0], /leading silence/);
  assert.deepEqual(bad({ leadingSilenceS: 0.15 }), []);
  assert.match(advice({ effects: [fx('tap', 'a.mp3', { measure: undefined })] })[0], /no measure stored/);
});

test('thinActions names every action with fewer than three effects', () => {
  const three = ['a', 'b', 'c'].map((n) => fx('pop', `${n}.mp3`));
  const lines = thinActions({ effects: [...three, fx('pour', 'p.mp3'), fx('tap', 't1.mp3'), fx('tap', 't2.mp3')] });
  assert.ok(lines.includes('pour has 1 effect: add more with bin/vawe check assets --kind audio --search "pour sound" ...'));
  assert.ok(lines.some((l) => l.startsWith('tap has 2 effects:')));
  assert.ok(lines.some((l) => l.startsWith('chime has 0 effects:')));
  assert.ok(!lines.some((l) => l.startsWith('pop ')));
});

test('summarise reads edge silence and the share from silence spans', () => {
  assert.deepEqual(summarise(1, -3, [[0, 0.2], [0.5, 0.6], [0.9, 1]]), { durationS: 1, peakDb: -3, leadingSilenceS: 0.2, trailingSilenceS: 0.1, silenceShare: 0.4 });
  assert.equal(summarise(1, -3, []).silenceShare, 0);
  assert.equal(summarise(2, -5, [[0.014, 2]]).leadingSilenceS, 0);
  assert.deepEqual(parseSilences('silence_start: 0.5\nsilence_end: 0.7 | x\nsilence_start: 0.9', 1), [[0.5, 0.7], [0.9, 1]]);
});
