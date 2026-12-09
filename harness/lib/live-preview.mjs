// Live render state feed for Studio's AE-style RAM preview monitor.
// Writes throttled atomic JSON to out/<film>.live.json pointing at frames render-page.mjs already captured.
import fs from 'node:fs';
import path from 'node:path';
import { writeFileAtomic } from './atomic-write.mjs';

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
  try {
    return JSON.parse(fs.readFileSync(liveStatePath(film, root), 'utf8'));
  } catch { return null; }
}

/** Creates a throttled live preview tracker for one render pass. */
export function createLiveTracker({ film, page, root, fps, from, dur, totalFrames, totalSub, tmpDir, ext, subframeStart, minIntervalMs = DEFAULT_INTERVAL_MS }) {
  const startedAt = Date.now();
  let doneSub = 0;
  let lastWrite = 0;
  let lastFrame = null;
  let maxFrame = 0;

  const base = { pid: process.pid, film, page, fps, from, dur, totalFrames, totalSub, startedAt };
  const push = (extra) => {
    lastWrite = Date.now();
    writeLiveState(film, root, { ...base, doneSub, latestFrame: lastFrame, ...extra });
  };

  return {
    start() {
      push({ state: 'capturing', frameIndex: 0, pct: 0 });
    },
    onResumed(subCount) {
      doneSub += Math.max(0, subCount);
    },
    onSubframe(frameIndex) {
      doneSub += 1;
      maxFrame = Math.max(maxFrame, frameIndex);
      const now = Date.now();
      if (now - lastWrite < minIntervalMs && doneSub < totalSub) return;
      const idx = subframeStart?.[frameIndex] ?? frameIndex;
      lastFrame = path.join(tmpDir, `f${String(idx).padStart(6, '0')}.${ext}`);
      const pct = totalSub > 0 ? Math.min(100, Math.round((100 * doneSub) / totalSub)) : 0;
      push({ state: 'capturing', frameIndex: maxFrame, pct });
    },
    encoding() {
      push({ state: 'encoding', frameIndex: Math.max(0, totalFrames - 1), pct: 100 });
    },
    done(outPath) {
      lastFrame = null;
      push({ state: 'done', frameIndex: Math.max(0, totalFrames - 1), pct: 100, outPath, finishedAt: Date.now() });
    },
    fail(reason) {
      push({ state: 'error', reason: String(reason || 'render failed'), finishedAt: Date.now() });
    },
  };
}
