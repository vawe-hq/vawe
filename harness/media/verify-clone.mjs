#!/usr/bin/env node
// harness/media/verify-clone.mjs: 5-axis objective video clone verifier.
// Scores `<ours.mp4>` vs `<ref.mp4>` across:
//   1) Perceptual Stills (SSIM on mid-shot hero frames)
//   2) Motion Parity (velocity curve correlation + peak timing error in ms + dead holds)
//   3) Color & Lighting Parity (luma/saturation delta across hero frames)
//   4) Audio-Visual Beat Sync (ms offset between visual velocity peaks and ref audio onset hits)
//   5) Typography Parity (OCR word overlap when tesseract is installed)
// Usage: node harness/media/verify-clone.mjs <ours.mp4> --vs <ref.mp4> [--out verify.json]
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { probeDuration } from '../lib/media-probe.mjs';
import { compareMotionProfiles, findVelocityPeaks } from '../lib/motion-curve.mjs';
import { extractMotionCurve } from './motion-profile.mjs';
import { shotSeconds } from './compare-frames.mjs';
import { pickScenePeaks } from '../lib/study-plan.mjs';

function grabRaw(video, t, out) {
  const r = spawnSync('ffmpeg', ['-v', 'error', '-y', '-i', video, '-ss', String(t), '-frames:v', '1', '-vf', 'scale=-2:360', out], { encoding: 'utf8' });
  return r.status === 0 && fs.existsSync(out);
}

function frameSsim(a, b) {
  const r = spawnSync('ffmpeg', ['-v', 'info', '-i', a, '-i', b, '-lavfi', '[0:v][1:v]scale2ref[r][m];[r][m]ssim', '-f', 'null', '-'], { encoding: 'utf8' });
  const m = /All:([\d.]+)/.exec(String(r.stderr || ''));
  return m ? Number(m[1]) : 0;
}

function frameLumaSat(img) {
  const r = spawnSync('ffmpeg', ['-v', 'info', '-i', img, '-vf', 'signalstats,metadata=print:file=-', '-f', 'null', '-'], { encoding: 'utf8' });
  const txt = String(r.stdout || '');
  const y = /YAVG=([\d.]+)/.exec(txt);
  const s = /SATAVG=([\d.]+)/.exec(txt);
  return { y: y ? Number(y[1]) / 255 : 0.5, sat: s ? Number(s[1]) / 255 : 0.2 };
}

function audioOnsets(video) {
  const probe = spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'a:0', '-show_entries', 'stream=codec_type', '-of', 'csv=p=0', video], { encoding: 'utf8' });
  if (!String(probe.stdout || '').trim()) return [];
  const r = spawnSync('ffmpeg', [
    '-v', 'error', '-i', video, '-vn',
    '-af', 'aresample=48000,asetnsamples=4800,astats=metadata=1:reset=1,ametadata=print:key=lavfi.astats.Overall.RMS_level:file=-',
    '-f', 'null', '-',
  ], { encoding: 'utf8', maxBuffer: 1 << 24 });
  const levels = [];
  let t = null;
  for (const line of String(r.stdout || '').split('\n')) {
    const mt = /pts_time:([\d.]+)/.exec(line);
    if (mt) t = Number(mt[1]);
    const mv = /RMS_level=([-\d.]+)/.exec(line);
    if (mv && t !== null) {
      const db = Number(mv[1]);
      if (Number.isFinite(db)) levels.push({ t, db });
      t = null;
    }
  }
  const jumps = [];
  for (let i = 1; i < levels.length; i++) {
    const d = levels[i].db - levels[i - 1].db;
    if (d >= 3.5 && levels[i].db > -45) jumps.push({ t: levels[i].t, score: d });
  }
  return pickScenePeaks(jumps, { minScore: 3.5, minGapS: 0.3 });
}

function ocrWords(img) {
  const r = spawnSync('tesseract', [img, 'stdout', '--psm', '6'], { encoding: 'utf8' });
  if (r.error || r.status !== 0) return null;
  return new Set(String(r.stdout || '').toLowerCase().match(/[a-z0-9]{3,}/g) || []);
}

/** Computes a weighted 0-100 composite parity score from the 5 verification axes. Pure. */
export function compositeScore({ ssimMean, motionCorr, colorScore, beatScore, ocrScore }) {
  const parts = [
    { w: 0.32, v: ssimMean },
    { w: 0.32, v: motionCorr },
    { w: 0.16, v: colorScore },
    ...(beatScore !== null ? [{ w: 0.10, v: beatScore }] : []),
    ...(ocrScore !== null ? [{ w: 0.10, v: ocrScore }] : []),
  ];
  const wSum = parts.reduce((a, p) => a + p.w, 0);
  const val = parts.reduce((a, p) => a + p.w * p.v, 0) / Math.max(1e-6, wSum);
  return Number((val * 100).toFixed(1));
}

function measureOcrRecall(rf, of) {
  const rw = ocrWords(rf), ow = ocrWords(of);
  if (!rw || !ow || !rw.size) return null;
  let hit = 0;
  for (const w of rw) if (ow.has(w)) hit++;
  return Number((hit / rw.size).toFixed(3));
}

