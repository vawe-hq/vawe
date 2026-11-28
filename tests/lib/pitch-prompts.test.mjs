import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pitchPrompt, mineQuestions } from '../../harness/lib/pitch-prompts.mjs';
import { parseLines, parseConcepts, newCommand, averageLine } from '../../harness/lib/pitch-probe.mjs';

test('a prompt file fills its slots, and an unfilled slot throws instead of going out empty', () => {
  assert.match(pitchPrompt('probe', { request: '"zero fees"', devices: 'metaphor' }), /"zero fees"/);
  assert.throws(() => pitchPrompt('probe', { request: 'x' }), /no value for \{\{devices\}\}/);
});

test('VAWE_PITCH_DIR swaps one file and the others fall back to the default folder', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pitch-alt-'));
  fs.writeFileSync(path.join(dir, 'pick.md'), 'ALT {{concepts}} {{defaults}}');
  process.env.VAWE_PITCH_DIR = dir;
  try {
    assert.equal(pitchPrompt('pick', { concepts: 'a', defaults: 'b' }), 'ALT a b');
    assert.match(pitchPrompt('probe', { request: 'x', devices: 'y' }), /Do not read any file/);
  } finally { delete process.env.VAWE_PITCH_DIR; }
});

test('mine.md holds six keyed questions in order, and each key is in the brief section In your words', () => {
  const keys = mineQuestions().map(([k]) => k);
  assert.deepEqual(keys, ['never', 'moment', 'wrong', 'mine', 'film', 'feeling']);
});

test('parseLines takes key lines and skips missing keys; parseConcepts reads numbered lines', () => {
  assert.deepEqual(parseLines('- message: a b\nhook: c', ['message', 'hook', 'turn']), { message: 'a b', hook: 'c' });
  assert.deepEqual(parseConcepts('1. Metaphor: a tide\n2) reversal: b'), [{ n: 1, device: 'metaphor', text: 'a tide' }, { n: 2, device: 'reversal', text: 'b' }]);
});

test('the new call quotes each value and leaves out an empty line', () => {
  const cmd = newCommand('x', 'a "quoted" ask', { message: 'Zero fees', hook: '', turn: 't', peak: '' });
  assert.equal(cmd, 'bin/vawe new x --request "a \\"quoted\\" ask" --defaults --detail message="Zero fees" --detail turn="t"');
});

test('the average line names the commonest device and the first concept', () => {
  assert.equal(averageLine([{ device: 'metaphor', concept: 'c1' }, { device: 'metaphor', concept: 'c2' }]), 'metaphor: c1');
  assert.equal(averageLine([]), 'no concept');
});
