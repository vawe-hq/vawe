// core/surfaces/gradient-field.js: a moving gradient from a short description, drawn by one fragment shader.
//
//   import { gradientField } from '/core/surfaces/gradient-field.js';
//   import { GRADIENT_LOOKS } from '/core/surfaces/gradient-looks.js';
//   const field = gradientField({ ...GRADIENT_LOOKS['kiln'], loop: 8 });
//   vawe.onFrame((t) => field.draw(t));
//
// Two curves, `across` (left to right) and `down` (top to bottom), each give a number from 0 to 1. `join` makes one
// number of the two, and that number picks the colour on `ramp`. Every motion repeats after `loop` seconds, so the
// frame at t and the frame at t + loop are the same. Lengths are parts of the frame height.
// `sound` moves the picture with a track: { rise: ['bass', 0.2] } lifts the colours by 0.2 at the loudest bass. It needs
// the lists of core/beats/levels.js: gradientField(options, { levels }).
// skills/vawe-gradients/SKILL.md says when to use which option.
import { BANDS, soundAt } from '../beats/levels.js';
import { asColor } from '../color/parse.js';
import { toOklab } from '../color/oklab.js';
import { shaderField } from './shader-field.js';

const JOINS = {
  mean: '0.5 * (a + b)', max: 'max(a, b)', min: 'min(a, b)',
  gap: 'abs(a - b)', product: 'a * b', screen: '1.0 - (1.0 - a) * (1.0 - b)',
};

const DEFAULTS = {
  ramp: null, across: [[0, 0], [1, 1]], down: [[0, 0.5], [1, 0.5]], join: 'mean', loop: 8,
  drift: {}, warp: null, ribbons: [], relief: 0, split: 0, calm: null,
  paper: 0, grain: 0.012, sparkle: null, screen: null, sound: {},
};

const PART_DEFAULTS = {
  drift: { across: 0, down: 0, rise: 0 },
  warp: { kind: 'soft', amount: 0.1, scale: 1.5, angle: 0, evolve: 0.3 },
  ribbon: { points: null, ramp: null, width: 0.1, strength: 1, travel: 0, sway: 0 },
  calm: { side: 'left', size: 0.5, level: 0, strength: 0.9 },
  sparkle: { amount: 0.6, gap: 0.03, size: 0.0016 },
  screen: { kind: 'dots', gap: 0.02, size: 0.3, color: '#ffffff', opacity: 0.2, angle: 0 },
  sound: { rise: null, warp: null, ribbon: null, light: null, sparkle: null },
};

const num = (n) => { const s = Number(n).toFixed(5).replace(/0+$/, ''); return s.endsWith('.') ? `${s}0` : s; };
const vec = (a) => `vec${a.length}(${a.map(num).join(', ')})`;

function fill(name, given, defaults) {
  const unknown = Object.keys(given).filter((key) => !Object.hasOwn(defaults, key));
  if (unknown.length) throw new Error(`gradient-field: ${name} has no option "${unknown[0]}". Options: ${Object.keys(defaults).join(', ')}`);
  return { ...defaults, ...given };
}

function pick(name, value, table) {
  if (!Object.hasOwn(table, value)) throw new Error(`gradient-field: ${name} "${value}" is not known. Use one of: ${Object.keys(table).join(', ')}`);
  return table[value];
}

function checkRising(name, keys) {
  if (!Array.isArray(keys) || keys.length < 2) throw new Error(`gradient-field: ${name} needs 2 or more keys`);
  if (keys.some(([x], i) => i > 0 && !(x > keys[i - 1][0]))) throw new Error(`gradient-field: the positions in ${name} must go up`);
}

const limitedSlope = (before, after) => (before * after <= 0 ? 0 : (2 * before * after) / (before + after));

/** slopes(keys): a tangent per key for a cubic that never goes past its keys. keys are [x, value]. */
export function slopes(keys) {
  const steps = keys.slice(1).map(([x, v], i) => (v - keys[i][1]) / (x - keys[i][0]));
  return keys.map((_, i) => limitedSlope(steps[i - 1] ?? 0, steps[i] ?? 0));
}

