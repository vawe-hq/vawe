// Cue levels read against each other. A loudness number alone is moved by one uniform data-gain shift; the balance of the cues is not.
// A cue is { name, at, peakDb, gain, gainSet } (gainSet: the page wrote data-gain; defaultGain: the voice's default).
import LIMITS from '../../taste/build/limits.json' with { type: 'json' };

const LEVEL = LIMITS['sound-level'];

const median = (xs) => xs.slice().sort((a, b) => a - b)[Math.floor((xs.length - 1) / 2)];

/** The cues more than the limit above or below the median cue, each with its distance in dB. [] for fewer than 2 cues. */
export function outlierCues(cues) {
  if (cues.length < 2) return [];
  const mid = median(cues.map((c) => c.peakDb));
  return cues.map((c) => ({ ...c, delta: c.peakDb - mid })).filter((c) => Math.abs(c.delta) > LEVEL.cue_peak_over_median_db);
}

/** The shift in dB, when 2 or more cues all carry data-gain and sit the same distance from their voice defaults, else null. */
export function uniformShift(cues) {
  const set = cues.filter((c) => c.gainSet);
  if (set.length < 2 || set.length < cues.length) return null;
  const offsets = set.map((c) => c.gain - c.defaultGain);
  const mid = median(offsets);
  const same = offsets.every((o) => Math.abs(o - mid) <= LEVEL.cue_shift_tol_db);
  return same && Math.abs(mid) >= LEVEL.cue_shift_min_db ? Math.round(mid) : null;
}

const COLLIDE_S = 0.08;
const CUT_HIT_S = 0.45;
const RISER_RE = /riser|swell|buildup/i;

/** Pairs of non-riser SFX cues starting within `windowS` of each other (accidental same-frame double hits). Pure. */
export function collidingCues(cues, windowS = COLLIDE_S) {
  const sorted = [...cues].sort((a, b) => a.at - b.at);
  const out = [];
  for (let i = 0; i < sorted.length - 1; i++) {
    const [a, b] = [sorted[i], sorted[i + 1]];
    if (b.at - a.at > windowS) continue;
    if (RISER_RE.test(a.name) || RISER_RE.test(b.name)) continue;
    out.push([a, b]);
  }
  return out;
}

/** Advice line when every cut in a 4+ cut film carries an SFX cue (mickey-mousing), else null. Pure. */
export function mickeyMouseWarning(cues, cutTimes = []) {
  if (cutTimes.length < 4 || cues.length < cutTimes.length) return null;
  const scored = cutTimes.filter((ct) => cues.some((c) => Math.abs(c.at - ct) <= CUT_HIT_S)).length;
  if (scored / cutTimes.length <= 0.85) return null;
  return `${scored} of ${cutTimes.length} cuts carry an SFX cue (mickey-mousing): leave 1 or 2 cuts silent so the spectacle and key handoffs land harder (taste/craft/sound.md)`;
}

/** The advice lines for the balance of a mix: outliers, uniform shifts, same-frame collisions, and optional cut-density check. */
export function balanceLines(cues, cutTimes = []) {
  const lines = outlierCues(cues).map((c) => {
    const db = Math.round(Math.abs(c.delta));
    return `cue "${c.name}" at ${c.at} s peaks ${db} dB ${c.delta > 0 ? 'above' : 'below'} the rest (${Math.round(c.peakDb)} vs ${Math.round(c.peakDb - c.delta)} dB): ${c.delta > 0 ? 'lower' : 'raise'} its data-gain by ${db}`;
  });
  for (const [a, b] of collidingCues(cues)) {
    lines.push(`cues "${a.name}" (${a.at} s) and "${b.name}" (${b.at} s) collide within ${Math.round((b.at - a.at) * 1000)} ms: offset one or cut the duplicate (taste/craft/sound.md)`);
  }
  const mm = mickeyMouseWarning(cues, cutTimes);
  if (mm) lines.push(mm);
  const shift = uniformShift(cues);
  if (shift !== null) lines.push(`all ${cues.length} cues carry data-gain ${shift > 0 ? '+' : '-'}${Math.abs(shift)} dB from their voice defaults: a shift on every cue moves the loudness and leaves the balance as it was. Remove the data-gain; change one cue only when it is out of balance with the others`);
  return lines;
}
