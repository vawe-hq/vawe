#!/usr/bin/env node
// harness/media/ref-study.mjs: generate an adaptive reference study pack (5 fps full-film overview sheets,
// 10 fps transition seam strips, and study.md with Track A/B instructions + Transition Ledger).
//   node harness/media/ref-study.mjs <video.mp4> [--fps 5] [--out <dir>]
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { probeDuration } from '../lib/media-probe.mjs';
import { posixPath } from '../lib/posix-path.mjs';
import { OVERVIEW_FPS, SEAM_FPS, SEAM_FRAMES, adaptiveRates, overviewChunks, paginateSeams, pickScenePeaks, seamWindows, shotMidpoints, studyManifestMd } from '../lib/study-plan.mjs';
import { analyzeMotionProfile } from '../lib/motion-curve.mjs';
import { extractMotionCurve } from './motion-profile.mjs';

function probeFps(video) {
  const r = spawnSync('ffprobe', [
    '-v', 'error', '-select_streams', 'v:0',
    '-show_entries', 'stream=avg_frame_rate',
    '-of', 'default=noprint_wrappers=1:nokey=1', video,
  ], { encoding: 'utf8' });
  const raw = String(r.stdout || '').trim();
  const [n, d] = raw.split('/').map(Number);
  const fps = d > 0 ? n / d : n;
  return Number.isFinite(fps) && fps > 0 ? Math.round(fps) : 30;
}

function parseSceneSamples(stdout) {
  const samples = [];
  let t = null;
  for (const line of String(stdout || '').split('\n')) {
    const mt = /pts_time:([\d.]+)/.exec(line);
    if (mt) t = Number(mt[1]);
    const ms = /scene_score=([\d.]+)/.exec(line);
    if (ms && t !== null) { samples.push({ t, score: Number(ms[1]) }); t = null; }
  }
  return samples;
}

function detectAudioHits(video) {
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
    const delta = levels[i].db - levels[i - 1].db;
    if (delta >= 3.5 && levels[i].db > -45) jumps.push({ t: levels[i].t, score: delta });
  }
  return pickScenePeaks(jumps, { minScore: 3.5, minGapS: 0.3 });
}

function detectCuts(video, duration) {
  // Prefer sibling spec.json cuts if `vawe see --spec` already measured this reference.
  const specJson = path.join(path.dirname(path.resolve(video)), 'spec.json');
  if (fs.existsSync(specJson)) {
    try {
      const spec = JSON.parse(fs.readFileSync(specJson, 'utf8'));
      const fps = Number(spec.fps) || 30;
      const cuts = (spec.cuts || []).map((c) => Number(c.at ?? c.frame ?? c.end ?? 0) / fps).filter((t) => Number.isFinite(t));
      if (cuts.length) return cuts;
    } catch { /* fall back to ffmpeg scene detect */ }
  }
  // Sample at 10 fps before scene scoring so smooth dissolves/mosaic wipes accumulate a clear frame delta
  // regardless of whether the source is 24, 30, or 60 fps. Also scan the center 60%x35% band so pure
  // typography swaps on solid backgrounds are caught automatically.
  const globalRun = spawnSync('ffmpeg', [
    '-v', 'info', '-i', video,
    '-vf', "fps=10,select='gte(scene,0.08)',metadata=print:file=-",
    '-f', 'null', '-',
  ], { encoding: 'utf8', maxBuffer: 1 << 25 });
  const centerRun = spawnSync('ffmpeg', [
    '-v', 'info', '-i', video,
    '-vf', "fps=10,crop=iw*0.6:ih*0.35:iw*0.2:ih*0.325,select='gte(scene,0.12)',metadata=print:file=-",
    '-f', 'null', '-',
  ], { encoding: 'utf8', maxBuffer: 1 << 25 });
  const samples = [
    ...parseSceneSamples(globalRun.stdout),
    ...parseSceneSamples(centerRun.stdout).map((s) => ({ t: s.t, score: s.score * 0.85 })),
  ];
  const cuts = pickScenePeaks(samples, { minScore: 0.09, minGapS: 0.22 });
  if (!cuts.length && duration > 1) {
    // Evenly spaced fallback seams for smooth continuous animations.
    for (let ts = 2; ts < duration - 0.5; ts += Math.max(2, duration / 8)) cuts.push(Number(ts.toFixed(2)));
  }
  return cuts;
}

