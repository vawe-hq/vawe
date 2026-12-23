#!/usr/bin/env node
// harness/media/motion-profile.mjs: fast 30/60 fps motion velocity curve extractor and comparator.
//   node harness/media/motion-profile.mjs <video.mp4> [--fps 30] [--vs <ref.mp4>]
import { isMain } from '../lib/is-main.mjs';
import { spawnSync } from 'node:child_process';
import { probeDuration } from '../lib/media-probe.mjs';
import { analyzeMotionProfile, compareMotionProfiles } from '../lib/motion-curve.mjs';

/** Extracts frame-to-frame motion energy `[{ t, v }]` at `fps` via downscaled luminance difference. */
export function extractMotionCurve(video, { fps = 30 } = {}) {
  const r = spawnSync('ffmpeg', [
    '-v', 'error', '-i', video, '-an',
    '-vf', `fps=${fps},scale=160:-2,format=gray,tblend=all_mode=difference,signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-`,
    '-f', 'null', '-',
  ], { encoding: 'utf8', maxBuffer: 1 << 25 });
  if (r.status !== 0) throw new Error(`ffmpeg motion curve failed on ${video}: ${String(r.stderr || '').trim()}`);
  const samples = [];
  let t = null;
  for (const line of String(r.stdout || '').split('\n')) {
    const mt = /pts_time:([\d.]+)/.exec(line);
    if (mt) t = Number(mt[1]);
    const mv = /YAVG=([\d.]+)/.exec(line);
    if (mv && t !== null) {
      samples.push({ t, v: Number(mv[1]) / 255 });
      t = null;
    }
  }
  return samples;
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2);
  const flag = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const valued = new Set(['--fps', '--vs']);
  const video = argv.find((a, i) => !a.startsWith('--') && !valued.has(argv[i - 1]));
  if (!video) { console.error('usage: node harness/media/motion-profile.mjs <video.mp4> [--fps 30] [--vs <ref.mp4>]'); process.exit(2); }
  const fps = Number(flag('--fps')) || 30;
  const vs = flag('--vs');
  const ours = extractMotionCurve(video, { fps });
  if (vs) {
    const ref = extractMotionCurve(vs, { fps });
    const dur = Math.min(probeDuration(video), probeDuration(vs));
    const cmp = compareMotionProfiles(ours, ref, dur);
    console.log(`motion parity: corr ${cmp.corr.toFixed(3)} · peak error ${cmp.peakErrorMs ?? '-'} ms · dead holds ours=${cmp.deadHoldsOurs} ref=${cmp.deadHoldsRef}`);
    if (cmp.worstWindows.length) console.log(`  worst motion windows: ${cmp.worstWindows.map((w) => `${w.t}s (err ${w.err})`).join(', ')}`);
  } else {
    const summary = analyzeMotionProfile(ours);
    console.log(`motion profile: ${ours.length} samples @ ${fps} fps · ${summary.peakCount} velocity peaks · ${summary.deadHolds.length} dead hold(s)`);
  }
}
