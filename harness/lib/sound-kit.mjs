// <audio data-sfx="name">: a sound by name, from the film's own assets/sfx/, then the page's <meta name="sounds"> folder, then the kit in sounds/.
import fs from 'node:fs';
import path from 'node:path';
import { editDistance } from '../cli/parse.mjs';
import { loadIndex } from './sound-index.mjs';

const AUDIO_FILE = /\.(mp3|wav|m4a|ogg|flac|aiff?|aac|opus)$/i;
const SUGGESTED = 5;

export const soundName = (file) => path.parse(file).name;

const filesIn = (dir) => (fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => AUDIO_FILE.test(f)).sort().map((f) => path.join(dir, f)) : []);

/** { file, sync } for `name`, or null. A file of the person's own has no sync. */
export function findSound(name, folders, root) {
  for (const dir of folders) {
    const file = filesIn(dir).find((f) => soundName(f) === name);
    if (file) return { file, sync: null };
  }
  const row = loadIndex(root).effects.find((e) => soundName(e.file) === name);
  return row ? { file: path.join(root, row.file), sync: row.sync ?? null } : null;
}

/** The names nearest to `name`: most words in common first, then the fewest letter changes. */
export function closestNames(name, folders, root) {
  const words = new Set(name.toLowerCase().split('-'));
  const names = new Set([...folders.flatMap(filesIn), ...loadIndex(root).effects.map((e) => e.file)].map(soundName));
  const shared = (other) => other.split('-').filter((w) => words.has(w)).length;
  return [...names]
    .map((n) => [n, shared(n), editDistance(name, n)])
    .sort((a, b) => b[1] - a[1] || a[2] - b[2] || a[0].localeCompare(b[0]))
    .slice(0, SUGGESTED)
    .map(([n]) => n);
}