// One GLSL function for a smooth line through keys of 1 or 3 numbers.
function curveSource(name, keys) {
  const wide = keys[0][1].length;
  const type = wide === 1 ? 'float' : 'vec3';
  const lit = (a) => (wide === 1 ? num(a[0]) : vec(a));
  const perChannel = keys[0][1].map((_, c) => slopes(keys.map(([x, v]) => [x, v[c]])));
  const slope = (i, h) => lit(perChannel.map((s) => s[i] * h));
  const lines = keys.slice(1).map(([x1, v1], i) => {
    const [x0, v0] = keys[i];
    const h = x1 - x0;
    return `  if (x < ${num(x1)}) return hermite((x - ${num(x0)}) / ${num(h)}, ${lit(v0)}, ${lit(v1)}, ${slope(i, h)}, ${slope(i + 1, h)});`;
  });
  return `${type} ${name}(float x) {\n  if (x <= ${num(keys[0][0])}) return ${lit(keys[0][1])};\n${lines.join('\n')}\n  return ${lit(keys.at(-1)[1])};\n}`;
}

function rampSource(name, ramp) {
  if (!Array.isArray(ramp) || ramp.length < 2) throw new Error('gradient-field: a ramp needs 2 or more [position, colour] stops');
  checkRising('a ramp', ramp);
  return curveSource(name, ramp.map(([at, colour]) => [at, toOklab(colour)]));
}

function lineSource(name, keys) {
  checkRising(name, keys);
  return curveSource(name, keys.map(([x, v]) => [x, [v]]));
}

// What each part of `sound` adds at this second, as a GLSL number: '0.0' when the part does not listen.
function heardSource(given) {
  const parts = fill('sound', given, PART_DEFAULTS.sound);
  return Object.fromEntries(Object.entries(parts).map(([part, link]) => {
    if (!link) return [part, '0.0'];
    const [band, amount] = link;
    if (!BANDS.includes(band) || !Number.isFinite(amount)) throw new Error(`gradient-field: sound.${part} is [band, amount], with a band of ${BANDS.join(', ')}`);
    return [part, `${num(amount)} * u_sound.${'xyzw'[BANDS.indexOf(band)]}`];
  }));
}

const HELPERS = `
const float TAU = 6.2831853;
float hermite(float u, float a, float b, float ma, float mb) {
  float u2 = u * u, u3 = u2 * u;
  return a * (2.0 * u3 - 3.0 * u2 + 1.0) + ma * (u3 - 2.0 * u2 + u) + b * (3.0 * u2 - 2.0 * u3) + mb * (u3 - u2);
}
vec3 hermite(float u, vec3 a, vec3 b, vec3 ma, vec3 mb) {
  float u2 = u * u, u3 = u2 * u;
  return a * (2.0 * u3 - 3.0 * u2 + 1.0) + ma * (u3 - 2.0 * u2 + u) + b * (3.0 * u2 - 2.0 * u3) + mb * (u3 - u2);
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7)) + u_seed * 17.0) * 43758.5453); }
float vnoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float cloud(vec2 p) { return 0.62 * vnoise(p) + 0.27 * vnoise(p * 2.03 + 7.1) + 0.11 * vnoise(p * 4.1 + 3.7); }
vec3 toRgb(vec3 lab) {
  vec3 k = vec3(lab.x + 0.3963377774 * lab.y + 0.2158037573 * lab.z,
                lab.x - 0.1055613458 * lab.y - 0.0638541728 * lab.z,
                lab.x - 0.0894841775 * lab.y - 1.2914855480 * lab.z);
  k = k * k * k;
  vec3 c = clamp(vec3(4.0767416621 * k.x - 3.3077115913 * k.y + 0.2309699292 * k.z,
                     -1.2684380046 * k.x + 2.6097574011 * k.y - 0.3413193965 * k.z,
                     -0.0041960863 * k.x - 0.7034186147 * k.y + 1.7076147010 * k.z), 0.0, 1.0);
  return mix(12.92 * c, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c));
}`;

