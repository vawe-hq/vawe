// Motion read from the pixels: the advice findings over the motion file of a native render (`vawe-engine render --motion`), so a film drawn on
// a canvas or with WebGPU is measured too. Same shape as the bar lint's: { code, rule, at, what, fix }. Each number is read from
// taste/build/limits.json. Pure, except readPixelMotion.
//   camera-never-moves  a shot over the punchy length where the camera never reaches the moving floor (rule constant-camera)
//   no-secondary        a hero group moves with no other group and no camera moving, for over alone_max_s (rule one-hero-motion)
//   dead-stop           a group stops from over the jolt limit within one step (rule live-hold)
//   jerk                a group's speed changes by over the jolt limit within one step (rule live-hold)
//   dead-hold           no group and no camera moves for over still_limit_s (rule live-hold)
//   camera-too-fast     the camera runs over slow_px_per_s (rule speed-bands)
//   lockstep            same_frame_group or more groups start and stop within one frame of each other (rule named-eases)
// Speeds are px per second of a 1080 px high frame. A frame whose known_share is under known_share_min is not read: flat ground hides motion.
import fs from 'node:fs';
import LIMITS from '../../taste/build/limits.json' with { type: 'json' };

const LIVE = LIMITS['live-hold'];
const HERO = LIMITS['one-hero-motion'];
const CAM = LIMITS['constant-camera'];
const SPEED = LIMITS['speed-bands'];
const SHOT = LIMITS['shot-length-varies'];
const GROUP = LIMITS.stagger;

const OUTPUT_H = 1080;
const MOVING = LIVE.moving_px_per_s;
const HERO_PX = SPEED.moving_floor_fh_s * OUTPUT_H;
const EPS = 1e-6;

const s2 = (x) => x.toFixed(2);
const r0 = (x) => Math.round(x);
const finding = (code, rule, at, what, fix) => ({ code, rule, at, what, fix });

/** The motion file a render writes beside its mp4: out/x-draft.mp4 gives out/x.motion.json. Pure. */
export const motionPath = (mp4) => `${mp4.replace(/(-draft)?\.mp4$/, '')}.motion.json`;

/** The motion file of a page, or null when it is missing, older than the page, or not version 1. */
export function readPixelMotion(file, pagePath) {
  if (!fs.existsSync(file) || fs.statSync(file).mtimeMs < fs.statSync(pagePath).mtimeMs) return null;
  try {
    const json = JSON.parse(fs.readFileSync(file, 'utf8'));
    return json?.v === 1 && Array.isArray(json.frames) && json.frames.length > 1 ? json : null;
  } catch { return null; }
}

/** The camera's speed at the frame corner: its pan, plus its zoom and turn carried to the corner, in px/s of a 1080 high frame. Pure. */
export function cameraSpeed(camera, { w, h }) {
  if (!camera) return 0;
  const corner = Math.hypot(w, h) / 2;
  const pan = Math.hypot(camera.tx ?? 0, camera.ty ?? 0);
  const zoom = Math.abs(camera.scale ?? 0) * corner;
  const turn = Math.abs(camera.rot ?? 0) * (Math.PI / 180) * corner;
  return (pan + zoom + turn) * (OUTPUT_H / h);
}

/** The frames in time order with the speeds scaled: { t, i, known, camera, groups: [{ ...group, speed }] }. */
function readFrames(motion) {
  const k = OUTPUT_H / motion.h;
  return [...motion.frames].sort((a, b) => a.t - b.t).map((f, i) => ({
    t: f.t, i, known: (f.known_share ?? 1) >= LIVE.known_share_min, camera: cameraSpeed(f.camera, motion),
    groups: (f.groups ?? []).map((g) => ({ ...g, speed: (g.speed ?? Math.hypot(g.vx ?? 0, g.vy ?? 0)) * k })),
  }));
}

/** The shots as [start, end] seconds, the whole film when none is given. */
function shotSpans(shots, frames, step) {
  const spans = (shots ?? []).filter((s) => s.start != null && s.end != null).map((s) => [s.start, s.end]).sort((a, b) => a[0] - b[0]);
  return spans.length ? spans : [[frames[0].t, frames.at(-1).t + step]];
}

