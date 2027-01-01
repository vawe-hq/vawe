// Server-side data aggregator for Studio's live AE-style Visual Monitor (/api/monitor).
import fs from 'node:fs';
import path from 'node:path';
import { nextStep } from '../harness/live/stage-say.mjs';
import { readLiveState } from '../harness/lib/live-preview.mjs';
import { critiqueFiles, verdictLine } from '../harness/lib/critic-prompt.mjs';
import { filmKeyOf } from '../harness/lib/runlog.mjs';
import { pidAlive } from '../harness/lib/pid-alive.mjs';
import { readJson } from '../harness/lib/read-json.mjs';

export const LIFECYCLE_STAGES = [
  'brief', 'study', 'moves', 'technique', 'design', 'skills', 'states', 'ideas', 'board', 'plan', 'draft', 'motion', 'critique', 'approve', 'ship', 'judge',
];

const FINDING_RE = /^\s*(?:\d+\.|[-*])\s*\[(\d+(?:\.\d+)?)\s*s(?:[^\]]*frame\s+(\d+))?[^\]]*\]\s*(.+)$/i;
const LIVE_STALE_MS = 30_000;

/** Parses timestamped critique findings (`[3.2s, frame 96] ...`) from a critique markdown report. Pure. */
export function parseCritiqueFindings(text) {
  if (!text) return [];
  const out = [];
  for (const line of String(text).split('\n')) {
    const m = FINDING_RE.exec(line);
    if (!m) continue;
    out.push({
      t: Number(m[1]),
      frame: m[2] ? Number(m[2]) : null,
      text: m[3].trim(),
    });
  }
  return out;
}

/** Reads the newest critique file for `film` in `outDir`, or null when none exists. */
export function latestCritique(outDir, film) {
  const { previous } = critiqueFiles(outDir, film);
  if (!previous || !fs.existsSync(previous)) return null;
  const raw = fs.readFileSync(previous, 'utf8');
  return {
    file: path.basename(previous),
    verdict: verdictLine(raw),
    findings: parseCritiqueFindings(raw),
  };
}

const attr = (tag, name) => new RegExp(`\\b${name}\\s*=\\s*["']([^"']*)["']`, 'i').exec(tag)?.[1] ?? null;

/** Extracts `<audio>` cue metadata from page HTML and resolves `data-on="world:<id>"` against `worldSpans`. Pure. */
export function parseAudioCues(html, worldSpans = []) {
  if (!html) return [];
  const startOf = new Map(worldSpans.map((w) => [w.id, w.start]));
  const cues = [];
  for (const m of html.matchAll(/<audio\b[^>]*>/gi)) {
    const tag = m[0];
    const atRaw = attr(tag, 'data-at');
    const offset = atRaw != null && atRaw !== '' && Number.isFinite(Number(atRaw)) ? Number(atRaw) : 0;
    const on = attr(tag, 'data-on');
    const worldMatch = /^world:(\S+)/.exec(on || '');
    const worldStart = worldMatch ? startOf.get(worldMatch[1]) : null;
    const at = worldStart != null ? +(worldStart + offset).toFixed(3) : offset;
    const synth = attr(tag, 'data-synth');
    const src = attr(tag, 'src');
    const sfx = attr(tag, 'data-sfx');
    const gain = attr(tag, 'data-gain');
    cues.push({
      at,
      label: sfx || synth || (src ? path.basename(src) : 'audio'),
      src,
      synth: Boolean(synth),
      gain: gain ? Number(gain) : null,
      loop: /\bloop\b/i.test(tag),
    });
  }
  return cues.sort((a, b) => a.at - b.at);
}

/** Extracts `data-world` ids in document order from page HTML. Pure. */
export function parseWorldIds(html) {
  if (!html) return [];
  return [...html.matchAll(/\bdata-world\s*=\s*["']([^"']+)["']/gi)].map((m) => m[1]);
}

function readWorldSpans(outDir, film) {
  for (const name of [`${film}-draft.meta.json`, `${film}.meta.json`]) {
    const meta = readJson(path.join(outDir, name));
    if (Array.isArray(meta?.worlds) && meta.worlds.length) return meta.worlds;
  }
  return [];
}

function liveWithLiveness(live, now = Date.now()) {
  if (!live) return null;
  if (live.state !== 'rendering') return live;
  const dead = live.pid != null && !pidAlive(live.pid);
  const stale = live.updatedAt != null && now - live.updatedAt > LIVE_STALE_MS;
  return dead || stale ? { ...live, state: 'stale' } : live;
}

function existingArtifact(root, rel) {
  return fs.existsSync(path.join(root, rel)) ? `/${rel}` : null;
}

function fileInfo(root, rel, label, kind) {
  const full = path.join(root, rel);
  if (!fs.existsSync(full)) return null;
  const st = fs.statSync(full);
  return { rel, label, kind, bytes: st.size, mtimeMs: st.mtimeMs, downloadUrl: `/api/download?file=${encodeURIComponent(rel)}` };
}

/** Lists downloadable export artifacts that currently exist in `out/` for `film`. */
export function listExports(root, film) {
  return [
    fileInfo(root, `out/${film}-draft.mp4`, 'Draft MP4 (30fps)', 'mp4'),
    fileInfo(root, `out/${film}.mp4`, 'Final MP4 (60fps)', 'mp4'),
    fileInfo(root, `out/${film}.web.mp4`, 'Web Copy AV1 (MP4)', 'mp4'),
    fileInfo(root, `out/${film}.prores.mov`, 'ProRes 422 HQ Master', 'mov'),
    fileInfo(root, `out/${film}-template/${film}-template.zip`, 'After Effects / Premiere Template (.zip)', 'ae'),
    fileInfo(root, `out/${film}-storyboard.html`, 'Storyboard (HTML)', 'html'),
  ].filter(Boolean);
}

/** Aggregates live stage, recommended prompt, render feed, audio cues, worlds, critique, artifacts, and exports. */
export function buildMonitorState({ pageFile, root, now = Date.now() }) {
  const abs = path.resolve(pageFile);
  const rel = path.relative(root, abs).split(path.sep).join('/');
  const film = filmKeyOf(abs);
  const html = fs.existsSync(abs) ? fs.readFileSync(abs, 'utf8') : '';
  const step = nextStep(abs, root);
  const outDir = path.join(root, 'out');
  const worldSpans = readWorldSpans(outDir, film);
  const worlds = worldSpans.length ? worldSpans.map((w) => w.id) : parseWorldIds(html);
  return {
    film,
    page: rel,
    stage: step.stage,
    stages: LIFECYCLE_STAGES,
    why: step.why,
    next: step.next,
    recommendedPrompt: step.prompt ?? null,
    live: liveWithLiveness(readLiveState(film, root), now),
    worlds,
    worldSpans,
    audioCues: parseAudioCues(html, worldSpans),
    critique: latestCritique(outDir, film),
    artifacts: {
      draft: existingArtifact(root, `out/${film}-draft.mp4`),
      final: existingArtifact(root, `out/${film}.mp4`),
      storyboard: existingArtifact(root, `out/${film}-storyboard.html`),
      directions: existingArtifact(root, `out/${film}-directions.html`),
      frames: existingArtifact(root, `out/${film}-frames.png`),
    },
    exports: listExports(root, film),
  };
}
