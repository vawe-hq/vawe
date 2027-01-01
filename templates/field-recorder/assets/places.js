import { amp, hash } from './wave.js';
import { fallen } from './bars.js';
import { pic, cover } from './pictures.js';

const cl = (x) => Math.min(1, Math.max(0, x)), mix = (a, b, k) => a + (b - a) * k, pr = (t, a, b) => cl((t - a) / (b - a));
const out = (k) => k >= 1 ? 1 : 1 - Math.pow(2, -10 * k), io = (k) => k < 0.5 ? 4 * k ** 3 : 1 - Math.pow(-2 * k + 2, 3) / 2;
const W = 1920, H = 1080, PAPER = '#e8e3d8', INK = '#14120f', RED = '#ff4b1f';

// One rectangle of the framed picture (frame coordinates), drawn at (dx, dy).
function slice(g, img, c, [x, y, w, h], dx, dy) {
  g.drawImage(img, c.sx + x / c.s, c.sy + y / c.s, w / c.s, h / c.s, dx, dy, w, h);
}

function hook(g, t) {
  g.fillStyle = PAPER; g.fillRect(0, 0, W, H);
  const img = pic('market-stall'), c = cover(img, 1.34 - 0.12 * out(pr(t, 0, 2.8)), 0.8, 0.6);
  const grow = io(pr(t, 1.75, 2.35)), squash = io(pr(t, 2.72, 3.12)), N = 48, step = W / N;
  for (let i = 0; i < N; i++) {
    const wave = amp('voice', i / N, t * 1.4), arrive = out(pr(t, i * 0.006 - 0.4, i * 0.006 + 0.4));
    const live = mix(60, 130 + wave * 560, arrive);
    const h = mix(mix(live, H, grow), 8, squash), w = mix(step * 0.62, step + 1, grow);
    const x = i * step + (step - w) / 2, y = mix(mix(730, 540, grow), 540, squash) - h / 2;
    if (squash < 0.75) slice(g, img, c, [x, y, w, h], x, y);
    else { g.fillStyle = RED; g.fillRect(x, y, w, h); }
  }
}

function ruler(g, t, a) {
  g.fillStyle = INK;
  for (let i = 0; i < 160; i++) {
    const h = 6 + amp('voice', i / 160, t * 0.5) * 34 * a;
    g.globalAlpha = 0.28; g.fillRect(6 + i * 12, 1052 - h, 3, h);
  }
  g.globalAlpha = 1;
}

function reveal(g, t) {
  g.fillStyle = PAPER; g.fillRect(0, 0, W, H);
  ruler(g, t, 1);
  const k = io(pr(t, 3.12, 3.55));
  if (k < 1) { g.fillStyle = RED; g.fillRect(960 * k, 536, W * (1 - k), 8); }
}

function market(g, t) {
  const img = pic('market-mat'), rows = 9, rh = H / rows, c = cover(img, 1.1 + 0.05 * pr(t, 11.4, 15.6), 0.42, 0.5);
  for (let r = 0; r < rows; r++) {
    const side = r % 2 ? 1 : -1, k = out(pr(t, 11.32 + r * 0.05, 12.02 + r * 0.05));
    if (k <= 0) continue;
    const talk = (amp('market', r / rows, t) - 0.45) * 46 * pr(t, 12.2, 12.6) * (1 - pr(t, 14.9, 15.3));
    const dx = side * W * (1 - k) + side * talk;
    slice(g, img, c, [0, r * rh, W, rh + 1], dx, r * rh);
    if (dx > 0) slice(g, img, c, [0, r * rh, Math.min(dx, W), rh + 1], dx - Math.min(dx, W), r * rh);
    if (dx < 0) slice(g, img, c, [W + dx, r * rh, -dx, rh + 1], W + dx, r * rh);
  }
}

