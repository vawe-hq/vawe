// core/beats/levels.js: a track as four short lists of numbers from 0 to 1, so a picture can move with the sound.
//
//   const levels = soundLevels(samples, sampleRate);        // once: `vawe sound <track> --levels <file.json>`, or in a browser
//   const [level, bass, treble, hit] = soundAt(levels, t);  // any second, in any order
//
// Pure maths, no I/O. The rise and fall of each list is worked out here, over the whole track, so a frame never needs
// the frame before it.
export const BANDS = ['level', 'bass', 'treble', 'hit'];

const BASS_HZ = 150, TREBLE_HZ = 3000, WINDOW_S = 0.05, FALL_S = 0.18, HIT_FALL_S = 0.24, TRAIL = 6;

function lowPass(samples, sampleRate, hz) {
  const k = 1 - Math.exp((-2 * Math.PI * hz) / sampleRate);
  const out = new Float32Array(samples.length);
  for (let i = 0, a = 0, b = 0; i < samples.length; i++) { a += k * (samples[i] - a); b += k * (a - b); out[i] = b; }
  return out;
}

function windowLoudness(samples, sampleRate, rate, count) {
  const half = Math.round((WINDOW_S * sampleRate) / 2);
  return Array.from({ length: count }, (_, frame) => {
    const middle = Math.round((frame / rate) * sampleRate);
    const from = Math.max(0, middle - half), to = Math.min(samples.length, middle + half);
    let sum = 0;
    for (let i = from; i < to; i++) sum += samples[i] * samples[i];
    return to > from ? Math.sqrt(sum / (to - from)) : 0;
  });
}

/** Parts of `loudest`, the value that 19 of 20 frames stay under, so one loud crack does not make the rest small. */
function toShare(list, floor) {
  const loudest = [...list].sort((a, b) => a - b)[Math.floor(0.95 * (list.length - 1))];
  return loudest > floor ? list.map((v) => Math.min(1, v / loudest)) : list.map(() => 0);
}

function slowFall(list, rate, seconds) {
  const keep = Math.exp(-1 / (rate * seconds));
  let last = 0;
  return list.map((v) => (last = Math.max(v, last * keep)));
}

const rises = (list) => list.map((v, i) => {
  const before = list.slice(Math.max(0, i - TRAIL), i);
  return before.length ? Math.max(0, v - before.reduce((a, b) => a + b, 0) / before.length) : v;
});

const SILENT = 1e-4;
const short = (list) => list.map((v) => Math.round(v * 100) / 100);

/** soundLevels(samples, sampleRate, { rate }) -> { rate, level, bass, treble, hit }. `rate` is values per second. */
export function soundLevels(samples, sampleRate, { rate = 30 } = {}) {
  if (!samples?.length) throw new Error('soundLevels: the track has no samples');
  const count = Math.max(2, Math.ceil((samples.length / sampleRate) * rate) + 1);
  const loud = (s) => windowLoudness(s, sampleRate, rate, count);
  const all = loud(samples);
  const under = lowPass(samples, sampleRate, TREBLE_HZ);
  const falling = (list, seconds = FALL_S) => short(slowFall(toShare(list, SILENT), rate, seconds));
  return {
    rate,
    level: falling(all),
    bass: falling(loud(lowPass(samples, sampleRate, BASS_HZ))),
    treble: falling(loud(samples.map((v, i) => v - under[i]))),
    hit: falling(rises(all), HIT_FALL_S),
  };
}

/** soundAt(levels, t) -> [level, bass, treble, hit] at second t, blended between two values. 0 outside the track. */
export function soundAt(levels, t) {
  const at = t * levels.rate, i = Math.floor(at);
  return BANDS.map((band) => {
    const a = levels[band][i], b = levels[band][i + 1];
    return a === undefined ? 0 : a + ((b ?? 0) - a) * (at - i);
  });
}
