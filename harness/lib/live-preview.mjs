// How far a render is, for the studio's monitor: throttled atomic JSON in out/<film>.live.json.
import fs from 'node:fs';
import path from 'node:path';
import { writeFileAtomic } from './atomic-write.mjs';
import { readJson } from './read-json.mjs';

const DEFAULT_INTERVAL_MS = 200;

/** Path to the live render telemetry file for `film`. */
export const liveStatePath = (film, root = process.cwd()) => path.join(root, 'out', `${film}.live.json`);

/** Atomically writes live render state; never throws so telemetry can never break a render. */
export function writeLiveState(film, root, state) {
  if (!film || !root) return false;
  try {
    const file = liveStatePath(film, root);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    writeFileAtomic(file, `${JSON.stringify({ ...state, updatedAt: Date.now() })}\n`);
    return true;
  } catch { return false; }
}

/** Reads the current live render state for `film`, or null when absent or unreadable. */
export function readLiveState(film, root = process.cwd()) {
  return readJson(liveStatePath(film, root));
}

/** The progress of one render: start(), onFrames(done) as the engine reports it, then done(outPath) or fail(reason). */
export function createLiveTracker({ film, page, root, fps, from, dur, totalFrames, minIntervalMs = DEFAULT_INTERVAL_MS }) {
  const base = { pid: process.pid, film, page, fps, from, dur, totalFrames, startedAt: Date.now() };
  let lastWrite = 0;
  const push = (state) => { lastWrite = Date.now(); writeLiveState(film, root, { ...base, ...state }); };
  return {
    start: () => push({ state: 'rendering', frameIndex: 0, pct: 0 }),
    onFrames(done) {
      if (Date.now() - lastWrite < minIntervalMs && done < totalFrames) return;
      push({ state: 'rendering', frameIndex: Math.max(0, done - 1), pct: totalFrames > 0 ? Math.min(100, Math.round((100 * done) / totalFrames)) : 0 });
    },
    done: (outPath) => push({ state: 'done', frameIndex: Math.max(0, totalFrames - 1), pct: 100, outPath, finishedAt: Date.now() }),
    fail: (reason) => push({ state: 'error', reason: String(reason || 'render failed'), finishedAt: Date.now() }),
  };
}
