// Pops: an element that appears, vanishes or jumps in place, size or opacity between two consecutive frames with no
// transition in between. findPops reads the DOM boxes (harness/lib/box-track.mjs sampleBoxTracks 'visible') taken at every
// frame of the render; confirmPops keeps the pops whose frame also shows a spike in the picture (a DOM opacity can change
// with no pixel changing); groupPops folds a typed line or a blink into one row. Advice only.
import LIMITS from '../../taste/build/limits.json' with { type: 'json' };
import { ownTrack } from './motion-lint.mjs';

const JUMP_SHARE = 0.03;       // of the frame height: a step shorter than this is a move, not a jump
const ALPHA_STEP = 0.5;        // an opacity change this large in one frame has no fade
const SEEN = 0.05;
const TINY_SHARE = 0.0005;     // of the frame area: hairlines and dots are not read as popping
const FULL_FRAME = 0.6;
const CUT_REACH_FRAMES = 1.5;
const GROUP_GAP_S = 0.25;      // pops of one kind among the same siblings this close are one row (a typed line, a blink)
const SPIKE_RATIO = 3;         // frame delta at the pop over the larger of its neighbours
const SPIKE_FLOOR = 0.15;      // motionDeltaSeries units (0 to 255): under this the picture did not visibly change
const ISOLATED = LIMITS['speed-bands'].isolated_ratio;
const FADES = new Set(['appears', 'vanishes', 'opacity']);

const area = (b) => b[2] * b[3];
const centre = (b) => [b[0] + b[2] / 2, b[1] + b[3] / 2];

function jumpOf(a, b) {
  const [ca, cb] = [centre(a), centre(b)];
  const move = Math.hypot(cb[0] - ca[0], cb[1] - ca[1]);
  const size = Math.max(Math.abs(b[2] - a[2]), Math.abs(b[3] - a[3]));
  return { move, size, px: Math.max(move, size) };
}

function alphaPop(a, b) {
  if (a[4] < SEEN && b[4] >= ALPHA_STEP) return { kind: 'appears', by: b[4] };
  if (b[4] < SEEN && a[4] >= ALPHA_STEP) return { kind: 'vanishes', by: a[4] };
  if (a[4] >= SEEN && b[4] >= SEEN && Math.abs(b[4] - a[4]) >= ALPHA_STEP) return { kind: 'opacity', by: Math.abs(b[4] - a[4]) };
  return null;
}

const inCut = (t, cuts, fps) => cuts.some((c) => t >= (c.start ?? c.at) - CUT_REACH_FRAMES / fps && t <= (c.end ?? c.at) + CUT_REACH_FRAMES / fps);

/**
 * The pops of `boxes` (a sampleBoxTracks result at every frame of the render, `fps` of them a second), outside `cuts` ([{ at, start?, end? }], the declared
 * world changes): [{ t, k, label, parent, kind, by }] oldest first. `kind` is appears, vanishes, opacity, moves or resizes; `by` is the opacity or the px
 * changed. A data-world element (`boxes.world`) never pops: its change is a cut. A child of an element that pops in the same frame is not listed (it only
 * inherits the pop). Pure.
 */
