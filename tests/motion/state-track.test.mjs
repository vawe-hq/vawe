import test from 'node:test';
import assert from 'node:assert/strict';
import { stateFrames, shownSpans, layerFrames, STATE_MORPH_MS } from '../../core/motion/states.js';

const steps = [[0, 'rest'], [1000, 'load', 200], [3000, 'done']];
const width = { rest: 100, load: 40, done: 120 };
const valueOf = (state) => ({ width: width[state] });
const offsets = (frames) => frames.map((f) => f.offset);
const rising = (list) => list.every((v, i) => i === 0 || v >= list[i - 1]);

test('stateFrames holds a state, then morphs to the next one', () => {
  const frames = stateFrames(steps, valueOf, 4000, 'linear');
  assert.deepEqual(frames.map((f) => [f.offset * 4000, f.width]), [
    [0, 100], [1000, 100], [1200, 40], [3000, 40], [3000 + STATE_MORPH_MS, 120], [4000, 120],
  ]);
});

test('a morph longer than its state ends where the next step starts', () => {
  const frames = stateFrames([[0, 'rest'], [1000, 'load', 900], [1200, 'done']], valueOf, 2000, 'linear');
  assert.ok(rising(offsets(frames)));
  assert.equal(frames[2].offset * 2000, 1200);
});

test('shownSpans joins two states in a row and keeps separate visits apart', () => {
  const run = [[0, 'rest'], [500, 'hover'], [900, 'load'], [1500, 'rest']];
  assert.deepEqual(shownSpans(run, ['rest', 'hover'], 2000), [[0, 900], [1500, 2000]]);
  assert.deepEqual(shownSpans(run, ['gone'], 2000), []);
});

test('a layer is out before the layer that replaces it starts to show', () => {
  const end = 4000;
  const old = layerFrames(shownSpans(steps, ['rest'], end), end);
  const next = layerFrames(shownSpans(steps, ['load'], end), end);
  const gone = old.find((f) => f.offset > 0.25 && f.opacity === 0).offset;
  const start = next.filter((f) => f.opacity === 0).at(0);
  const rises = next[next.findIndex((f) => f.opacity === 1) - 1].offset;
  assert.ok(start && rises >= gone, `old gone at ${gone}, new rises at ${rises}`);
});

test('layer frames cover the whole clip with rising offsets', () => {
  for (const names of [['rest'], ['load'], ['done'], ['rest', 'done'], ['gone']]) {
    const frames = layerFrames(shownSpans(steps, names, 4000), 4000);
    assert.equal(frames[0].offset, 0, names.join());
    assert.equal(frames.at(-1).offset, 1, names.join());
    assert.ok(rising(offsets(frames)), names.join());
  }
});
