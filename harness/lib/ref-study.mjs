// harness/lib/ref-study.mjs: the part of a measured reference (spec.json) a page author pastes: study.json and :root literals.
import fs from 'node:fs';
import path from 'node:path';

export const STUDY_FILE = 'study.json';
const ASPECTS = [[16, 9], [9, 16], [1, 1], [4, 5], [4, 3]];
const PALETTE_SIZE = 6;
const ASPECT_TOLERANCE = 0.01;

const aspectOf = (media) => {
  const ratio = media?.width / media?.height;
  if (!Number.isFinite(ratio)) return null;
  const hit = ASPECTS.find(([w, h]) => Math.abs(ratio / (w / h) - 1) < ASPECT_TOLERANCE);
  return hit ? hit.join(':') : null;
};

const paletteOf = (shots) => {
  const weight = new Map();
  for (const s of shots) for (const p of s.palette ?? []) weight.set(p.hex, (weight.get(p.hex) ?? 0) + p.share * (s.t1 - s.t0));
  return [...weight.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).slice(0, PALETTE_SIZE).map(([hex]) => hex);
};

const travel = (e) => Math.hypot(e.to[0] - e.from[0], e.to[1] - e.from[1]);

const keyMoveOf = (shots) => {
  const moves = shots.flatMap((s) => s.elements ?? []).filter((e) => e.easing?.css && e.easing.durMs > 0 && e.from && e.to);
  if (!moves.length) return null;
  const best = moves.reduce((a, b) => (travel(b) > travel(a) ? b : a));
  return { curve: best.easing.css, durationS: best.easing.durMs / 1000 };
};

/** The study of one measured reference: only what the measure produced; an unmeasured key is left out. Pure. */
export function studyOf(spec, id) {
  const shots = spec.shots ?? [];
  const aspect = aspectOf(spec.media), palette = paletteOf(shots), keyMove = keyMoveOf(shots);
  return {
    id, durationS: spec.duration, fps: spec.fps,
    ...(aspect ? { aspect } : {}),
    shots: shots.map((s) => ({ startS: s.t0, endS: s.t1 })),
    ...(palette.length ? { palette } : {}),
    ...(spec.light?.direction && spec.light.softness != null ? { light: { direction: { x: spec.light.direction.x, y: spec.light.direction.y }, softness: spec.light.softness } } : {}),
    ...(keyMove ? { keyMove } : {}),
  };
}

export function writeStudy(outDir, spec, id) {
  fs.writeFileSync(path.join(outDir, STUDY_FILE), `${JSON.stringify(studyOf(spec, id), null, 1)}\n`);
}

/** `:root` custom-property literals for a page: palette, shot starts and ends, key move. Pure. */
export function studyCss(study) {
  const lines = [];
  (study.palette ?? []).forEach((hex, i) => lines.push(`--study-palette-${i + 1}: ${hex};`));
  (study.shots ?? []).forEach((s, i) => lines.push(`--study-shot-${i + 1}: ${s.startS};`, `--study-shot-${i + 1}-end: ${s.endS};`));
  if (study.keyMove) lines.push(`--study-key-curve: ${study.keyMove.curve};`, `--study-key-duration: ${study.keyMove.durationS}s;`);
  if (study.light) lines.push(`--study-light-x: ${study.light.direction.x};`, `--study-light-y: ${study.light.direction.y};`, `--study-light-softness: ${study.light.softness};`);
  return `:root {\n${lines.map((l) => `  ${l}`).join('\n')}\n}`;
}

const SIDES = (d) => [d.y < -0.38 ? 'top' : d.y > 0.38 ? 'bottom' : '', d.x < -0.38 ? 'left' : d.x > 0.38 ? 'right' : ''].filter(Boolean).join('-');

const median = (xs) => { const s = [...xs].sort((a, b) => a - b); return s[s.length >> 1]; };

/** The measured rows of the brief's keep and swap table: [item, KEEP value, ''] for each measured key only. The swap cell stays blank for the author. Pure. */
export function keepSwapRows(study) {
  const rows = [];
  const lengths = (study.shots ?? []).map((s) => s.endS - s.startS);
  if (lengths.length) rows.push(['shots', `KEEP ${lengths.length} shots, median ${Math.round(median(lengths) * 100) / 100} s each, ${study.durationS} s in all`, '']);
  if (study.palette?.length) rows.push(['palette', `KEEP ${study.palette.join(' ')}`, '']);
  if (study.keyMove) rows.push(['key move', `KEEP ${study.keyMove.curve} over ${study.keyMove.durationS} s`, '']);
  if (study.light) rows.push(['light', `KEEP from the ${SIDES(study.light.direction) || 'centre'} (x ${study.light.direction.x}, y ${study.light.direction.y}), softness ${study.light.softness}`, '']);
  return rows;
}

/** The study.json of a measured reference id under `dir`, or null when it was never measured. */
export function readStudy(id, dir) {
  const file = path.join(dir, 'spec', id, STUDY_FILE);
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : null;
}