// The engine's motion across a cut is the cut, not a move.
const nearEdge = (edges, t, step) => edges.some((c) => Math.abs(t - c) <= step + EPS);

/** The runs of consecutive frames that satisfy `on`, as { a, b, len } (first and last frame, seconds); a run breaks at a cut. */
function runsOf(frames, on, cuts, step) {
  const runs = [];
  for (const f of frames) {
    if (!on(f)) continue;
    const last = runs.at(-1);
    const prev = frames[f.i - 1];
    if (last && last[1] === prev && !cuts.some((c) => prev.t < c - EPS && f.t >= c - EPS)) last[1] = f; else runs.push([f, f]);
  }
  return runs.map(([a, b]) => ({ a, b, len: b.t - a.t + step }));
}

/** The smallest visible element box that holds the group's centre at that second, or null. */
function boxAt(boxes, group, t, { w, h }) {
  const k = boxes.times.reduce((best, s, j) => (Math.abs(s - t) < Math.abs(boxes.times[best] - t) ? j : best), 0);
  const [x, y] = [(group.cx * boxes.width) / w, (group.cy * boxes.height) / h];
  let pick = null;
  boxes.tracks.forEach((track, i) => {
    const b = track[k];
    if (!b || !((b[4] ?? 1) > 0)) return;
    if (x < b[0] || x > b[0] + b[2] || y < b[1] || y > b[1] + b[3]) return;
    if (!pick || b[2] * b[3] < pick.area) pick = { area: b[2] * b[3], label: boxes.labels[i] };
  });
  return pick?.label ?? null;
}

const nameOf = (group, t, ctx) => {
  const place = `group ${group.id} at ${r0((100 * group.cx) / ctx.w)}%, ${r0((100 * group.cy) / ctx.h)}% of the frame`;
  const box = ctx.boxes && boxAt(ctx.boxes, group, t, ctx);
  return box ? `${box} (${place})` : place;
};

/** Shots longer than the punchy length where the camera never reaches the moving floor. A film whose DESIGN.md says `camera: still` is skipped, if it gives a reason. */
export function cameraNeverMoves(frames, spans, { camera = null, cameraReason = '' } = {}) {
  if (camera === 'still') return cameraReason ? [] : [finding('camera-never-moves', 'constant-camera', 0, 'DESIGN.md declares camera: still with no reason',
    'say why after the word, as in "camera: still (a locked-off product shot)"')];
  const still = spans.filter(([a, b]) => b - a > SHOT.punchy_max_s).map(([a, b]) => {
    const read = frames.filter((f) => f.known && f.t >= a - EPS && f.t < b - EPS);
    return read.length ? { a, b, peak: Math.max(...read.map((f) => f.camera)) } : null;
  }).filter((s) => s && s.peak < MOVING);
  if (!still.length) return [];
  const first = still[0];
  return [finding('camera-never-moves', 'constant-camera', first.a,
    `the camera holds still in ${still.length} of ${spans.length} shot${spans.length === 1 ? '' : 's'}: first ${s2(first.a)} to ${s2(first.b)} s, peak ${first.peak.toFixed(1)} px/s (a move counts from ${MOVING} px/s)`,
    'ease the camera once per shot (a slow push, drift or turn), or declare camera: still with a reason in DESIGN.md')];
}

/** The hero (the largest group over the hero speed) moving with no other group and no camera moving, for over alone_max_s. */
export function noSecondary(frames, cuts, step, ctx) {
  const heroOf = (f) => f.groups.filter((g) => g.speed >= HERO_PX).sort((a, b) => b.area - a.area)[0] ?? null;
  const alone = (f) => {
    const hero = f.known && heroOf(f);
    return Boolean(hero) && f.camera < MOVING && f.groups.every((g) => g === hero || g.speed < MOVING);
  };
  const runs = runsOf(frames, alone, cuts, step).filter((r) => r.len > HERO.alone_max_s + EPS);
  if (!runs.length) return [];
  const first = runs[0];
  return [finding('no-secondary', 'one-hero-motion', first.a.t,
    `${nameOf(heroOf(first.a), first.a.t, ctx)} moves alone for ${first.len.toFixed(1)} s from ${s2(first.a.t)} s: no other part and no camera moves${runs.length > 1 ? ` (${runs.length} times)` : ''}`,
    'give the hero a quiet secondary motion offset in time (a follow-through, a shadow, a slow camera ease), smaller and lower in contrast')];
}