// Each body reads q (x in frame heights), dir, side, s (scale) and o (a point that goes round once per loop), and sets d.
const WARPS = {
  soft: 'd = 2.0 * vec2(cloud(q * s + o), cloud(q * s + vec2(5.2, 1.3) - o)) - 1.0;',
  folds: 'float r = 1.0 - abs(2.0 * cloud(q * s + o) - 1.0); d = dir * (2.0 * r * r - 1.0);',
  waves: 'd = dir * sin(TAU * s * dot(q, side) + phase()) * (0.7 + 0.6 * vnoise(q * s * 0.6 + o));',
  cells: 'd = 2.4 * cellPull(q * s);',
  brush: 'd = dir * (2.0 * cloud(vec2(dot(q, dir) * s * 0.3, dot(q, side) * s * 5.0) + o) - 1.0);',
};

const CELL_PULL = `
vec2 cellPull(vec2 p) {
  vec2 cell = floor(p), pull = vec2(0.0);
  float total = 0.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 c = cell + vec2(float(x), float(y));
    vec2 centre = c + 0.5 + 0.28 * vec2(sin(phase() + TAU * hash(c)), cos(phase() + TAU * hash(c + 9.0)));
    vec2 to = centre - p;
    float w = exp(-6.0 * dot(to, to));
    pull += w * to;
    total += w;
  }
  return pull / total;
}`;

function warpSource(given, heard) {
  if (!given) return 'vec2 bend(vec2 q) { return q; }';
  const warp = fill('warp', given, PART_DEFAULTS.warp);
  const body = pick('warp.kind', warp.kind, WARPS);
  const a = (warp.angle * Math.PI) / 180;
  return `${warp.kind === 'cells' ? CELL_PULL : ''}
vec2 bend(vec2 q) {
  vec2 dir = ${vec([Math.cos(a), Math.sin(a)])}, side = vec2(-dir.y, dir.x), d;
  vec2 o = ${num(warp.evolve)} * vec2(cos(phase()), sin(phase()));
  float s = ${num(warp.scale)};
  ${body}
  return q + (${num(warp.amount)} + ${heard}) * d;
}`;
}

const CALM_SIDES = { left: 'p.x', right: '1.0 - p.x', top: 'p.y', bottom: '1.0 - p.y' };

function calmSource(given) {
  if (!given) return 'float calm(vec2 p) { return 0.0; }\nconst float CALM_LEVEL = 0.0;';
  const calm = fill('calm', given, PART_DEFAULTS.calm);
  const from = pick('calm.side', calm.side, CALM_SIDES);
  return `const float CALM_LEVEL = ${num(calm.level)};
float calm(vec2 p) { return ${num(calm.strength)} * (1.0 - smoothstep(${num(calm.size * 0.55)}, ${num(calm.size * 1.35)}, ${from})); }`;
}

function catmull(points, u) {
  const last = points.length - 1;
  const i = Math.min(last - 1, Math.floor(u * last));
  const f = u * last - i;
  const at = (k) => points[Math.max(0, Math.min(last, k))];
  return [0, 1].map((c) => {
    const [a, b, d, e] = [at(i - 1)[c], at(i)[c], at(i + 1)[c], at(i + 2)[c]];
    return b + 0.5 * f * (d - a + f * (2 * a - 5 * b + 4 * d - e + f * (3 * (b - d) + e - a)));
  });
}

const RIBBON_STEPS = 28;

