// Shared ffprobe media duration helper (one owner, reused by sfx.mjs, contact-sheet.mjs, page-audio.mjs).
import { spawnSync } from 'node:child_process';

/** Duration of an audio or video file in seconds; throws when ffprobe cannot read it. */
export function probeDuration(file) {
  const r = spawnSync('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', file], { encoding: 'utf8' });
  const d = parseFloat(r.stdout);
  if (!(d > 0)) throw new Error(`cannot read the duration of ${file}`);
  return d;
}
