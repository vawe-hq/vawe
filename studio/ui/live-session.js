// studio/ui/live-session.js: the live edit loop. A change reaches the running page at once (live-edit.js), then
// waits for a quiet moment, then one write goes to the file through /api/edit (so Undo and Redo work). The
// iframe is never reloaded: the server answer is adopted and the rows are rebuilt from the page that is running.
import { applyOffsetLive, applyTimingLive, mergeEdits, planTiming } from './live-edit.js';

const DEBOUNCE_MS = 400;
export const QUIET_BEFORE_MS = 2500;
export const QUIET_AFTER_MS = 1500;

function planItem(rows, item) {
  if (item.kind === 'raw') return { edits: item.edits };
  const row = rows.find((r) => r.id === item.rowId);
  if (!row) return { error: 'the row is gone' };
  if (item.kind === 'key') {
    const edits = row.keys[item.idx]?.move?.(item.t);
    return edits?.length ? { edits } : { error: 'no literal offset for this keyframe' };
  }
  return planTiming(rows, row, item.field, item.value);
}

/**
 * host: { S, api, say, adopt, rebuild, repaint, remount }. S.rows is the current rows, S.data the page,
 * S.quietUntil the time until which a file watcher event must not reload the frame.
 */
export function createLiveSession(host) {
  const { S, api, say } = host;
  const pending = new Map();
  let timer = 0;
  let chain = Promise.resolve();
  let lastWhy = '';

  const rowOf = (row) => S.rows.find((r) => r.id === row.id) ?? row;
  const refuse = (why) => {
    if (why !== lastWhy) say(why, true);
    lastWhy = why;
    return why;
  };

  async function write(items) {
    const plans = items.map((item) => planItem(S.rows, item));
    const bad = plans.find((p) => p.error);
    if (bad) { say(bad.error, true); return; }
    const merged = mergeEdits(plans.map((p) => p.edits));
    if (merged.error) { say(merged.error, true); await host.remount(); return; }
    S.quietUntil = Date.now() + QUIET_BEFORE_MS;
    const res = await api('/api/edit', { edits: merged.edits, path: S.data.path });
    if (!res.ok) { say(res.error, true); await host.remount(); return; }
    host.adopt(res);
    host.rebuild();
    S.quietUntil = Date.now() + QUIET_AFTER_MS;
    say('saved');
  }

  function flush() {
    clearTimeout(timer);
    timer = 0;
    const items = [...pending.values()];
    pending.clear();
    if (items.length) chain = chain.then(() => write(items)).catch((e) => say(String(e.message || e), true));
    return chain;
  }

  function queue(item, final) {
    pending.set(item.id, item);
    S.quietUntil = Date.now() + QUIET_BEFORE_MS;
    clearTimeout(timer);
    if (final) return flush();
    timer = setTimeout(flush, DEBOUNCE_MS);
    return chain;
  }

  /** Sets delay, duration (seconds) or easing (CSS text) of one animation row. Returns the reason when the source has no literal, else null. */
  function setTiming(row, field, value, final) {
    const r = rowOf(row);
    const plan = planTiming(S.rows, r, field, value);
    if (plan.error) return refuse(plan.error);
    lastWhy = '';
    applyTimingLive(plan.rows, { [field]: value });
    host.repaint();
    queue({ id: `${r.id}:${field}`, kind: 'timing', rowId: r.id, field, value }, final);
    return null;
  }

  /** Moves one keyframe to time `t` (seconds). */
  function setKeyTime(row, idx, t, final) {
    const r = rowOf(row);
    if (!r.keys[idx]?.move) return refuse('no literal offset for this keyframe');
    lastWhy = '';
    if (!r.timing) {
      r.keys[idx].t = Math.max(0, t);
      host.repaint();
      queue({ id: `${r.id}#${idx}`, kind: 'key', rowId: r.id, idx, t: r.keys[idx].t }, final);
      return null;
    }
    const offset = applyOffsetLive(r, idx, (t - r.timing.delay.value) / r.timing.duration.value);
    if (offset == null) return refuse('this animation is not running in the page');
    host.repaint();
    queue({ id: `${r.id}#${idx}`, kind: 'key', rowId: r.id, idx, t: r.keys[idx].t }, final);
    return null;
  }

  /** Writes source edits at once, without a live step (an audio cue start). */
  function writeNow(edits) {
    if (!edits?.length) return refuse('no literal for this in the source');
    chain = chain.then(() => write([{ id: 'raw', kind: 'raw', edits }])).catch((e) => say(String(e.message || e), true));
    return null;
  }

  return { setTiming, setKeyTime, writeNow, flush, rowOf, pendingCount: () => pending.size };
}