export function findPops(boxes, { cuts = [], fps }) {
  const { tracks, times, height, area: frameArea } = boxes;
  const found = [];
  const poppedFade = new Set();
  tracks.forEach((track, i) => {
    const own = ownTrack(track, tracks[boxes.parent[i]]);
    const travel = (k) => (k >= 1 && k < track.length ? jumpOf(own[k - 1], own[k]).px : 0);
    const at = (k, kind, by) => found.push({ i, k, t: times[k], label: boxes.labels[i], parent: boxes.parent[i] >= 0 ? boxes.labels[boxes.parent[i]] : '', kind, by });
    for (let k = 1; k < track.length; k++) {
      const [a, b] = [track[k - 1], track[k]];
      if (inCut(times[k], cuts, fps) || Math.max(area(a), area(b)) < TINY_SHARE * frameArea) continue;
      const fade = alphaPop(a, b);
      if (fade) {
        at(k, fade.kind, +fade.by.toFixed(2));
        poppedFade.add(`${i}:${k}`);
        continue;
      }
      if (a[4] < SEEN || b[4] < SEEN || Math.max(area(a), area(b)) >= FULL_FRAME * frameArea) continue;
      const j = jumpOf(own[k - 1], own[k]);
      if (j.px >= JUMP_SHARE * height && j.px > ISOLATED * Math.max(travel(k - 1), travel(k + 1))) at(k, j.move >= j.size ? 'moves' : 'resizes', Math.round(j.px));
    }
  });
  const inherited = (p) => { for (let a = boxes.parent[p.i]; a >= 0; a = boxes.parent[a]) if (poppedFade.has(`${a}:${p.k}`)) return true; return false; };
  return found.filter((p) => !boxes.world?.[p.i] && !(FADES.has(p.kind) && inherited(p))).sort((x, y) => x.t - y.t).map(({ i, ...pop }) => pop);
}

/** The spike of the picture at each frame: frame index to the delta against the frame before (`series` is motionDeltaSeries). Pure. */
const deltaByFrame = (series, fps) => new Map(series.map((p) => [Math.round(p.t * fps), p.v]));

/**
 * The pops whose frame also shows in the picture: the frame delta at the pop is at least SPIKE_FLOOR and SPIKE_RATIO times the larger delta of the frames
 * either side. A DOM opacity or clip that changes while no pixel does (a copy under the same colour, a canvas drawing the same picture) is dropped. Pure.
 */
export function confirmPops(pops, series, fps) {
  const delta = deltaByFrame(series, fps);
  return pops.filter((p) => {
    const here = delta.get(p.k);
    return here !== undefined && here >= SPIKE_FLOOR && here >= SPIKE_RATIO * Math.max(delta.get(p.k - 1) ?? 0, delta.get(p.k + 1) ?? 0);
  });
}

const classOf = (label) => label.replace(/ ".*"$/, '');

/** Pops of one kind from the same kind of element in the same kind of parent, each within GROUP_GAP_S of the one before, as one row: { t, to, n, label, parent, kind, by (the largest) }. A typed line of letters is one row. Pure. */
export function groupPops(pops) {
  const rows = [];
  for (const p of pops) {
    const key = `${classOf(p.parent)}|${classOf(p.label)}|${p.kind}`;
    const row = rows.findLast((r) => r.key === key && p.t - r.to <= GROUP_GAP_S + 1e-9);
    if (row) { row.to = p.t; row.n += 1; row.by = Math.max(row.by, p.by); } else rows.push({ key, t: p.t, to: p.t, n: 1, label: p.label, parent: p.parent, kind: p.kind, by: p.by });
  }
  return rows.map(({ key, ...row }) => row);
}

const WHAT = {
  appears: (p) => `appears in one frame (opacity 0 to ${p.by})`,
  vanishes: (p) => `vanishes in one frame (opacity ${p.by} to 0)`,
  opacity: (p) => `opacity jumps by ${p.by} in one frame`,
  moves: (p) => `jumps ${p.by} px in one frame`,
  resizes: (p) => `changes size by ${p.by} px in one frame`,
};

/** One line for a row: `4.23 s (f127)  h1 "Zero fees"  appears in one frame (opacity 0 to 1)`; a group names its count and its last second. Pure. */
export function popLine(p, fps) {
  const group = p.n > 1 ? `${p.n} x ${p.label.replace(/ ".*"$/, '')} to ${p.to.toFixed(2)} s: ` : '';
  return `${p.t.toFixed(2)} s (f${Math.round(p.t * fps)})  ${p.n > 1 ? group : `${p.label}  `}${WHAT[p.kind](p)}`;
}

export const POP_FIX = 'give it a 0.2 to 0.3 s fade or move (enter() and leave() in core/motion/presets.js), or put it on a world change (data-world) so it reads as a cut; if the jump is the point of the shot, waive it with "pops@a-b" and a measured reason in the authoring script';