function renderOverviewSheet(video, chunk, fps, outFile) {
  const offset = chunk.start;
  const label = offset === 0
    ? `%{pts\\:flt}`
    : `%{eif\\:t+${offset}\\:d}.%{eif\\:mod((t+${offset})*10\\,10)\\:d}s`;
  const vf = `fps=${fps},scale=280:158:force_original_aspect_ratio=decrease,pad=280:158:(ow-iw)/2:(oh-ih)/2:black,drawtext=text='${label}':x=6:y=6:fontsize=15:fontcolor=white:box=1:boxcolor=black@0.7,tile=${chunk.cols}x${chunk.rows}`;
  const r = spawnSync('ffmpeg', [
    '-y', '-v', 'error',
    '-ss', String(chunk.start), '-t', String(chunk.span),
    '-i', video, '-vf', vf, '-frames:v', '1', outFile,
  ], { encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`ffmpeg overview sheet failed: ${r.stderr}`);
}

function renderSeamsSheet(video, seams, seamFps, outFile) {
  if (!seams.length) return null;
  const tmpDir = `${outFile}.rows-${process.pid}`;
  fs.mkdirSync(tmpDir, { recursive: true });
  const rows = [];
  const subsec = seamFps > 10
    ? `%{eif\\:mod(floor((t+${'START'})*100)\\,100)\\:d\\:2}`
    : `%{eif\\:mod(floor((t+${'START'})*10)\\,10)\\:d}`;
  try {
    for (let i = 0; i < seams.length; i++) {
      const s = seams[i];
      const rowFile = path.join(tmpDir, `r${i}.png`);
      const span = Math.max(0.15, s.end - s.start);
      const label = `%{eif\\:t+${s.start}\\:d}.${subsec.replace('START', String(s.start))}s`;
      const vf = `fps=${seamFps},scale=220:124:force_original_aspect_ratio=decrease,pad=220:124:(ow-iw)/2:(oh-ih)/2:black,drawtext=text='${label}':x=5:y=5:fontsize=14:fontcolor=white:box=1:boxcolor=black@0.75,tile=${SEAM_FRAMES}x1`;
      const r = spawnSync('ffmpeg', [
        '-y', '-v', 'error',
        '-ss', String(s.start), '-t', String(span + 1.5 / seamFps),
        '-i', video, '-vf', vf, '-frames:v', '1', rowFile,
      ], { encoding: 'utf8' });
      if (r.status === 0 && fs.existsSync(rowFile)) rows.push(rowFile);
    }
    if (!rows.length) return null;
    if (rows.length === 1) {
      fs.copyFileSync(rows[0], outFile);
      return outFile;
    }
    const inputs = rows.flatMap((f) => ['-i', f]);
    const r = spawnSync('ffmpeg', [
      '-y', '-v', 'error', ...inputs,
      '-filter_complex', `vstack=inputs=${rows.length}`,
      '-frames:v', '1', outFile,
    ], { encoding: 'utf8' });
    if (r.status !== 0) throw new Error(`ffmpeg seams vstack failed: ${r.stderr}`);
    return outFile;
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

function renderHeroShotsSheet(video, shots, outFile) {
  if (!shots.length) return null;
  const tmpDir = `${outFile}.shots-${process.pid}`;
  fs.mkdirSync(tmpDir, { recursive: true });
  const cols = Math.min(3, shots.length);
  const rows = Math.ceil(shots.length / cols);
  try {
    let ok = 0;
    for (let i = 0; i < shots.length; i++) {
      const sh = shots[i];
      const f = path.join(tmpDir, `s${String(i + 1).padStart(3, '0')}.png`);
      const label = `#${sh.index} ${sh.mid.toFixed(2)}s`;
      const r = spawnSync('ffmpeg', [
        '-y', '-v', 'error', '-ss', String(sh.mid), '-i', video, '-frames:v', '1',
        '-vf', `scale=480:270:force_original_aspect_ratio=decrease,pad=480:270:(ow-iw)/2:(oh-ih)/2:black,drawtext=text='${label}':x=8:y=8:fontsize=20:fontcolor=white:box=1:boxcolor=black@0.75`,
        f,
      ], { encoding: 'utf8' });
      if (r.status === 0 && fs.existsSync(f)) ok++;
    }
    if (!ok) return null;
    const r = spawnSync('ffmpeg', [
      '-y', '-v', 'error', '-framerate', '1',
      '-i', path.join(tmpDir, 's%03d.png'),
      '-vf', `tile=${cols}x${rows}`, '-frames:v', '1', outFile,
    ], { encoding: 'utf8' });
    if (r.status !== 0) throw new Error(`ffmpeg hero shots tile failed: ${r.stderr}`);
    return outFile;
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

function extractUiBlueprint(video, shots) {
  if (!shots.length) return null;
  if (spawnSync('tesseract', ['-version'], { encoding: 'utf8' }).error) return null;
  const tmpDir = path.join(os.tmpdir(), `vawe-ui-bp-${process.pid}`);
  fs.mkdirSync(tmpDir, { recursive: true });
  const blueprint = [];
  try {
    for (const sh of shots) {
      const img = path.join(tmpDir, `s${sh.index}.png`);
      const r = spawnSync('ffmpeg', ['-y', '-v', 'error', '-ss', String(sh.mid), '-i', video, '-frames:v', '1', img], { encoding: 'utf8' });
      if (r.status !== 0 || !fs.existsSync(img)) continue;
      const tsv = spawnSync('tesseract', [img, 'stdout', '--psm', '6', 'tsv'], { encoding: 'utf8' });
      if (tsv.status !== 0) continue;
      const words = [];
      let imgW = 0, imgH = 0;
      for (const line of String(tsv.stdout || '').split('\n').slice(1)) {
        const cols = line.split('\t');
        if (cols.length < 12) continue;
        const level = Number(cols[0]);
        const left = Number(cols[6]), top = Number(cols[7]), w = Number(cols[8]), h = Number(cols[9]);
        const conf = Number(cols[10]);
        const text = (cols[11] || '').trim();
        if (level === 1) { imgW = w; imgH = h; continue; }
        if (level === 5 && conf >= 55 && text.length >= 2 && imgW > 0 && imgH > 0) {
          words.push({
            text,
            x: Number((left / imgW).toFixed(3)),
            y: Number((top / imgH).toFixed(3)),
            w: Number((w / imgW).toFixed(3)),
            h: Number((h / imgH).toFixed(3)),
          });
        }
      }
      blueprint.push({ shot: sh.index, mid: sh.mid, wordCount: words.length, words });
    }
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
  return blueprint;
}

export function buildReferenceStudy(video, { fps = null, outDir } = {}) {
  const abs = path.resolve(video);
  if (!fs.existsSync(abs)) throw new Error(`no such file: ${video}`);
  const duration = probeDuration(abs);
  if (!(duration > 0)) throw new Error(`could not read duration of ${video}`);
  const sourceFps = probeFps(abs);
  const shown = posixPath(path.relative(process.cwd(), abs));
  const name = path.basename(abs, path.extname(abs));
  const dir = path.resolve(outDir || path.join('out', 'study', name));
  fs.mkdirSync(dir, { recursive: true });

  const cuts = detectCuts(abs, duration);
  const rates = adaptiveRates(cuts, duration, { sourceFps, forcedOverviewFps: fps });
  const chunks = overviewChunks(duration, { fps: rates.overviewFps });
  const overviewSheets = [];
  for (const c of chunks) {
    const file = `overview-${c.index}.png`;
    renderOverviewSheet(abs, c, rates.overviewFps, path.join(dir, file));
    overviewSheets.push({ ...c, file });
  }
  const seams = seamWindows(cuts, duration, { padS: rates.padS, mergeGapS: rates.mergeGapS });
  const seamPages = paginateSeams(seams);
  const seamSheets = [];
  for (const p of seamPages) {
    const file = seamPages.length === 1 ? `seams-${rates.seamFps}fps.png` : `seams-${rates.seamFps}fps-${p.index}.png`;
    if (renderSeamsSheet(abs, p.seams, rates.seamFps, path.join(dir, file))) seamSheets.push(file);
  }
  const seamSheet = seamSheets[0] ?? null;
  const shots = shotMidpoints(seams, duration);
  const heroPath = renderHeroShotsSheet(abs, shots, path.join(dir, 'shots-hero.png'));
  const heroSheet = heroPath ? 'shots-hero.png' : null;
  const audioHits = detectAudioHits(abs);
  const motionSamples = extractMotionCurve(abs, { fps: 30 });
  const motionProfile = analyzeMotionProfile(motionSamples, seams);
  fs.writeFileSync(path.join(dir, 'motion-curves.json'), JSON.stringify({ duration, fps: 30, ...motionProfile, samples: motionSamples }, null, 2));
  const uiBlueprint = extractUiBlueprint(abs, shots);
  if (uiBlueprint) fs.writeFileSync(path.join(dir, 'ui-blueprint.json'), JSON.stringify({ video: shown, shots: uiBlueprint }, null, 2));

  const md = studyManifestMd({
    video: shown,
    duration,
    overviewSheets,
    seamSheet,
    seamSheets,
    heroSheet,
    shots,
    seams,
    audioHits,
    motionProfile,
    fps: rates.overviewFps,
    seamFps: rates.seamFps,
  });
  const manifest = path.join(dir, 'study.md');
  fs.writeFileSync(manifest, md);
  return { dir, manifest, overviewSheets, seamSheet, seamSheets, heroSheet, shots, seams, audioHits, motionProfile, duration, rates };
}

function main(argv) {
  const flag = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const valued = new Set(['--fps', '--out']);
  const video = argv.find((a, i) => !a.startsWith('--') && !valued.has(argv[i - 1]));
  if (!video) { console.error('usage: node harness/media/ref-study.mjs <video.mp4> [--fps <n>] [--out <dir>]'); process.exit(2); }
  const fps = flag('--fps') ? Number(flag('--fps')) : null;
  const res = buildReferenceStudy(video, { fps, outDir: flag('--out') });
  console.log(`✓ study pack (${res.duration.toFixed(2)} s, ${res.overviewSheets.length} overview @ ${res.rates.overviewFps} fps, ${res.seams.length} seams @ ${res.rates.seamFps} fps across ${res.seamSheets.length} sheet(s), ${res.shots.length} hero shots, ${res.audioHits.length} audio hits) -> ${path.relative(process.cwd(), res.manifest)}`);
  for (const s of res.overviewSheets) console.log(`  overview: ${path.relative(process.cwd(), path.join(res.dir, s.file))}`);
  for (const f of res.seamSheets) console.log(`  seams:    ${path.relative(process.cwd(), path.join(res.dir, f))}`);
  if (res.heroSheet) console.log(`  hero:     ${path.relative(process.cwd(), path.join(res.dir, res.heroSheet))}`);
}

if (isMain(import.meta.url)) main(process.argv.slice(2));