/** Every step of every group between two read frames clear of the shot edges: { id, at (second of the later frame), before, after, group }. */
function groupSteps(frames, edges, step) {
  const out = [];
  for (let j = 1; j < frames.length; j++) {
    const [a, b] = [frames[j - 1], frames[j]];
    if (!a.known || !b.known || nearEdge(edges, a.t, step) || nearEdge(edges, b.t, step)) continue;
    const before = new Map(a.groups.map((g) => [g.id, g]));
    for (const g of b.groups) if (before.has(g.id)) out.push({ id: g.id, at: b.t, before: before.get(g.id).speed, after: g.speed, group: g });
  }
  return out;
}

const isStop = (s) => s.before > LIVE.jolt_px_per_s && s.after < MOVING;

/** Groups that stop from over the jolt limit within one step. `steps` are groupSteps. */
export function pixelDeadStop(steps, ctx) {
  const stops = steps.filter(isStop);
  if (!stops.length) return [];
  const [first, worst] = [stops[0], stops.reduce((m, s) => (s.before > m.before ? s : m), stops[0])];
  const n = new Set(stops.map((s) => s.id)).size;
  return [finding('dead-stop', 'live-hold', first.at,
    `${n} part${n === 1 ? ' stops' : 's stop'} from over ${LIVE.jolt_px_per_s} px/s in one step: ${nameOf(first.group, first.at, ctx)} at ${s2(first.at)} s from ${r0(first.before)} px/s${worst === first ? '' : `, worst ${r0(worst.before)} px/s at ${s2(worst.at)} s`}`,
    'end the move on EASE.land or a spring so the speed falls to zero')];
}

/** Groups whose speed changes by over the jolt limit within one step; a dead stop is reported as one, not here. */
export function jerk(steps, ctx) {
  const change = (s) => Math.abs(s.after - s.before);
  const jumps = steps.filter((s) => !isStop(s) && change(s) > LIVE.jolt_px_per_s);
  if (!jumps.length) return [];
  const worst = jumps.reduce((m, s) => (change(s) > change(m) ? s : m), jumps[0]);
  return [finding('jerk', 'live-hold', jumps[0].at,
    `${jumps.length} step${jumps.length === 1 ? '' : 's'} change speed by over ${LIVE.jolt_px_per_s} px/s from one frame to the next: worst ${nameOf(worst.group, worst.at, ctx)} at ${s2(worst.at)} s, ${r0(worst.before)} to ${r0(worst.after)} px/s`,
    'ease into and out of the move (EASE.land, a spring); a linear start or a break in the curve is the cause')];
}

/** Spans where no group and no camera moves for over still_limit_s. A frame with little known motion is not read and breaks the span. */
export function deadHold(frames, cuts, step) {
  const still = (f) => f.known && f.camera < MOVING && f.groups.every((g) => g.speed < MOVING);
  const runs = runsOf(frames, still, cuts, step).filter((r) => r.len > LIVE.still_limit_s + EPS);
  if (!runs.length) return [];
  const worst = runs.reduce((m, r) => (r.len > m.len ? r : m), runs[0]);
  return [finding('dead-hold', 'live-hold', runs[0].a.t,
    `nothing moves for ${runs[0].len.toFixed(1)} s from ${s2(runs[0].a.t)} s${runs.length > 1 ? ` (${runs.length} spans, longest ${worst.len.toFixed(1)} s at ${s2(worst.a.t)} s)` : ''}`,
    'keep one part alive in every hold (a line typing, a counter, a glint) or ease the camera slowly over the shot')];
}

