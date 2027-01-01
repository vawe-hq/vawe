// Line icons on a 24 by 24 grid that draw and turn into each other. An icon is a list of strokes, a
// stroke a list of points; two icons that change into each other have the same strokes and points.
//
//   import { ICONS, iconStates } from '/core/motion/icons.js';
//   iconStates(svg, { from: ICONS.menu, to: ICONS.close, mode: 'toggle', at: [1400, 3800] });

import { easeFn } from './presets.js';

export const ICONS = {
  menu: [[[4, 7], [12, 7], [20, 7]], [[4, 12], [12, 12], [20, 12]], [[4, 17], [12, 17], [20, 17]]],
  close: [[[6, 6], [12, 12], [18, 18]], [[12, 12], [12, 12], [12, 12]], [[6, 18], [12, 12], [18, 6]]],
  play: [[[7, 5], [13, 8.5], [13, 15.5], [7, 19]], [[13, 8.5], [19, 12], [19, 12], [13, 15.5]]],
  pause: [[[6, 5], [10, 5], [10, 19], [6, 19]], [[14, 5], [18, 5], [18, 19], [14, 19]]],
  download: [[[12, 4], [12, 10], [12, 15]], [[7, 10.5], [12, 15.5], [17, 10.5]], [[5, 20], [12, 20], [19, 20]]],
  done: [[[10, 17], [10, 17], [10, 17]], [[5, 12], [10, 17], [19, 8]], [[12, 20], [12, 20], [12, 20]]],
};

export function mixIcon(from, to, p) {
  return from.map((stroke, i) => stroke.map(([x, y], j) => [x + (to[i][j][0] - x) * p, y + (to[i][j][1] - y) * p]));
}

export function pathOf(points, closed = false) {
  return points.map(([x, y], i) => `${i ? 'L' : 'M'}${+x.toFixed(2)} ${+y.toFixed(2)}`).join('') + (closed ? 'Z' : '');
}

// How far the icon is from `from` (0) to `to` (1). once: one change at at[0]. toggle: every entry of `at`
// changes it back or forth. loop: it goes and returns every `period` ms from at[0].
export function iconPhase(ms, { mode = 'once', at = [0], dur = 360, period = 1400, ease = 'carry' } = {}) {
  const curve = easeFn(ease);
  const run = (start) => curve(Math.max(0, Math.min(1, (ms - start) / dur)));
  if (mode === 'once') return run(at[0]);
  const starts = mode === 'toggle' ? at
    : Array.from({ length: Math.max(0, Math.ceil((ms - at[0]) / (period / 2))) }, (_, i) => at[0] + i * period / 2);
  return starts.reduce((p, start, i) => (ms < start ? p : (i % 2 ? 1 - run(start) : run(start))), 0);
}

// Degrees a struck bell hangs from upright: a swing that dies out.
export function ringAngle(ms, { at = 0, amp = 22, hz = 3.2, decay = 420 } = {}) {
  const s = ms - at;
  return s <= 0 ? 0 : amp * Math.exp(-s / decay) * Math.sin((s / 1000) * hz * Math.PI * 2);
}

export function iconStates(svg, { from, to, closed = false, ...timing }) {
  const paths = from.map(() => svg.appendChild(document.createElementNS('http://www.w3.org/2000/svg', 'path')));
  const paint = (s) => {
    const p = iconPhase(s * 1000, timing);
    mixIcon(from, to, p).forEach((points, i) => paths[i].setAttribute('d', pathOf(points, closed)));
  };
  paint(0);
  vawe.onFrame(paint);
  return paths;
}
