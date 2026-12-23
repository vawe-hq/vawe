import { spawnSync } from 'node:child_process';

/** The [key, value] pairs of `ffprobe -of default=noprint_wrappers=1`, in order. ffprobe ends each line with CRLF on Windows. Pure. */
export const probeEntries = (stdout) => String(stdout).trim().split(/\r?\n/).filter(Boolean).map((l) => l.split('='));

/** Reads media duration in seconds via ffprobe, or returns `fallback` when missing or unreadable. */
export function mediaDuration(file, fallback = null) {
  const r = spawnSync('ffprobe', ['-v', 'error', '-show_entries', 'format=duration', '-of', 'csv=p=0', file], { encoding: 'utf8' });
  const n = parseFloat(r.stdout);
  return Number.isFinite(n) && n > 0 ? n : fallback;
}

/** Seconds one frame of the primary video stream lasts, or null when unreadable. */
export function frameSeconds(file) {
  const r = spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=avg_frame_rate', '-of', 'csv=p=0', file], { encoding: 'utf8' });
  const [frames, seconds] = (r.stdout || '').trim().split('/').map(Number);
  return frames > 0 && seconds > 0 ? seconds / frames : null;
}

/** Returns true when `file` contains at least one audio stream. */
export function hasAudioStream(file) {
  const r = spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'a:0', '-show_entries', 'stream=codec_type', '-of', 'csv=p=0', file], { encoding: 'utf8' });
  return (r.stdout || '').trim() !== '';
}

/** Reads `{ width, height }` of the primary video stream via ffprobe, or returns null when unreadable. */
export function mediaDims(file) {
  const r = spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', file], { encoding: 'utf8' });
  const [width, height] = (r.stdout || '').trim().split(',').map(Number);
  return Number.isFinite(width) && width > 0 && Number.isFinite(height) && height > 0 ? { width, height } : null;
}