function ribbonSource(given, i, heard) {
  const ribbon = fill(`ribbons[${i}]`, given, PART_DEFAULTS.ribbon);
  if (!Array.isArray(ribbon.points) || ribbon.points.length < 2) throw new Error(`gradient-field: ribbons[${i}] needs 2 or more points`);
  if (!Number.isInteger(ribbon.travel)) throw new Error(`gradient-field: ribbons[${i}].travel counts whole trips per loop, so it must be a whole number`);
  const dots = Array.from({ length: RIBBON_STEPS + 1 }, (_, k) => catmull(ribbon.points, k / RIBBON_STEPS));
  const segments = dots.slice(1).map((b, k) => `  near(q, ${vec(dots[k])} * wide, ${vec(b)} * wide, ${num(k / RIBBON_STEPS)}, sum);`);
  return `${rampSource(`ribbonRamp${i}`, ribbon.ramp)}
void ribbon${i}(vec2 q, float open, inout vec3 lab) {
  vec2 wide = vec2(u_res.x / u_res.y, 1.0);
  vec2 sum = vec2(0.0);
  q.y += ${num(ribbon.sway)} * sin(phase() + 2.2 * q.x);
${segments.join('\n')}
  float width = ${num(ribbon.width)} * (1.0 + ${heard});
  float d2 = pow(sum.x, -0.25) / (width * width);
  float along = 1.0 - abs(1.0 - 2.0 * fract(0.5 * sum.y / sum.x + 0.0001 - ${num(ribbon.travel)} * u_time / LOOP));
  lab = mix(lab, ribbonRamp${i}(along), open * ${num(ribbon.strength)} * exp(-d2));
}`;
}

const NEAR = `
void near(vec2 q, vec2 a, vec2 b, float at, inout vec2 sum) {
  vec2 ab = b - a, aq = q - a;
  float u = clamp(dot(aq, ab) / dot(ab, ab), 0.0, 1.0);
  vec2 off = aq - u * ab;
  float w = 1.0 / pow(dot(off, off) + 0.0004, 4.0);
  sum += w * vec2(1.0, at + u / ${num(RIBBON_STEPS)});
}`;

function sparkleSource(given, heard) {
  if (!given) return '';
  const s = fill('sparkle', given, PART_DEFAULTS.sparkle);
  return `
  vec2 g = q / ${num(s.gap)}, cell = floor(g);
  vec2 star = cell + 0.2 + 0.6 * vec2(hash(cell), hash(cell + 4.0));
  float turns = 1.0 + floor(3.0 * hash(cell + 8.0));
  float shine = pow(max(0.0, sin(turns * phase() + TAU * hash(cell + 2.0))), 6.0) * step(0.55, hash(cell + 6.0));
  float dotAt = smoothstep(${num(s.size)}, 0.0, ${num(s.gap)} * length(g - star));
  rgb += open * ${num(s.amount)} * (1.0 + ${heard}) * shine * dotAt * (1.0 - rgb);`;
}

const SCREENS = {
  dots: 'smoothstep(size, size - soft, length(fract(g) - 0.5))',
  lines: 'smoothstep(size, size - soft, abs(fract(g.y) - 0.5))',
};

function screenSource(given) {
  if (!given) return '';
  const s = fill('screen', given, PART_DEFAULTS.screen);
  const a = (s.angle * Math.PI) / 180;
  const { r, g, b } = asColor(s.color);
  return `
  {
    vec2 g = mat2(${[Math.cos(a), -Math.sin(a), Math.sin(a), Math.cos(a)].map(num).join(', ')}) * q / ${num(s.gap)};
    float size = ${num(s.size)}, soft = 1.6 / (${num(s.gap)} * u_res.y);
    rgb = mix(rgb, ${vec([r / 255, g / 255, b / 255])}, open * ${num(s.opacity)} * ${pick('screen.kind', s.kind, SCREENS)});
  }`;
}

const reliefSource = (relief) => (relief ? `
  float e = 0.012;
  vec2 slope = vec2(place(q + vec2(e, 0.0)) - place(q - vec2(e, 0.0)), place(q + vec2(0.0, e)) - place(q - vec2(0.0, e))) / (2.0 * e);
  vec3 normal = normalize(vec3(-0.45 * slope, 1.0));
  float shade = dot(normal, normalize(vec3(-0.5, -0.7, 0.9))) - 0.72;
  float shine = pow(max(0.0, dot(normal, normalize(vec3(-0.3, -0.42, 1.0)))), 40.0) - 0.05;
  lab.x += ${num(relief)} * smoothstep(0.0, 0.5, length(slope)) * (0.22 * shade + 0.1 * max(0.0, shine));` : '');