function forest(g, t) {
  const img = pic('forest'), N = 30, cw = W / N, c = cover(img, 1.04 + 0.08 * pr(t, 15.3, 19), 0.5, 0.55);
  if (t < 16.4) market(g, t);
  for (let i = 0; i < N; i++) {
    const delay = hash(i, 5) * 0.45, k = pr(t, 15.28 + delay, 15.78 + delay);
    if (k <= 0) continue;
    const bird = (amp('forest', i / N, t) - 0.12) * 60 * pr(t, 16.3, 16.8);
    const dy = -H * Math.pow(1 - k, 3) - bird;
    slice(g, img, c, [i * cw, 0, cw + 1, H], i * cw, dy);
    if (dy < 0 && k >= 1) slice(g, img, c, [i * cw, H + dy, cw + 1, -dy], i * cw, H + dy);
  }
}

// The frame is pressed flat into one line, then the next place opens out of it.
function harbour(g, t) {
  const shut = io(pr(t, 18.72, 19.12)), open = io(pr(t, 19.16, 19.85));
  g.fillStyle = PAPER; g.fillRect(0, 0, W, H);
  if (shut < 1) {
    const h = H * (1 - shut), c = cover(pic('forest'), 1.12, 0.5, 0.55);
    g.drawImage(pic('forest'), c.sx, c.sy, c.sw, c.sh, 0, (H - h) / 2, W, Math.max(1, h));
  } else {
    const img = pic('harbour'), c = cover(img, 1.02 + 0.2 * pr(t, 19.1, 23.6), 0.72, 0.62), h = Math.max(6, H * open);
    g.drawImage(img, c.sx, c.sy, c.sw, c.sh, 0, (H - h) / 2, W, h);
  }
  if (shut > 0.9 && open < 0.25) { g.fillStyle = RED; g.fillRect(0, H / 2 - 6, W, 12); }
  const dim = io(pr(t, 22.75, 23.25));
  if (dim > 0) { g.globalAlpha = dim * 0.9; g.fillStyle = INK; g.fillRect(0, 0, W, H); g.globalAlpha = 1; }
}

export function drawPlace(g, t) {
  g.clearRect(0, 0, W, H);
  if (t < 3.12) hook(g, t);
  else if (t < 7.12) reveal(g, t);
  else if (t >= 11.3) laterPlace(g, t);
}

function laterPlace(g, t) {
  if (t < 15.28) market(g, t);
  else if (t < 18.72) forest(g, t);
  else if (t < 23.62) harbour(g, t);
  else {
    g.fillStyle = PAPER; g.fillRect(0, 0, W, H);
    ruler(g, t, 1 - pr(t, 29, 31.5));
    g.fillStyle = INK;
    for (let i = 0; i < 32; i++) g.fillRect(i * 60, fallen(t, i) * (H + 20), 61, H);
  }
}

// A thin live trace where the device hears the place.
export function drawLine(g, t) {
  g.clearRect(0, 0, W, H);
  const trace = (kind, y, [x0, x1], height, { colour, width, alpha }) => {
    g.strokeStyle = colour; g.lineWidth = width; g.globalAlpha = alpha; g.beginPath();
    for (let i = 0; i <= 260; i++) {
      const k = i / 260, env = Math.sin(Math.PI * k) ** 0.6, v = kind === 'harbour' ? Math.sin(k * 38 - t * 3) * amp(kind, k, t) * env * 0.6 : (amp(kind, k, t) - 0.3) * env * (i % 2 ? 1 : -1);
      g.lineTo(mix(x0, x1, k), y + v * height);
    }
    g.stroke(); g.globalAlpha = 1;
  };
  if (t > 7.8 && t < 11.3) trace('rain', 905, [60, mix(60, 1300, out(pr(t, 7.8, 8.8)))], 110, { colour: RED, width: 5, alpha: 1 });
  if (t > 12.2 && t < 15.25) trace('market', 120, [mix(1900, 640, out(pr(t, 12.2, 13.2))), 1900], 90, { colour: PAPER, width: 5, alpha: 0.95 });
  if (t > 20.1 && t < 22.8) trace('harbour', 880, [0, mix(0, W, io(pr(t, 20.1, 21.9)))], 120, { colour: PAPER, width: 3, alpha: 0.9 });
  if (t >= 28.5) trace('voice', 850, [904, 904 + 900 * out(pr(t, 28.5, 29.6))], 90 * (1 - io(pr(t, 29.8, 31.8))) + 0.01, { colour: RED, width: 6, alpha: 1 });
}
