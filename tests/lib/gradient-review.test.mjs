import test from 'node:test';
import assert from 'node:assert/strict';
import { GRADIENT_LOOKS } from '../../core/surfaces/gradient-looks.js';
import { likeness, weakPoints, TOO_ALIKE } from '../../core/surfaces/gradient-review.js';
import { checkTries } from '../../quality/gates/gradient.mjs';

const kiln = GRADIENT_LOOKS.kiln;
const BLUE = [[0, '#0a0b17'], [0.35, '#0f1a3d'], [0.6, '#1444a6'], [0.8, '#2ca0f0'], [1, '#a6e8ff']];
const mirrored = { ...kiln, across: kiln.across.map(([x, v]) => [1 - x, v]).reverse(), calm: { side: 'right', size: 0.48 } };

test('a copy, a mirrored copy and a copy in other colours are all too alike', () => {
  for (const copy of [kiln, mirrored, { ...kiln, ramp: BLUE }]) assert.ok(likeness(kiln, copy).score >= TOO_ALIKE, JSON.stringify(likeness(kiln, copy)));
});

test('no two ready looks are too alike', () => {
  const looks = Object.entries(GRADIENT_LOOKS);
  looks.forEach(([a, one], i) => looks.slice(i + 1).forEach(([b, two]) => assert.ok(likeness(one, two).score < TOO_ALIKE, `${a} and ${b}`)));
});

test('weakPoints names the flat, the centred, the purple to cyan and the overdone', () => {
  const peak = [[0, 0], [0.5, 1], [1, 0]];
  const usual = { ramp: [[0, '#1a0b2e'], [0.5, '#a21caf'], [1, '#22d3ee']], across: peak, down: peak, join: 'product', relief: 1, paper: 0.1, sparkle: {} };
  const lines = weakPoints(usual).join('\n');
  for (const part of [/middle/, /purple to cyan/, /3 textures/]) assert.match(lines, part);
  assert.match(weakPoints({ ramp: [[0, '#808080'], [1, '#8a8a8a']] }).join(), /flat/);
  assert.deepEqual(weakPoints(GRADIENT_LOOKS['drum-sand']), []);
});

const light = 'brightest low on the right, the edge falls slowly, the hue turns from cream to red';
const names = ['kiln', 'harbour', 'brass', 'signal', 'moss', 'bristle'];
const first = names.map((name) => ({ name, idea: `the light of ${name}`, field: GRADIENT_LOOKS[name] }));
const good = {
  job: 'a warm end card, words on the left',
  seen: ['a', 'b', 'c'].map((source) => ({ what: `photo ${source}`, source, light })),
  tries: [...first, { name: 'kiln-2', round: 2, from: 'kiln', change: 'the light was too low', idea: 'the light of kiln', field: { ...kiln, down: [[0, 0.8], [1, 0.1]] } }],
  pick: { name: 'kiln-2', why: 'the heat comes from above and the left stays dark' },
};
const misses = (change, older = []) => checkTries({ ...good, ...change }, older).misses.join('\n');

test('a full run passes, and each missing step is named', () => {
  assert.equal(misses({}), '');
  assert.match(misses({ job: '' }), /job/);
  assert.match(misses({ seen: good.seen.slice(1) }), /2 of 3 sources/);
  assert.match(misses({ seen: good.seen.map((s) => ({ ...s, light: 'warm glow' })) }), /8 words/);
  assert.match(misses({ tries: first.slice(1), pick: undefined }), /5 of 6 tries/);
  assert.match(misses({ tries: first, pick: undefined }), /round 2/);
  assert.match(misses({ pick: { name: 'moss', why: 'green' } }), /round 1/);
  assert.match(misses({ pick: undefined }), /pick/);
  assert.match(misses({ tries: [{ name: 'x', field: { ramp: null } }] }), /2 or more/);
});

test('a try that repeats another try or an older gradient is refused', () => {
  const twice = [...first.slice(0, 5), { name: 'blue', idea: 'ice', field: { ...kiln, ramp: BLUE } }];
  assert.match(misses({ tries: twice }), /blue is kiln again/);
  assert.match(misses({}, [{ name: 'old-film/heat', field: mirrored }]), /kiln is old-film\/heat again/);
});
