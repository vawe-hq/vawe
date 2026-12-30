import test from 'node:test';
import assert from 'node:assert/strict';
import { BANDS, soundLevels, soundAt } from '../../core/beats/levels.js';

const RATE = 22050;
/** 2 s: silence, then at 0.5 s a 60 Hz tone, then at 1.25 s a 6000 Hz tone. */
const track = Float32Array.from({ length: RATE * 2 }, (_, i) => {
  const t = i / RATE;
  if (t < 0.5) return 0;
  return 0.6 * Math.sin(2 * Math.PI * (t < 1.25 ? 60 : 6000) * t);
});
const levels = soundLevels(track, RATE);
const read = (t) => Object.fromEntries(BANDS.map((band, i) => [band, soundAt(levels, t)[i]]));

test('a low tone moves bass and not treble, a high tone the other way round', () => {
  assert.ok(read(1).bass > 0.9 && read(1).treble < 0.1, JSON.stringify(read(1)));
  assert.ok(read(1.9).treble > 0.9 && read(1.9).bass < 0.1, JSON.stringify(read(1.9)));
});

test('hit is high where the sound starts and low while it holds', () => {
  assert.ok(read(0.55).hit > 0.6, JSON.stringify(read(0.55)));
  assert.ok(read(1.2).hit < 0.2, JSON.stringify(read(1.2)));
});

test('silence is 0, every value is 0 to 1, and any second reads the same in any order', () => {
  assert.deepEqual(soundAt(levels, 0.2), [0, 0, 0, 0]);
  assert.deepEqual(soundAt(levels, -1), [0, 0, 0, 0]);
  assert.deepEqual(soundAt(levels, 99), [0, 0, 0, 0]);
  for (const band of BANDS) assert.ok(levels[band].every((v) => v >= 0 && v <= 1), band);
  const first = soundAt(levels, 0.77);
  soundAt(levels, 1.9);
  assert.deepEqual(soundAt(levels, 0.77), first);
  assert.deepEqual(soundLevels(new Float32Array(RATE), RATE).hit.filter(Boolean), []);
});

test('a track with no samples stops with a reason', () => assert.throws(() => soundLevels([], RATE), /no samples/));
