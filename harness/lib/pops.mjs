// Pops: an element that appears, vanishes or jumps in place, size or opacity between two consecutive frames with no
// transition in between. Read from element boxes (harness/lib/box-track.mjs sampleBoxTracks 'visible') taken at every
// frame of the render. Advice only: a pop that is the point of the shot (a typed line, a blink, a hard cut) is ignored.
import LIMITS from '../../taste/build/limits.json' with { type: 'json' };
import { ownTrack } from './motion-lint.mjs';

const JUMP_SHARE = 0.03;       // of the frame height: a step shorter than this is a move, not a jump
const ALPHA_STEP = 0.5;        // an opacity change this large in one frame has no fade
const SEEN = 0.05;
const TINY_SHARE = 0.0005;     // of the frame area: hairlines and dots are not read as popping
const FULL_FRAME = 0.6;
const CUT_REACH_FRAMES = 1.5;
const REPEAT = 3;              // the same element popping this often is a blink or a typed line, reported once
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
 * world changes): [{ t, label, kind, by, times? }] oldest first. `kind` is appears, vanishes, opacity, moves or resizes; `by` is the opacity or the px
 * changed. A data-world element (`boxes.world`) never pops: its change is a cut. A child of an element that pops in the same frame is not listed (it only inherits the pop). An element that pops REPEAT times or more is one
 * row with `times`. Pure.
 */
export function findPops(boxes, { cuts = [], fps }) {
  const { tracks, times, height, area: frameArea } = boxes;
  const found = [];
  const poppedFade = new Set();
  tracks.forEach((track, i) => {
    const own = ownTrack(track, tracks[boxes.parent[i]]);
    const travel = (k) => (k >= 1 && k < track.length ? jumpOf(own[k - 1], own[k]).px : 0);
    for (let k = 1; k < track.length; k++) {
      const [a, b] = [track[k - 1], track[k]];
      if (inCut(times[k], cuts, fps) || Math.max(area(a), area(b)) < TINY_SHARE * frameArea) continue;
      const fade = alphaPop(a, b);
      if (fade) {
        found.push({ i, k, t: times[k], label: boxes.labels[i], kind: fade.kind, by: +fade.by.toFixed(2) });
        poppedFade.add(`${i}:${k}`);
        continue;
      }
      if (a[4] < SEEN || b[4] < SEEN || Math.max(area(a), area(b)) >= FULL_FRAME * frameArea) continue;
      const j = jumpOf(own[k - 1], own[k]);
      if (j.px >= JUMP_SHARE * height && j.px > ISOLATED * Math.max(travel(k - 1), travel(k + 1))) {
        found.push({ i, k, t: times[k], label: boxes.labels[i], kind: j.move >= j.size ? 'moves' : 'resizes', by: Math.round(j.px) });
      }
    }
  });
  const inherited = (p) => { for (let a = boxes.parent[p.i]; a >= 0; a = boxes.parent[a]) if (poppedFade.has(`${a}:${p.k}`)) return true; return false; };
  const own = found.filter((p) => !boxes.world?.[p.i] && !(FADES.has(p.kind) && inherited(p)));
  const byElement = new Map();
  for (const p of own) byElement.set(p.i, [...(byElement.get(p.i) ?? []), p]);
  const rows = [...byElement.values()].flatMap((list) => (list.length >= REPEAT ? [{ ...list[0], times: list.map((p) => p.t) }] : list));
  return rows.sort((x, y) => x.t - y.t).map(({ i, k, ...row }) => row);
}

const WHAT = {
  appears: (p) => `appears in one frame (opacity 0 to ${p.by})`,
  vanishes: (p) => `vanishes in one frame (opacity ${p.by} to 0)`,
  opacity: (p) => `opacity jumps by ${p.by} in one frame`,
  moves: (p) => `jumps ${p.by} px in one frame`,
  resizes: (p) => `changes size by ${p.by} px in one frame`,
};

/** One line for a pop: `4.23 s (f127)  h1 "Zero fees"  appears in one frame (opacity 0 to 1)`. Pure. */
export function popLine(p, fps) {
  const again = p.times ? `, ${p.times.length} times (${p.times.slice(0, 4).map((t) => t.toFixed(2)).join(', ')}${p.times.length > 4 ? ', ...' : ''} s): fine for a blink or a typed line` : '';
  return `${p.t.toFixed(2)} s (f${Math.round(p.t * fps)})  ${p.label}  ${WHAT[p.kind](p)}${again}`;
}

export const POP_FIX = 'give it a 0.2 to 0.3 s fade or move (enter() and leave() in core/motion/presets.js), or put it on a world change (data-world) so it reads as a cut; leave it if the jump is the point of the shot';