function measureShotRow(t, i, ref, ours, tmp, hasOcr) {
  const rf = path.join(tmp, `r${i}.png`), of = path.join(tmp, `o${i}.png`);
  if (!grabRaw(ref, t, rf) || !grabRaw(ours, t, of)) return null;
  const ssim = frameSsim(rf, of);
  const rc = frameLumaSat(rf), oc = frameLumaSat(of);
  const colorDist = Math.hypot(rc.y - oc.y, (rc.sat - oc.sat) * 1.4);
  const ocrRecall = hasOcr ? measureOcrRecall(rf, of) : null;
  return { t, ssim: Number(ssim.toFixed(3)), colorDist: Number(colorDist.toFixed(3)), ocrRecall };
}

export async function verifyClone(ours, ref) {
  const dur = Math.min(probeDuration(ours), probeDuration(ref));
  const times = await shotSeconds(ours, ref);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-verify-'));
  const hasOcr = !spawnSync('tesseract', ['-version'], { encoding: 'utf8' }).error;
  const rows = [];
  try {
    for (let i = 0; i < times.length; i++) {
      if (times[i] >= dur) continue;
      const row = measureShotRow(times[i], i, ref, ours, tmp, hasOcr);
      if (row) rows.push(row);
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }

  const ssimMean = rows.length ? Number((rows.reduce((a, r) => a + r.ssim, 0) / rows.length).toFixed(3)) : 0;
  const colorDistMean = rows.length ? rows.reduce((a, r) => a + r.colorDist, 0) / rows.length : 1;
  const colorScore = Number(Math.max(0, 1 - colorDistMean * 2.2).toFixed(3));
  const ocrRows = rows.filter((r) => r.ocrRecall !== null);
  const ocrScore = ocrRows.length ? Number((ocrRows.reduce((a, r) => a + r.ocrRecall, 0) / ocrRows.length).toFixed(3)) : null;

  const oursCurve = extractMotionCurve(ours, { fps: 30 });
  const refCurve = extractMotionCurve(ref, { fps: 30 });
  const motion = compareMotionProfiles(oursCurve, refCurve, dur);

  const hits = audioOnsets(ref);
  let beatErrorMs = null;
  let beatScore = null;
  if (hits.length) {
    const oPeaks = findVelocityPeaks(oursCurve);
    const diffs = [];
    for (const p of oPeaks) {
      const nearest = hits.reduce((best, cur) => (Math.abs(cur - p.t) < Math.abs(best - p.t) ? cur : best), hits[0]);
      const ms = Math.abs(nearest - p.t) * 1000;
      if (ms <= 450) diffs.push(ms);
    }
    if (diffs.length) {
      beatErrorMs = Math.round(diffs.reduce((a, b) => a + b, 0) / diffs.length);
      beatScore = Number(Math.max(0, 1 - beatErrorMs / 250).toFixed(3));
    }
  }

  const score = compositeScore({ ssimMean, motionCorr: motion.corr, colorScore, beatScore, ocrScore });
  const worstStills = [...rows].sort((a, b) => a.ssim - b.ssim).slice(0, 3);
  return {
    score,
    duration: Number(dur.toFixed(2)),
    axes: { ssimMean, motionCorr: motion.corr, peakErrorMs: motion.peakErrorMs, colorScore, beatErrorMs, beatScore, ocrScore },
    worstStills,
    worstMotion: motion.worstWindows,
    rows,
  };
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2);
  const flag = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const valued = new Set(['--vs', '--out']);
  const ours = argv.find((a, i) => !a.startsWith('--') && !valued.has(argv[i - 1]));
  const ref = flag('--vs');
  if (!ours || !ref) { console.error('usage: node harness/media/verify-clone.mjs <ours.mp4> --vs <ref.mp4> [--out verify.json]'); process.exit(2); }
  verifyClone(ours, ref).then((res) => {
    const out = flag('--out');
    if (out) { fs.mkdirSync(path.dirname(path.resolve(out)), { recursive: true }); fs.writeFileSync(out, JSON.stringify(res, null, 2)); }
    const a = res.axes;
    console.log(`✓ 5-axis clone parity: ${res.score}/100`);
    console.log(`  1. Stills SSIM:     ${a.ssimMean.toFixed(3)} · worst: ${res.worstStills.map((r) => `${r.t}s (${r.ssim})`).join(', ')}`);
    console.log(`  2. Motion Parity:   corr ${a.motionCorr.toFixed(3)} · peak error ${a.peakErrorMs ?? '-'} ms · worst: ${res.worstMotion.map((w) => `${w.t}s`).join(', ')}`);
    console.log(`  3. Color/Lighting:  ${a.colorScore.toFixed(3)}`);
    console.log(`  4. Beat Alignment:  ${a.beatErrorMs !== null ? `${a.beatErrorMs} ms (score ${a.beatScore.toFixed(3)})` : 'n/a (no audio)'}`);
    console.log(`  5. Typography OCR:  ${a.ocrScore !== null ? a.ocrScore.toFixed(3) : 'n/a (tesseract not installed)'}`);
  }).catch((e) => { console.error(`✗ ${e.message}`); process.exit(1); });
}
