// studio/ui/live-edit.js: one edit of an animation, in two places. `applyTimingLive` and `applyOffsetLive` change
// the running page at once (Animation.updateTiming, effect.setKeyframes), so the frame updates while you drag;
// `planTiming` and `mergeEdits` build the matching source edits that the server writes when you let go.
// A row is a page-model animation row: { animation, span, keys, timing: {delay, duration, easing} }.

const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

/** Why a field has no source literal to write, in a few words for the Inspector. */
export function whyReadOnly(row, field) {
  if (/^computed/.test(row.source || '')) return 'computed in the page script, so there is no literal to write';
  if (/^element\.animate/.test(row.source || '')) return `no literal ${field} in the element.animate call`;
  return `no ${field} in the CSS rule of this animation`;
}

/** Merges edit lists into one, dropping repeats of the same edit and refusing two different edits of one range. Pure. */
export function mergeEdits(lists) {
  const byStart = new Map();
  for (const e of lists.flat()) {
    const have = byStart.get(`${e.start}:${e.end}`);
    if (have && have.text !== e.text) return { error: 'two edits want the same text range' };
    byStart.set(`${e.start}:${e.end}`, e);
  }
  return { edits: [...byStart.values()].sort((a, b) => a.start - b.start) };
}

/** The source edits that set `field` of `row` to `value`, and every row that reads the same literal (a CSS rule or an animate() call in a loop). Pure. */
export function planTiming(rows, row, field, value) {
  const edits = row.timing?.[field]?.set?.(value) ?? null;
  if (!edits?.length) return { error: whyReadOnly(row, field) };
  const same = rows.filter((r) => r === row || r.timing?.[field]?.set?.(value)?.[0]?.start === edits[0].start);
  return { edits, rows: same };
}

/** Sets delay, duration and/or easing (seconds, CSS text) on the live animations of `rows`, and moves the rows' own numbers to match. */
export function applyTimingLive(rows, patch) {
  for (const row of rows) {
    const eff = row.animation?.effect;
    if (!eff) continue;
    const oldDelay = row.timing.delay.value, oldDur = row.timing.duration.value;
    const delay = patch.delay ?? oldDelay, dur = Math.max(0.001, patch.duration ?? oldDur);
    const live = {};
    if (patch.delay != null) live.delay = delay * 1000;
    if (patch.duration != null) live.duration = dur * 1000;
    if (patch.easing != null) live.easing = patch.easing;
    eff.updateTiming(live);
    const runs = oldDur > 0 ? (row.span[1] - row.span[0]) / oldDur : 1;
    for (const k of row.keys) k.t = delay + ((k.t - oldDelay) / oldDur) * dur;
    row.span = [delay, delay + dur * runs];
    row.timing.delay.value = delay;
    row.timing.duration.value = dur;
    if (patch.easing != null && row.timing.easing) row.timing.easing.value = patch.easing;
  }
}

/** The index in the live keyframe list of the key at `offset`: the same index for element.animate, the nearest offset for CSS. */
function liveIndex(kfs, row, keyIdx, offset) {
  if (kfs.length === row.keys.length && !String(row.source).startsWith('@keyframes')) return keyIdx;
  let best = 0;
  kfs.forEach((k, i) => { if (Math.abs(k.computedOffset - offset) < Math.abs(kfs[best].computedOffset - offset)) best = i; });
  return best;
}

/** Moves one keyframe of the live animation to `offset` (0 to 1), kept between its neighbours. Returns the offset used, or null. */
export function applyOffsetLive(row, keyIdx, offset) {
  const eff = row.animation?.effect;
  if (!eff) return null;
  const delay = row.timing.delay.value, dur = row.timing.duration.value;
  const kfs = eff.getKeyframes();
  const i = liveIndex(kfs, row, keyIdx, (row.keys[keyIdx].t - delay) / dur);
  const lo = i > 0 ? kfs[i - 1].computedOffset : 0, hi = i < kfs.length - 1 ? kfs[i + 1].computedOffset : 1;
  const next = clamp(offset, lo, hi);
  kfs[i].offset = next;
  for (const k of kfs) delete k.computedOffset;
  eff.setKeyframes(kfs);
  row.keys[keyIdx].t = delay + next * dur;
  return next;
}