const splitSource = (split) => (split ? `
  vec2 off = ${num(split)} * (q - vec2(0.5 * u_res.x / u_res.y, 0.5));
  rgb.r = toRgb(colourAt(q + off, open)).r;
  rgb.b = toRgb(colourAt(q - off, open)).b;` : '');

/** gradientShader(options): the fragment shader source for a description. Throws on an option it does not know. */
export function gradientShader(options) {
  const o = fill('the description', options, DEFAULTS);
  const drift = fill('drift', o.drift, PART_DEFAULTS.drift);
  const heard = heardSource(o.sound);
  if (!(o.loop > 0)) throw new Error('gradient-field: loop is a number of seconds above 0');
  return `
uniform vec4 u_sound;
const float LOOP = ${num(o.loop)};
float phase() { return 6.2831853 * u_time / LOOP; }
${HELPERS}
${rampSource('ramp', o.ramp)}
${lineSource('across', o.across)}
${lineSource('down', o.down)}
${warpSource(o.warp, heard.warp)}
${calmSource(o.calm)}
${o.ribbons.length ? NEAR : ''}
${o.ribbons.map((ribbon, i) => ribbonSource(ribbon, i, heard.ribbon)).join('\n')}
float place(vec2 q) {
  vec2 p = bend(q) / vec2(u_res.x / u_res.y, 1.0);
  p += vec2(${num(drift.across)} * sin(phase() + 2.4 * p.y), ${num(drift.down)} * cos(phase() + 2.0 * p.x));
  float a = across(p.x), b = down(p.y);
  float v = ${pick('join', o.join, JOINS)} + ${num(drift.rise)} * sin(phase()) + ${heard.rise};
  return mix(v, CALM_LEVEL, calm(q / vec2(u_res.x / u_res.y, 1.0)));
}
vec3 colourAt(vec2 q, float open) {
  float v = place(q);
  vec3 lab = ramp(v);${reliefSource(o.relief)}
${o.ribbons.map((_, i) => `  ribbon${i}(bend(q), open, lab);`).join('\n')}
  lab.x += open * (${heard.light}) * 2.0 * lab.x * (1.0 - lab.x);
  return lab;
}
void main() {
  vec2 p = vec2(gl_FragCoord.x / u_res.x, 1.0 - gl_FragCoord.y / u_res.y);
  vec2 q = p * vec2(u_res.x / u_res.y, 1.0);
  float open = 1.0 - calm(p);
  vec3 lab = colourAt(q, open);
  vec3 rgb = toRgb(lab);${splitSource(o.split)}
  rgb += ${num(o.paper)} * (0.6 * vnoise(q * vec2(90.0, 420.0)) + 0.4 * vnoise(q * vec2(610.0, 140.0) + 3.0) - 0.5);${screenSource(o.screen)}${sparkleSource(o.sparkle, heard.sparkle)}
  rgb += ${num(Math.max(o.grain, 0.008))} * (hash(gl_FragCoord.xy) - 0.5);
  gl_FragColor = vec4(rgb, 1.0);
}`;
}

/** gradientField(options, { parent, seed, pixelRatio, levels }): draws the description. Call draw(t) from vawe.onFrame. */
export function gradientField(options, { parent, seed = 1, pixelRatio, levels } = {}) {
  if (Object.values(options.sound ?? {}).some(Boolean) && !levels) throw new Error('gradient-field: `sound` needs { levels }: write them with `vawe sound <track> --levels <file.json>`');
  const field = shaderField(gradientShader(options), { parent, seed, pixelRatio });
  return { canvas: field.canvas, draw: (t) => field.draw(t, { u_sound: levels ? soundAt(levels, t) : [0, 0, 0, 0] }) };
}
