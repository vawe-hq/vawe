// harness/lib/study-plan.mjs: pure adaptive sampling math for `vawe frame <video> --study`.
// Solves the blind-spot problem for both video-capable and image-only models:
//   - Full-film overview at 5 fps (0.2 s/frame, 6x8 = 48 frames/sheet): zero transitions hide between samples.
//   - Transition seam strips at 10 fps (0.1 s/frame, 8 frames/row): every wipe, flash, star, or cursor click is visible.

export const OVERVIEW_FPS = 5;
export const OVERVIEW_COLS = 6;
export const OVERVIEW_ROWS = 8;
export const SEAM_FPS = 10;
export const SEAM_FRAMES = 8;
export const SEAM_PAD_S = 0.35;
export const SEAMS_PER_SHEET = 12;
export const MAX_SEAMS = 48;

/**
 * Picks local-maximum cut timestamps from `[{ t, score }]` scene-change samples using greedy
 * non-maximum suppression (never chains adjacent transitions on fast-cut / sped-up videos). Pure.
 */
export function pickScenePeaks(samples, { minScore = 0.09, minGapS = 0.22 } = {}) {
  if (!Array.isArray(samples) || !samples.length) return [];
  const valid = samples
    .filter((s) => s && Number.isFinite(Number(s.t)) && Number(s.score) >= minScore)
    .map((s) => ({ t: Number(s.t), score: Number(s.score) }))
    .sort((a, b) => b.score - a.score);
  const picked = [];
  for (const s of valid) {
    if (!picked.some((p) => Math.abs(p - s.t) < minGapS)) picked.push(s.t);
  }
  return picked.sort((a, b) => a - b);
}

/**
 * Computes adaptive overview & seam sampling rates from detected cut cadence so fast-cut / sped-up
 * videos never drop transitions between frames. Pure.
 */
export function adaptiveRates(cuts, duration, { sourceFps = 30, forcedOverviewFps = null } = {}) {
  const src = Math.max(5, Number(sourceFps) || 30);
  const raw = (Array.isArray(cuts) ? cuts : []).map(Number).filter(Number.isFinite).sort((a, b) => a - b);
  // Collapse sub-0.25 s burst detections (e.g. from raw spec.json frames) before measuring shot cadence.
  const sorted = [];
  for (const t of raw) {
    if (!sorted.length || t - sorted.at(-1) >= 0.25) sorted.push(t);
  }
  let medianGap = duration > 0 ? duration / Math.max(1, sorted.length) : 2;
  if (sorted.length >= 2) {
    const gaps = [];
    for (let i = 1; i < sorted.length; i++) {
      const g = sorted[i] - sorted[i - 1];
      if (g >= 0.25) gaps.push(g);
    }
    if (gaps.length) {
      gaps.sort((a, b) => a - b);
      medianGap = gaps[Math.floor(gaps.length / 2)];
    }
  }
  const macroPace = duration > 0 ? duration / Math.max(1, Math.min(16, sorted.length)) : medianGap;
  const pace = Math.max(medianGap, macroPace);
  const overviewFps = forcedOverviewFps
    ? Math.max(1, Math.min(src, Math.round(forcedOverviewFps)))
    : Math.min(src, Math.max(OVERVIEW_FPS, Math.min(15, Math.round(9 / Math.max(0.45, pace)))));
  const seamFps = Math.min(src, Math.max(SEAM_FPS, Math.min(30, Math.round(18 / Math.max(0.45, pace)))));
  const padS = Number((((SEAM_FRAMES - 1) / seamFps) / 2).toFixed(3));
  const mergeGapS = Number(Math.min(0.75, Math.max(0.22, pace * 0.4)).toFixed(3));
  return { overviewFps, seamFps, padS, mergeGapS, medianGap: Number(pace.toFixed(3)) };
}

/** Splits `duration` seconds into contiguous overview sheets at `fps` (`cols * rows` frames per sheet). Pure. */
export function overviewChunks(duration, { fps = OVERVIEW_FPS, cols = OVERVIEW_COLS, rows = OVERVIEW_ROWS } = {}) {
  const dur = Number(duration);
  if (!(dur > 0) || !(fps > 0)) return [];
  const spanPerSheet = (cols * rows) / fps;
  const chunks = [];
  let start = 0;
  let index = 1;
  while (start < dur - 0.02) {
    const span = Math.min(spanPerSheet, Math.max(0.2, Number((dur - start).toFixed(3))));
    const frameCount = Math.max(1, Math.ceil(span * fps));
    const usedRows = Math.min(rows, Math.ceil(frameCount / cols));
    chunks.push({ index, start: Number(start.toFixed(3)), span: Number(span.toFixed(3)), cols, rows: usedRows });
    start += spanPerSheet;
    index++;
  }
  return chunks;
}

