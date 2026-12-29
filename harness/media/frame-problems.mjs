// What an encoded video says about itself: the frames it holds and the ones that are one flat colour.
import { spawnSync } from 'node:child_process';

const BLANK_RANGE_MAX = 6;
const BLANK_PROBE_WIDTH = 480;

export function parseBlankRanges(html) {
  const metas = (html.match(/<meta\b[^>]*\bname\s*=\s*["']blank["'][^>]*>/gi) || []).map((tag) => tag.match(/\bcontent\s*=\s*["']([^"']*)["']/i)?.[1]);
  const raw = [...metas, html.match(/<html\b[^>]*\bdata-blank\s*=\s*["']([^"']*)["']/i)?.[1]].filter(Boolean).join(',');
  return raw.split(',').map((r) => r.trim().match(/^([\d.]+)\s*-\s*([\d.]+)$/)).filter(Boolean).map((m) => [Number(m[1]), Number(m[2])]);
}

// One ffmpeg pass over the encode: per frame, whether its luma and chroma are near-uniform, and its mean [Y, U, V].
export function probeStats(file) {
  const r = spawnSync('ffmpeg', ['-v', 'error', '-i', file, '-vf', `scale=${BLANK_PROBE_WIDTH}:-2:flags=area,signalstats,metadata=print:file=-`, '-f', 'null', '-'],
    { encoding: 'utf8', maxBuffer: 1024 * 1024 * 256 });
  const stats = [];
  for (const line of (r.stdout || '').split('\n')) {
    if (line.startsWith('frame:')) stats.push({});
    const m = line.match(/^lavfi\.signalstats\.([YUV](?:MIN|MAX|AVG))=([\d.]+)/);
    if (m && stats.length) stats[stats.length - 1][m[1]] = Number(m[2]);
  }
  return stats.map((f) => ({ flat: Math.max(f.YMAX - f.YMIN, f.UMAX - f.UMIN, f.VMAX - f.VMIN) <= BLANK_RANGE_MAX, avg: [f.YAVG, f.UAVG, f.VAVG] }));
}

export const probeFrames = (file) => probeStats(file).map((s) => s.flat);

/** Whether every frame is flat and all of them are one colour: a page that drew nothing, not a film of colour blocks. Pure. */
export const oneFlatColour = (stats) => stats.length > 0 && stats.every((s) => s.flat)
  && [0, 1, 2].every((k) => Math.max(...stats.map((s) => s.avg[k])) - Math.min(...stats.map((s) => s.avg[k])) <= BLANK_RANGE_MAX);

const secs = (t) => String(+t.toFixed(2));

// An entrance from opacity 0, or an exit to the ground, leaves a few empty frames at the ends; that is motion, not a bug.
const EDGE_BLANK_SEC = 0.25;

export function frameProblems(blank, { frames, fps, from, declared, hint = '', oneColour = true }) {
  const problems = [];
  if (blank.length !== frames) problems.push(`the encode has ${blank.length} frame(s), expected ${frames} (round(duration x fps))`);
  const half = 0.5 / fps;
  const declaredAt = (i) => { const t = from + i / fps; return declared.some(([a, b]) => t >= a - half && t <= b + half); };
  if (oneColour && blank.length && blank.every((b, i) => b && !declaredAt(i))) return [...problems, `every frame is one flat colour: the page drew nothing${hint ? `; ${hint}` : ''}; if intended, declare it with <meta name="blank" content="${secs(from)}-${secs(from + frames / fps)}">`];
  for (let i = 0; i < blank.length; i++) {
    if (!blank[i] || declaredAt(i)) continue;
    let j = i;
    while (j + 1 < blank.length && blank[j + 1] && !declaredAt(j + 1)) j++;
    const t0 = from + i / fps, t1 = from + j / fps;
    const atEdge = i === 0 || j === blank.length - 1;
    if (atEdge && (j - i + 1) / fps <= EDGE_BLANK_SEC) { i = j; continue; }
    const what = i === j ? `frame ${i} (${secs(t0)} s)` : `frames ${i}-${j} (${secs(t0)}-${secs(t1)} s)`;
    problems.push(`${what} blank; declare it with <meta name="blank" content="${secs(t0)}-${secs(t1 + 1 / fps)}"> if intended`);
    i = j;
  }
  return problems;
}
