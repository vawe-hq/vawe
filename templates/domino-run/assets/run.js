export const H = 1, W = 0.2, S = 0.55, LANE = 0.6, WIDE = 0.55;
export const PIVOT_SLOPE = Math.atan(W / H);
export const HIT = Math.asin((S - W) / H);
export const REST = Math.acos(W / S);
const R = 0.5 * Math.hypot(H, W);
const GRAVITY = 110;
const K = (3 * GRAVITY) / (4 * R);
const CRIT = Math.sqrt(2 * K * (1 - Math.cos(PIVOT_SLOPE)));
const DT = 0.001;

// pendulum about the leading bottom edge: theta'' = 3g/4r sin(theta - atan(w/h)), with a dead bounce on the floor
function fall(omega) {
  const out = [0];
  let a = 0, v = omega, bounces = 0, toHit = 0;
  for (let i = 1; i < 2400; i++) {
    v += K * Math.sin(a - PIVOT_SLOPE) * DT;
    a += v * DT;
    if (!toHit && a >= HIT) toHit = i * DT;
    if (a >= Math.PI / 2) {
      a = Math.PI / 2;
      v = bounces++ < 3 && v > 0.6 ? -0.22 * v : 0;
    }
    if (a < 0) { a = 0; v = 0; }
    out.push(a);
  }
  const at = (t) => {
    if (t <= 0) return 0;
    const x = t / DT, i = Math.floor(x);
    return i >= out.length - 1 ? out[out.length - 1] : out[i] + (out[i + 1] - out[i]) * (x - i);
  };
  return { at, toHit };
}

export const FALL = fall(CRIT * 1.7);
export const TAP = fall(CRIT * 1.08);
export const LAST = fall(CRIT * 1.02);
export const STEP = FALL.toHit;

// a falling block cannot pass into the one in front: it lies on that block's back face
export function lean(angle, next, gap = S) {
  const reach = Math.max(-1, Math.min(1, (gap * Math.cos(next) - W) / H));
  return Math.min(angle, next + Math.asin(reach));
}

const curve = (u) => [-23 + 22.4 * u, 4.6 * Math.sin(2 * Math.PI * u) * Math.sin(Math.PI * u)];
const samples = [];
let length = 0;
for (let i = 0, prev = curve(0); i <= 2000; i++) {
  const p = curve(i / 2000);
  length += Math.hypot(p[0] - prev[0], p[1] - prev[1]);
  samples.push([length, p[0], p[1]]);
  prev = p;
}
export function along(dist) {
  if (dist <= 0) return [samples[0][1] + dist, samples[0][2]];
  if (dist >= length) return [samples[samples.length - 1][1] + dist - length, samples[samples.length - 1][2]];
  let lo = 0, hi = samples.length - 1;
  while (hi - lo > 1) { const m = (lo + hi) >> 1; if (samples[m][0] < dist) lo = m; else hi = m; }
  const [a, x0, z0] = samples[lo], [b, x1, z1] = samples[hi], f = (dist - a) / (b - a || 1);
  return [x0 + (x1 - x0) * f, z0 + (z1 - z0) * f];
}
export const RUN = Math.floor(length / S) + 1;

export function monotone(keys, endSlope) {
  const n = keys.length;
  const d = keys.slice(1).map(([x, y], i) => (y - keys[i][1]) / (x - keys[i][0]));
  const m = keys.map((_, i) => (i === 0 ? d[0] : i === n - 1 ? endSlope : (d[i - 1] * d[i] > 0 ? 2 / (1 / d[i - 1] + 1 / d[i]) : 0)));
  return (x) => {
    if (x <= keys[0][0]) return keys[0][1] + (x - keys[0][0]) * m[0];
    if (x >= keys[n - 1][0]) return keys[n - 1][1] + (x - keys[n - 1][0]) * m[n - 1];
    let i = 0;
    while (x > keys[i + 1][0]) i++;
    const [x0, y0] = keys[i], [x1, y1] = keys[i + 1], h = x1 - x0, u = (x - x0) / h;
    return y0 * (1 + 2 * u) * (1 - u) ** 2 + m[i] * h * u * (1 - u) ** 2 + y1 * u * u * (3 - 2 * u) + m[i + 1] * h * u * u * (u - 1);
  };
}
