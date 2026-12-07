// tests/lib/draft-check-measure.test.mjs: the draft check's measures read what the viewer sees: the size a text holds, its ink, the camera's wind-up, a trailing scale, a layout row.
//   node --test tests/lib/draft-check-measure.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { heldTextRuns, textProblems } from '../../harness/lib/draft-check.mjs';
import { textCollisions } from '../../harness/lib/text-collision.mjs';
import { followThrough } from '../../harness/lib/motion-variety.mjs';
import { boxMotion, anticipation } from '../../harness/lib/bar-lint.mjs';
import { displayTracking } from '../../harness/lib/layout-lint.mjs';
import { EASE } from '../../core/motion/presets.js';

const at = (t, ...lines) => ({ t, lines: lines.map(([text, fontPx]) => ({ text, fontPx })) });
const dim = { step: 0.5, frameH: 540 };

test('heldTextRuns: a text that grows into its size is judged by the size it holds, a text that never reaches it is not', () => {
  const run = (sizes) => sizes.map((px, i) => at(1 + i * 0.5, ['Label', px]));
  const [grown] = heldTextRuns(run([10, 20, 40, 60, 60]), dim);
  assert.deepEqual([grown.cap, grown.t], [(0.7 * 60) / 540, 2.5]);
  const [small] = heldTextRuns(run([10, 12, 14, 12, 10]), dim);
  assert.equal(small.cap, (0.7 * 12) / 540);
  assert.deepEqual(textProblems(run([10, 20, 40, 60, 60]), dim), []);
  assert.equal(textProblems(run([10, 12, 14, 12, 10]), dim).length, 1);
});

test('text collisions: a label above a big number is no overlap when their capitals do not touch, though their text boxes do', () => {
  const ink = { top: 0.2, bottom: 0.25, line: 1.2 };
  const label = { text: 'Available', fontPx: 30, box: [100, 100, 200, 36], ink };
  const number = { text: '$2,480.00', fontPx: 120, box: [100, 128, 600, 144], ink };
  assert.deepEqual(textCollisions([{ t: 1, lines: [label, number] }]), []);
  const tight = { ...number, box: [100, 90, 600, 144] };
  assert.equal(textCollisions([{ t: 1, lines: [label, tight] }]).length, 1, 'capitals that touch still collide');
  assert.equal(textCollisions([{ t: 1, lines: [{ ...label, ink: undefined }, { ...tight, ink: undefined }] }]).length, 1, 'with no font measure the box is the text');
});

test('text collisions: a tilted line is judged by its upright box, not by the frame round its turned box', () => {
  const ink = { top: 0.2, bottom: 0.25, line: 1.2 };
  const angle = (6 * Math.PI) / 180;
  const [w, h] = [265, 36];
  const frame = [100, 100, w * Math.cos(angle) + h * Math.sin(angle), w * Math.sin(angle) + h * Math.cos(angle)];
  const label = { text: 'Available', fontPx: 30, box: frame, tilted: { angle, ink } };
  const number = { text: '$2,480.00', fontPx: 120, box: [100, frame[1] + frame[3] - 25, 600, 144], tilted: { angle, ink } };
  assert.deepEqual(textCollisions([{ t: 1, lines: [label, number] }]), []);
  assert.equal(textCollisions([{ t: 1, lines: [{ ...label, tilted: undefined }, { ...number, tilted: undefined }] }]).length, 1, 'untilted, the same frames overlap');
});

const rec = (over) => ({ target: 0, label: 'h1', id: 'enter', props: ['translate', 'opacity'], delay: 0, duration: 0.5, easing: EASE.land, kfEasings: [], opacity: [0, 1], from: 'translate(0px, 24px)', fullFrame: false, decorative: false, ...over });

