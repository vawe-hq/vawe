import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const RUN_DIR = /^\d{4}-\d{2}-\d{2}T[\d-]+Z$/;

/** The run directory names to delete: every timestamped name but the newest `keep`. Any other name (latest.json) is never returned. Pure. */
export function oldRuns(names, keep) {
  const runs = names.filter((n) => RUN_DIR.test(n)).sort();
  return runs.slice(0, Math.max(0, runs.length - keep));
}

/** '2/6' as { index: 2, total: 6 }; no value is the whole run. Null when it is not k/n with 1 <= k <= n. Pure. */
export function parseShard(text) {
  if (text === undefined) return { index: 1, total: 1 };
  const [, index, total] = (/^([1-9]\d*)\/([1-9]\d*)$/.exec(text) ?? []).map(Number);
  return index <= total ? { index, total } : null;
}

/** Every total-th item from the index-th, so the slow neighbours of a list land in different shards. Pure. */
export const shardOf = (items, { index, total }) => items.filter((_, i) => i % total === index - 1);

/** Films whose shaders cost 3 to 10 s a frame when WebGL is drawn on the CPU (measured on an M-series Mac, more on a CI machine). */
export const SHADER_FILMS = ['films/examples/moth-photogram/page.html', 'films/examples/tracking-hud/page.html'];

/** Deletes the old run directories directly under `runsDir`. Returns the names deleted. */
export function pruneRuns(runsDir, keep) {
  const dirs = fs.readdirSync(runsDir, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name);
  const old = oldRuns(dirs, keep);
  for (const name of old) fs.rmSync(path.join(runsDir, name), { recursive: true, force: true });
  return old;
}

/** The pages git tracks: e2e checks the framework, so a person's untracked work-in-progress film is not rendered. Pure given `tracked`. */
export const trackedPages = (pages, tracked) => (tracked === null ? pages : pages.filter((p) => tracked.has(p.split(path.sep).join('/'))));

/** The set of files git tracks under `dirs`, relative to `root`; null when git is missing or fails. */
export function trackedFiles(root, dirs) {
  try { return new Set(execFileSync('git', ['ls-files', '-z', '--', ...dirs], { cwd: root, encoding: 'utf8' }).split('\0').filter(Boolean)); } catch { return null; }
}
