// core/surfaces/gradient-review.js: reads a gradientField description as numbers, before any render.
//   likeness(a, b)      how much two descriptions are the same gradient, 0 to 1, and in what
//   weakPoints(look)    what a viewer would call flat, usual or overdone, one line each
// It works on a coarse picture (24 by 14 points) without the warp, the time or the texture. The eye still decides.
import { toOklab } from '../color/oklab.js';
import { slopes } from './gradient-field.js';

const COLS = 24, ROWS = 14;
const JOIN = {
  mean: (a, b) => (a + b) / 2, max: Math.max, min: Math.min, gap: (a, b) => Math.abs(a - b),
  product: (a, b) => a * b, screen: (a, b) => 1 - (1 - a) * (1 - b),
};
const mean = (list) => list.reduce((a, b) => a + b, 0) / list.length;
const clamp = (v) => Math.max(0, Math.min(1, v));

function curve(keys) {
  const tangents = slopes(keys);
  return (x) => {
    if (x <= keys[0][0]) return keys[0][1];
    const i = keys.findIndex(([at]) => x < at);
    if (i < 0) return keys.at(-1)[1];
    const [x0, a] = keys[i - 1], [x1, b] = keys[i], h = x1 - x0, u = (x - x0) / h;
    return a * (2 * u ** 3 - 3 * u ** 2 + 1) + h * tangents[i - 1] * (u ** 3 - 2 * u ** 2 + u) + b * (3 * u ** 2 - 2 * u ** 3) + h * tangents[i] * (u ** 3 - u ** 2);
  };
}

function rampReader(ramp) {
  const labs = ramp.map(([at, colour]) => [at, toOklab(colour)]);
  const channels = [0, 1, 2].map((c) => curve(labs.map(([at, lab]) => [at, lab[c]])));
  return (v) => channels.map((read) => read(v));
}

const CALM_FROM = { left: (x) => x, right: (x) => 1 - x, top: (_, y) => y, bottom: (_, y) => 1 - y };

function calmAt(calm, x, y) {
  if (!calm) return 0;
  const { side = 'left', size = 0.5, strength = 0.9 } = calm;
  const u = clamp((CALM_FROM[side](x, y) - size * 0.55) / (size * 0.8));
  return strength * (1 - u * u * (3 - 2 * u));
}

/** The lightness (OKLab L) of each of 24 by 14 points, row by row. */
export function lightMap({ ramp, across = [[0, 0], [1, 1]], down = [[0, 0.5], [1, 0.5]], join = 'mean', calm }) {
  const colour = rampReader(ramp), readX = curve(across), readY = curve(down);
  return Array.from({ length: ROWS * COLS }, (_, i) => {
    const x = ((i % COLS) + 0.5) / COLS, y = (Math.floor(i / COLS) + 0.5) / ROWS, quiet = calmAt(calm, x, y);
    return colour(clamp(JOIN[join](readX(x), readY(y)) * (1 - quiet) + (calm?.level ?? 0) * quiet))[0];
  });
}

const flipX = (map) => map.map((_, i) => map[Math.floor(i / COLS) * COLS + (COLS - 1 - (i % COLS))]);
const flipY = (map) => map.map((_, i) => map[(ROWS - 1 - Math.floor(i / COLS)) * COLS + (i % COLS)]);

function together(a, b) {
  const ma = mean(a), mb = mean(b);
  const ab = mean(a.map((v, i) => (v - ma) * (b[i] - mb)));
  const spread = Math.sqrt(mean(a.map((v) => (v - ma) ** 2)) * mean(b.map((v) => (v - mb) ** 2)));
  return spread > 1e-6 ? clamp(ab / spread) : 0;
}

/** The same light in the same place counts, mirrored too: a flipped copy is a copy. */
function samePlace(a, b) {
  const one = lightMap(a), two = lightMap(b);
  return Math.max(...[two, flipX(two), flipY(two), flipX(flipY(two))].map((map) => together(one, map)));
}

const swatches = ({ ramp }) => { const read = rampReader(ramp); return Array.from({ length: 9 }, (_, i) => read(i / 8)); };
const apart = (a, b) => Math.hypot(...a.map((v, i) => v - b[i]));
const FAR = 0.16;