test('followThrough: a scale that settles on its own animation, with no opacity, trails the entrance; one that starts after it or fades out does not', () => {
  const scale = (over) => rec({ id: 'x', props: ['scale'], opacity: null, ...over });
  assert.equal(followThrough([rec({}), scale({ delay: 0.1, duration: 0.8 })]).length, 0, 'the scale ends 0.4 s after the move');
  assert.equal(followThrough([rec({}), scale({ delay: 0.9, duration: 0.8 })]).length, 1, 'a later move is not the entrance');
  assert.equal(followThrough([rec({}), scale({ id: 'leave', opacity: [1, 0], delay: 0.1, duration: 0.8 })]).length, 1, 'an exit is not a trail');
});

const frame = (tracks) => ({ times: Array.from({ length: 11 }, (_, i) => i * 0.1), width: 1000, height: 1000, area: 1e6, labels: tracks.map((_, i) => `el${i}`), parent: tracks.map(() => -1), tracks });

test('anticipation: a camera zoom over the spectacle second that dips before its biggest rise is a wind-up; a zoom that only rises is not', () => {
  const runs = boxMotion(frame([[100, 115, 135, 160, 185, 200, 200, 200, 200, 200, 200].map((x) => [x, 300, 100, 100, 1, 1])])).runs;
  const cam = (scales, over = {}) => ({ id: 'cam', fullFrame: true, props: ['scale'], delay: 0, duration: 2, stops: scales.map((scale, i) => ({ offset: i / (scales.length - 1), scale: String(scale) })), ...over });
  const span = [0, 1];
  assert.equal(anticipation(runs, 0.1, span).length, 1, 'with no camera the straight rise fires');
  assert.deepEqual(anticipation(runs, 0.1, span, [cam([1, 1.05, 1.02, 5.2, 5.4])]), []);
  assert.equal(anticipation(runs, 0.1, span, [cam([1, 1.05, 1.04, 5.2, 5.4])]).length, 1, 'a 1 percent dip is no wind-up');
  assert.equal(anticipation(runs, 0.1, span, [cam([1, 5.2, 5.4])]).length, 1, 'a zoom that only rises');
  assert.equal(anticipation(runs, 0.1, span, [cam([1, 1.05, 1.02, 5.2], { delay: 3 })]).length, 1, 'a zoom that does not cover the spectacle second');
});

test('display tracking: a headline-size text on a product surface is the product type, not copy', () => {
  const text = { text: 'Events today', box: [300, 300, 400, 120], fontPx: 100, family: 'inter', weight: 700, trackingEm: 0, caps: false, color: [20, 20, 30, 1], block: 0, chrome: false };
  const surface = { tag: 'div', p: -1, box: [200, 200, 800, 400], op: 1, bg: [40, 40, 50, 1], image: false, border: { l: [0, null], r: [0, null], t: [0, null], b: [0, null] }, radius: 16, shadow: false, decorative: false };
  const sample = (boxes) => ({ t: 1, w: 1920, h: 1080, accent: null, texts: [text], blocks: [{ box: text.box }], boxes });
  assert.equal(displayTracking([sample([])]).length, 1);
  assert.equal(displayTracking([sample([surface])]).length, 0);
});

test('anticipation: an ambient looping streak is no move that needs a wind-up; the entrance beside it is judged instead', () => {
  const rows = (xs, y) => xs.map((x) => [x, y, 100, 100, 1, 1]);
  const streak = rows([0, 60, 120, 180, 240, 300, 360, 420, 480, 540, 600], 800);
  const winds = rows([100, 92, 150, 250, 350, 400, 400, 400, 400, 400, 400], 300);
  const flat = rows([100, 150, 200, 250, 300, 350, 400, 400, 400, 400, 400], 300);
  const loop = [{ label: 'el0', looping: true }];
  const run = (tracks, records) => anticipation(boxMotion(frame(tracks)).runs, 0.1, [0, 1], records);
  assert.equal(run([streak, winds], []).length, 1, 'with no loop known, the louder streak is the hero and has no wind-up');
  assert.deepEqual(run([streak, winds], loop), [], 'the entrance winds up; the looping streak is ambient');
  assert.equal(run([streak, flat], loop).length, 1, 'an entrance with no wind-up still fires beside a streak');
});