/**
 * Merges nearby cut/flash timestamps into non-overlapping transition seam windows of ~`2 * padS` seconds.
 * Returns at most `maxSeams` windows sorted in time order. Pure.
 */
export function seamWindows(cuts, duration, { padS = SEAM_PAD_S, mergeGapS = 0.75, maxSeams = MAX_SEAMS } = {}) {
  const dur = Number(duration);
  if (!(dur > 0) || !Array.isArray(cuts) || !cuts.length) return [];
  const sorted = cuts
    .map(Number)
    .filter((t) => Number.isFinite(t) && t >= 0 && t <= dur)
    .sort((a, b) => a - b);
  if (!sorted.length) return [];
  const clusters = [];
  for (const t of sorted) {
    const prev = clusters.at(-1);
    if (prev && t - prev.last <= mergeGapS) {
      prev.last = t;
      prev.count++;
    } else {
      clusters.push({ first: t, last: t, count: 1 });
    }
  }
  // If more clusters than maxSeams, keep evenly spaced ones across the film while preserving first and last.
  let picked = clusters;
  if (clusters.length > maxSeams) {
    picked = [];
    for (let i = 0; i < maxSeams; i++) {
      const idx = Math.round((i * (clusters.length - 1)) / (maxSeams - 1));
      picked.push(clusters[idx]);
    }
  }
  return picked.map((c) => {
    const center = Number(((c.first + c.last) / 2).toFixed(2));
    const span = 2 * padS;
    let start = center - padS;
    let end = center + padS;
    if (start < 0) { start = 0; end = Math.min(dur, span); }
    if (end > dur) { end = dur; start = Math.max(0, dur - span); }
    return { center, start: Number(start.toFixed(2)), end: Number(end.toFixed(2)) };
  });
}

/** Splits seam windows into pages of at most `perSheet` rows so long/fast-cut films never drop transitions. Pure. */
export function paginateSeams(seams, { perSheet = SEAMS_PER_SHEET } = {}) {
  if (!Array.isArray(seams) || !seams.length) return [];
  const pages = [];
  for (let i = 0; i < seams.length; i += perSheet) {
    pages.push({ index: pages.length + 1, seams: seams.slice(i, i + perSheet) });
  }
  return pages;
}

/** Finds the nearest audio onset timestamp within `maxDeltaS` seconds of `center`, or null. Pure. */
export function nearestAudioHit(center, audioHits, maxDeltaS = 0.45) {
  if (!Array.isArray(audioHits) || !audioHits.length) return null;
  let best = null;
  let bestDist = Infinity;
  for (const h of audioHits) {
    const d = Math.abs(h - center);
    if (d < bestDist) { bestDist = d; best = h; }
  }
  if (best === null || bestDist > maxDeltaS) return null;
  const delta = best - center;
  const sign = delta >= 0 ? '+' : '';
  return `${best.toFixed(2)}s (${sign}${delta.toFixed(2)}s)`;
}

/** Derives contiguous shot spans and midpoints from detected seam windows for high-res hero-frame inspection. Pure. */
export function shotMidpoints(seams, duration) {
  const dur = Number(duration);
  if (!(dur > 0)) return [];
  const cuts = (Array.isArray(seams) ? seams : [])
    .map((s) => Number(s.center))
    .filter((t) => Number.isFinite(t) && t > 0.25 && t < dur - 0.25)
    .sort((a, b) => a - b);
  const bounds = [0, ...cuts, dur];
  const shots = [];
  for (let i = 0; i < bounds.length - 1; i++) {
    const start = Number(bounds[i].toFixed(2));
    const end = Number(bounds[i + 1].toFixed(2));
    if (end - start < 0.2) continue;
    const mid = Number(((start + end) / 2).toFixed(2));
    shots.push({ index: shots.length + 1, start, end, mid });
  }
  return shots;
}

