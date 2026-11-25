import test from 'node:test';
import assert from 'node:assert/strict';
import { parseProbe, repeatsOf, defaultsMarkdown, typicalityOf, parsePick, probePrompt } from '../../harness/lib/pitch-probe.mjs';

const text = (c, d, f, h) => `concept: ${c}\ndevice: ${d}\nfirst frame: ${f}\nhook: ${h}`;
const runs = [
  parseProbe(text('A card that melts fees away', 'metaphor', 'a glowing credit card on a dark ground', 'Zero fees')),
  parseProbe(text('Fees melt like ice', 'metaphor', 'a glowing credit card floating', 'No fees')),
  parseProbe(text('A receipt that shrinks', 'literalise', 'a paper receipt on a desk', 'none')),
];

test('a probe answer parses into its four lines, and a known device is matched by its start', () => {
  const a = parseProbe(text('c', 'Metaphor (a lighthouse)', 'f', 'h'));
  assert.deepEqual(a, { concept: 'c', device: 'metaphor', first: 'f', hook: 'h' });
});

test('a missing line parses as an empty string, not a crash', () => {
  assert.deepEqual(parseProbe('nothing here'), { concept: '', device: '', first: '', hook: '' });
});

test('repeats need at least two runs: one metaphor pair is a repeat, a lone device is not', () => {
  const r = repeatsOf(runs);
  assert.deepEqual(r.devices, [['metaphor', 2]]);
  assert.ok(r.firstWords.some(([w]) => w === 'glowing'));
  assert.ok(!r.firstWords.some(([w]) => w === 'receipt'));
});

test('the defaults file names the repeats and counts them against the runs', () => {
  const md = defaultsMarkdown('zero fees', runs);
  assert.match(md, /device "metaphor".*2 of 3 blind runs/);
  assert.match(md, /## Do not do/);
  assert.ok(!md.includes(String.fromCharCode(8212)));
});

test('no repeat gives an honest line, not an empty list', () => {
  const md = defaultsMarkdown('x', [runs[0], runs[2]]);
  assert.match(md, /no device repeated/);
});

test('typicality is the share of runs that chose the device', () => {
  assert.equal(typicalityOf('metaphor', runs), 2 / 3);
  assert.equal(typicalityOf('reversal', runs), 0);
  assert.equal(typicalityOf('metaphor', []), 0);
});

test('a picker answer gives the number and the reason; a bad answer gives null', () => {
  assert.deepEqual(parsePick('PICK: 3\nbecause it is the one that is not a card'), { pick: 3, because: 'it is the one that is not a card' });
  assert.deepEqual(parsePick('I like the second'), { pick: null, because: '' });
});

test('the probe prompt tells the session to read no file', () => {
  assert.match(probePrompt('zero fees'), /Do not read any file/);
});
