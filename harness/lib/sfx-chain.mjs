// The ffmpeg audio filter that trims, beat-stretches (pitch kept), frequency-tunes, pitches, fades and levels one sound effect.
const RATE = 44100;
export const TEMPO_RANGE = [0.25, 4];
// ffmpeg knows an mp3 by its run of frames: under about 0.1 s it can refuse the file it just wrote.
export const SHORTEST_FILE_S = 0.2;

const round4 = (n) => Number(n.toFixed(4));

/** The playback rate of a pitch shift in semitones: +12 is twice as fast and an octave up. */
export const pitchRate = (semitones) => 2 ** (semitones / 12);

/** Chained pitch-preserving ffmpeg atempo filters for `rate` in [0.25, 4]. Pure. */
export function tempoChain(rate) {
  if (!(rate >= TEMPO_RANGE[0] && rate <= TEMPO_RANGE[1])) {
    throw new Error(`beat stretch ratio ${round4(rate)}x is outside ${TEMPO_RANGE[0]} to ${TEMPO_RANGE[1]}: trim the clip closer to the beat first`);
  }
  if (Math.abs(rate - 1) < 1e-4) return [];
  if (rate < 0.5) return ['atempo=0.5', `atempo=${round4(rate / 0.5)}`];
  if (rate > 2) return ['atempo=2', `atempo=${round4(rate / 2)}`];
  return [`atempo=${round4(rate)}`];
}

/** Exact atempo factor to fit `sourceDur` seconds into `targetDur` seconds while keeping pitch. Pure. */
export function beatStretchRate(sourceDur, targetDur) {
  if (!(targetDur > 0)) throw new Error(`--dur must be positive seconds, got ${targetDur}`);
  if (!(sourceDur > 0)) throw new Error(`source duration must be positive, got ${sourceDur}`);
  const rate = sourceDur / targetDur;
  tempoChain(rate);
  return round4(rate);
}

/** The seconds a clip of `dur` takes after trim `[from, to]`, pitch shift, and optional beat-fit `dur`. */
export function lengthAfter(dur, { from = 0, to = null, pitch = 0, dur: targetDur = null } = {}) {
  const kept = Math.max(0, (to ?? dur) - from);
  if (targetDur != null) {
    if (!(targetDur > 0)) throw new Error(`--dur must be positive seconds, got ${targetDur}`);
    return targetDur;
  }
  return kept / pitchRate(pitch);
}

/**
 * The audio filter chain, or an Error naming the option:
 * { from, to, dur, pitch, hp, lp, fadeIn, fadeOut, gain } with unset ones left out. Pure.
 */
export function sfxFilter(opts, dur) {
  const { from = 0, to = null, dur: targetDur = null, pitch = 0, hp = 0, lp = 0, fadeIn = 0, fadeOut = 0, gain = 0 } = opts;
  if (to !== null && !(to > from)) throw new Error(`--trim ends at ${to} s, not after its start ${from} s`);
  if (from >= dur) throw new Error(`--trim starts at ${from} s, but the file is ${dur.toFixed(2)} s long`);
  const kept = Math.max(0, (to ?? dur) - from);
  const out = lengthAfter(dur, opts);
  if (fadeIn + fadeOut > out) throw new Error(`the fades (${fadeIn + fadeOut} s) are longer than the clip (${out.toFixed(2)} s)`);
  const chain = [];
  if (from > 0 || to !== null) chain.push(`atrim=start=${from}${to !== null ? `:end=${to}` : ''}`, 'asetpts=PTS-STARTPTS');
  if (pitch !== 0) chain.push(`asetrate=${Math.round(RATE * pitchRate(pitch))}`, `aresample=${RATE}`);
  if (targetDur !== null) {
    const pitchedDur = kept / pitchRate(pitch);
    const stretch = tempoChain(beatStretchRate(pitchedDur, targetDur));
    if (stretch.length) chain.push(...stretch, 'asetpts=PTS-STARTPTS');
  }
  if (hp > 0) chain.push(`highpass=f=${Math.round(hp)}`);
  if (lp > 0) chain.push(`lowpass=f=${Math.round(lp)}`);
  if (fadeIn > 0) chain.push(`afade=t=in:st=0:d=${fadeIn}`);
  if (fadeOut > 0) chain.push(`afade=t=out:st=${round4(out - fadeOut)}:d=${fadeOut}`);
  if (gain !== 0) chain.push(`volume=${gain}dB`);
  if (out < SHORTEST_FILE_S) chain.push(`apad=whole_dur=${SHORTEST_FILE_S}`);
  return chain.length ? chain.join(',') : 'anull';
}

/**
 * Coarse spectral centroid in Hz from mono PCM samples (uses zero-crossing + derivative energy estimator,
 * zero dependencies, fast and deterministic for before/after stretch frequency checks). Pure.
 */
export function spectralCentroidHz(pcm, rate) {
  if (!pcm || pcm.length < 4 || !(rate > 0)) return 0;
  let energy = 0;
  let diffEnergy = 0;
  for (let i = 1; i < pcm.length; i++) {
    const v = pcm[i];
    const dv = v - pcm[i - 1];
    energy += v * v;
    diffEnergy += dv * dv;
  }
  if (energy <= 1e-12) return 0;
  const omega = Math.sqrt(Math.min(4, diffEnergy / energy));
  return Math.round((omega * rate) / (2 * Math.PI));
}