/** Validates that every Transition Ledger and Per-Shot Craft row in `study.md` has been filled (no `[fill]` left). Pure. */
export function checkStudyLedger(markdown) {
  const text = String(markdown || '');
  const countSection = (heading) => {
    const start = text.indexOf(heading);
    if (start < 0) return { total: 0, unfilled: 0 };
    const rest = text.slice(start + heading.length);
    const nextH = rest.search(/\n##\s+/);
    const body = nextH >= 0 ? rest.slice(0, nextH) : rest;
    const rows = body.split('\n').filter((l) => /^\|\s*\d+\s*\|/.test(l));
    const unfilled = rows.filter((l) => /\[fill\]/i.test(l)).length;
    return { total: rows.length, unfilled };
  };
  const transitions = countSection('## Transition Ledger');
  const shots = countSection('## Per-Shot Craft');
  const total = transitions.total + shots.total;
  const unfilled = transitions.unfilled + shots.unfilled;
  return { ok: unfilled === 0, total, unfilled, transitions, shots };
}

/** Builds the study.md manifest with explicit Track A (video-capable) and Track B (image-only) instructions + both mandatory ledgers. Pure. */
export function studyManifestMd({ video, duration, overviewSheets, seamSheet, seamSheets, heroSheet = null, shots = [], seams, audioHits = [], motionProfile = null, fps = OVERVIEW_FPS, seamFps = SEAM_FPS }) {
  const sSheets = seamSheets?.length ? seamSheets : (seamSheet ? [seamSheet] : []);
  const seamList = sSheets.length ? sSheets.map((f) => `\`${f}\``).join(', ') : `\`seams-${seamFps}fps.png\``;
  const shotList = shots.length ? shots : shotMidpoints(seams, duration);
  const seamCurves = motionProfile?.seamCurves ?? [];
  const motionTag = (i) => {
    const c = seamCurves[i];
    return c ? `${c.preset} (whip ${c.whipS}s, settle ${c.settleS}s, k=${c.stiffness} d=${c.damping})` : '-';
  };
  const lines = [
    `# Reference Study: ${video}`,
    '',
    `Duration: ${Number(duration).toFixed(2)} s · Overview: ${fps} fps (${overviewSheets.length} sheet(s)) · Seams: ${seamFps} fps (${seams.length} window(s) across ${sSheets.length || 1} sheet(s)) · Hero shots: ${shotList.length}`,
    '',
    '## Track A: Video-capable model (can read .mp4 directly)',
    `1. Watch \`${video}\` directly first to feel continuous pacing, curves, sound hits, and transition grammar.`,
    `2. Open ${seamList}${heroSheet ? ` and \`${heroSheet}\`` : ''} (plus \`SPEC.md\` if present) for frame-exact transition mechanics, lighting/glow, depth layers, and secondary motion.`,
    '3. Fill every row of BOTH tables below before writing `page.html` (`vawe dev` refuses to render while `[fill]` remains).',
    '4. After drafting, verify side-by-side with SSIM scores on BOTH transitions and mid-shot hero frames: `bin/vawe frame <ours.mp4> --vs ' + video + ' --at shots`.',
    '',
    '## Track B: Image-only model (cannot read .mp4 directly)',
    'Never plan a recreation from a 1 fps contact sheet: fast 0.3-0.6 s transitions hide between samples.',
    `1. Read every ${fps} fps overview sheet in order (${(1 / fps).toFixed(2)} s per frame, zero blind spots):`,
    ...overviewSheets.map((s) => `   - \`${s.file}\` (${s.start}s to ${(s.start + s.span).toFixed(1)}s)`),
    ...(sSheets.length ? [`2. Read every ${seamFps} fps seam sheet (${sSheets.map((f) => `\`${f}\``).join(', ')}).`] : []),
    ...(heroSheet ? [`3. Read \`${heroSheet}\` (high-res mid-shot frames) to inventory lighting/glow, camera depth, and secondary motion.`] : []),
    '4. Fill every row of BOTH tables below before writing `page.html` (`vawe dev` refuses to render while `[fill]` remains).',
    '5. After drafting, verify side-by-side with SSIM scores on BOTH transitions and mid-shot hero frames: `bin/vawe frame <ours.mp4> --vs ' + video + ' --at shots`.',
    '',
    '## Transition Ledger (fill before rebuilding)',
    '',
    '| # | Window (s) | Audio hit | Motion DNA (measured) | Outgoing -> Incoming | Device (star / mosaic / flash / wipe / push / cut) | Direction & Duration |',
    '|---|---|---|---|---|---|---|',
    ...(seams.length
      ? seams.map((s, i) => `| ${i + 1} | ${s.start.toFixed(2)}-${s.end.toFixed(2)} | ${nearestAudioHit(s.center, audioHits) ?? '-'} | ${motionTag(i)} | [fill] | [fill] | [fill] |`)
      : ['| 1 | 0.00-0.70 | - | - | [fill] | [fill] | [fill] |']),
    '',
    '## Per-Shot Craft & Secondary Motion (fill before rebuilding)',
    '',
    '| # | Shot (s) | Lighting / Glow / Palette | Camera & Depth Layers | Secondary Motion & Micro-interactions |',
    '|---|---|---|---|---|',
    ...(shotList.length
      ? shotList.map((sh) => `| ${sh.index} | ${sh.start.toFixed(2)}-${sh.end.toFixed(2)} (mid ${sh.mid.toFixed(2)}s) | [fill] | [fill] | [fill] |`)
      : ['| 1 | 0.00-1.00 (mid 0.50s) | [fill] | [fill] | [fill] |']),
    '',
  ];
  return lines.join('\n');
}