/** Frames where the camera runs over slow_px_per_s; a frame next to a cut is the cut. */
export function cameraTooFast(frames, edges, step) {
  const fast = frames.filter((f) => f.known && f.camera > CAM.slow_px_per_s && !nearEdge(edges, f.t, step));
  if (!fast.length) return [];
  const worst = fast.reduce((m, f) => (f.camera > m.camera ? f : m), fast[0]);
  return [finding('camera-too-fast', 'speed-bands', fast[0].t,
    `the camera runs over ${CAM.slow_px_per_s} px/s for ${(fast.length * step).toFixed(1)} s from ${s2(fast[0].t)} s, worst ${r0(worst.camera)} px/s at ${s2(worst.t)} s`,
    'give the camera move a longer duration or a shorter travel; keep a whip for a cut')];
}

/** The moving runs of each group, at least moving_steps_min frames long and clear of the shot edges: { id, from, to, group }. */
function groupRuns(frames, edges, cuts, step) {
  const ids = new Set(frames.flatMap((f) => f.groups.map((g) => g.id)));
  return [...ids].flatMap((id) => {
    const of = (f) => f.groups.find((g) => g.id === id);
    return runsOf(frames, (f) => f.known && (of(f)?.speed ?? 0) >= MOVING, cuts, step)
      .filter((r) => r.b.i - r.a.i + 1 >= SPEED.moving_steps_min && !nearEdge(edges, r.a.t, step) && !nearEdge(edges, r.b.t, step))
      .map((r) => ({ id, from: r.a.t, to: r.b.t, group: of(r.a) }));
  });
}

/** same_frame_group or more groups that start within one frame of each other and stop within one frame of each other. `runs` are groupRuns. */
export function lockstep(runs, step, ctx) {
  const used = new Set();
  const sets = [];
  for (const r of [...runs].sort((a, b) => a.from - b.from)) {
    if (used.has(r)) continue;
    const mates = runs.filter((o) => !used.has(o) && Math.abs(o.from - r.from) <= step + EPS && Math.abs(o.to - r.to) <= step + EPS);
    if (new Set(mates.map((m) => m.id)).size < GROUP.same_frame_group) continue;
    mates.forEach((m) => used.add(m));
    sets.push(mates);
  }
  if (!sets.length) return [];
  const first = sets[0];
  return [finding('lockstep', 'named-eases', first[0].from,
    `${first.length} parts start at ${s2(first[0].from)} s and stop at ${s2(first[0].to)} s within one frame of each other: ${first.slice(0, 3).map((m) => nameOf(m.group, m.from, ctx)).join(', ')}${sets.length > 1 ? ` (${sets.length} sets)` : ''}`,
    'stagger the starts (stagger() from core/motion/presets.js) and let one part lead; vary the durations so they do not land together')];
}

/**
 * Every pixel-motion finding in time order. `motion` is the engine's motion file; `shots` [{ start, end }] are the film's worlds
 * (the whole film when null); `camera` and `cameraReason` come from DESIGN.md; `boxes` are sampled element boxes (sampleBoxTracks), used to
 * name a group, or null.
 */
export function pixelLint(motion, { shots = null, camera = null, cameraReason = '', boxes = null } = {}) {
  if (!motion?.frames?.length || !(motion.h > 0) || !(motion.fps > 0)) return [];
  const step = 1 / motion.fps;
  const frames = readFrames(motion);
  const spans = shotSpans(shots, frames, step);
  const cuts = spans.slice(1).map(([a]) => a);
  const edges = [...new Set(spans.flat())];
  const ctx = { boxes, w: motion.w, h: motion.h };
  const steps = groupSteps(frames, edges, step);
  return [...cameraNeverMoves(frames, spans, { camera, cameraReason }), ...noSecondary(frames, cuts, step, ctx), ...pixelDeadStop(steps, ctx), ...jerk(steps, ctx),
    ...deadHold(frames, cuts, step), ...cameraTooFast(frames, edges, step), ...lockstep(groupRuns(frames, edges, cuts, step), step, ctx)].sort((a, b) => a.at - b.at);
}