function sameColours(a, b) {
  const one = swatches(a), two = swatches(b);
  const nearest = (from, to) => mean(from.map((c) => Math.min(...to.map((d) => apart(c, d)))));
  return clamp(1 - (nearest(one, two) + nearest(two, one)) / 2 / FAR);
}

const makingOf = (look) => new Set([
  `join ${look.join ?? 'mean'}`, `warp ${look.warp?.kind ?? (look.warp ? 'soft' : 'none')}`,
  ...(look.ribbons?.length ? ['ribbons'] : []), ...(look.relief ? ['relief'] : []), ...(look.sparkle ? ['sparkle'] : []),
  ...(look.screen ? [`screen ${look.screen.kind ?? 'dots'}`] : []), ...(look.paper ? ['paper'] : []), ...(look.split ? ['split'] : []),
]);

function sameMaking(a, b) {
  const one = makingOf(a), two = makingOf(b);
  return [...one].filter((part) => two.has(part)).length / new Set([...one, ...two]).size;
}

// A look with only its colours changed scores 0.60; the two most alike ready looks score 0.52.
export const TOO_ALIKE = 0.58;

/** likeness(a, b) -> { score, colours, place, making }, each 0 to 1. TOO_ALIKE and up is one gradient made twice. */
export function likeness(a, b) {
  const parts = { colours: sameColours(a, b), place: samePlace(a, b), making: sameMaking(a, b) };
  return { score: 0.4 * parts.colours + 0.3 * parts.place + 0.3 * parts.making, ...parts };
}

const huesOf = (look) => look.ramp.map(([, colour]) => toOklab(colour)).map(([, a, b]) => ({ strength: Math.hypot(a, b), hue: ((Math.atan2(b, a) * 180) / Math.PI + 360) % 360 })).filter((c) => c.strength > 0.05);
const hueGap = (a, b) => Math.min(Math.abs(a - b), 360 - Math.abs(a - b));

function brightestPlace(map) {
  const top = [...map].sort((a, b) => b - a)[Math.floor(map.length * 0.05)];
  const at = map.flatMap((v, i) => (v >= top ? [[(i % COLS + 0.5) / COLS, (Math.floor(i / COLS) + 0.5) / ROWS]] : []));
  const middle = [0, 1].map((c) => mean(at.map((p) => p[c])));
  return { middle, spread: mean(at.map((p) => Math.hypot(p[0] - middle[0], p[1] - middle[1]))) };
}

const TEXTURES = { relief: (l) => l.relief > 0, screen: (l) => l.screen, paper: (l) => l.paper > 0.03, sparkle: (l) => l.sparkle, split: (l) => l.split > 0 };

/** weakPoints(look) -> lines, each with what is weak and what to change. An empty list is not a pass: look at it. */
export function weakPoints(look) {
  const map = lightMap(look), hues = huesOf(look).map((c) => c.hue), out = [];
  const range = Math.max(...map) - Math.min(...map);
  const { middle: [x, y], spread } = brightestPlace(map);
  const centred = Math.abs(x - 0.5) < 0.12 && Math.abs(y - 0.5) < 0.12 && spread < 0.2;
  const textures = Object.keys(TEXTURES).filter((name) => TEXTURES[name](look));
  if (range < 0.25 && !look.ribbons?.length) out.push(`flat: light to dark is ${range.toFixed(2)} of 1; spread the ends of the ramp or let the curves reach 0 and 1`);
  if (range >= 0.25 && centred && !look.ribbons?.length) out.push('the light sits in the middle, the place every generator picks; move the peak off centre or past an edge');
  if (hues.some((h) => h > 275 && h < 330) && hues.some((h) => h > 185 && h < 235) && !hues.some((h) => h > 20 && h < 150)) out.push('purple to cyan: the most common AI ramp; keep it only if the brand owns it');
  if (hues.length > 2 && Math.max(...hues.flatMap((a) => hues.map((b) => hueGap(a, b)))) < 14) out.push('one hue from dark to light: real light turns; move the dark end and the light end 15 to 40 degrees apart');
  if (textures.length > 2) out.push(`${textures.length} textures (${textures.join(', ')}): keep the one the idea needs`);
  return out;
}
