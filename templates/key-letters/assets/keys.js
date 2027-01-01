// Block capitals built to any width and height: stems (sx) and bars (sy) keep their weight.
const rect = (c, x, y, w, h) => { c.beginPath(); c.rect(x, y, w, h); c.fill(); };
const poly = (c, pts) => {
  c.beginPath();
  pts.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.closePath();
  c.fill();
};
const slant = (c, x0, y0, x1, y1, t) => poly(c, [[x0, y0], [x0 + t, y0], [x1 + t, y1], [x1, y1]]);

const ring = (c, [x, y, w, h], [sx, sy], radii) => {
  c.beginPath();
  c.roundRect(x, y, w, h, radii);
  if (w > 2 * sx && h > 2 * sy) c.roundRect(x + sx, y + sy, w - 2 * sx, h - 2 * sy, radii.map((r) => Math.max(0, r - Math.min(sx, sy))));
  c.fill('evenodd');
};
const cut = (c, ground, x, y, w, h) => {
  const ink = c.fillStyle;
  c.fillStyle = ground;
  rect(c, x, y, w, h);
  c.fillStyle = ink;
};
const round = (w, h, sx) => Math.min(sx * 1.05, w * 0.34, h * 0.34);
const all = (r) => [r, r, r, r];
const right = (r) => [0, r, r, 0];

const G = {
  A: ({ c, w, h, sx, sy, r }) => {
    ring(c, [0, 0, w, h + sy + r], [sx, sy], [r, r, 0, 0]);
    rect(c, 0, h * 0.56, w, sy);
  },
  B: ({ c, w, h, sx, sy, r }) => {
    const top = w * 0.94, mid = h / 2, k = Math.min(r, h / 4), ri = Math.max(0, k - Math.min(sx, sy)), n = Math.min(k, sy) * 0.6;
    c.beginPath();
    c.moveTo(0, 0);
    c.arcTo(top, 0, top, mid, k);
    c.arcTo(top, mid, top - n, mid, n);
    c.lineTo(top - n, mid);
    c.arcTo(w, mid, w, h, n);
    c.arcTo(w, h, 0, h, k);
    c.lineTo(0, h);
    c.closePath();
    if (top > 2 * sx) {
      c.roundRect(sx, sy, top - 2 * sx, mid - 1.5 * sy, [0, ri, ri, 0]);
      c.roundRect(sx, mid + sy / 2, w - 2 * sx, mid - 1.5 * sy, [0, ri, ri, 0]);
    }
    c.fill('evenodd');
  },
  C: ({ c, ground, w, h, sx, sy, r }) => {
    ring(c, [0, 0, w, h], [sx, sy], all(r));
    cut(c, ground, w - sx - 1, h * 0.32, sx + 2, h * 0.36);
  },
  D: ({ c, w, h, sx, sy, r }) => ring(c, [0, 0, w, h], [sx, sy], right(r * 1.3)),
  E: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, sx, h);
    rect(c, 0, 0, w, sy);
    rect(c, 0, h / 2 - sy / 2, w * 0.9, sy);
    rect(c, 0, h - sy, w, sy);
  },
  F: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, sx, h);
    rect(c, 0, 0, w, sy);
    rect(c, 0, h * 0.48, w * 0.9, sy);
  },
  G: ({ c, ground, w, h, sx, sy, r }) => {
    ring(c, [0, 0, w, h], [sx, sy], all(r));
    cut(c, ground, w - sx - 1, h * 0.26, sx + 2, h * 0.28);
    rect(c, w * 0.48, h * 0.54, w * 0.52, sy);
  },
  H: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, sx, h);
    rect(c, w - sx, 0, sx, h);
    rect(c, 0, h / 2 - sy / 2, w, sy);
  },
  I: ({ c, w, h, sx }) => rect(c, (w - Math.min(w, sx)) / 2, 0, Math.min(w, sx), h),
  J: ({ c, ground, w, h, sx, sy, r }) => {
    ring(c, [0, h * 0.5, w, h * 0.5], [sx, sy], [0, 0, r, r]);
    cut(c, ground, -1, h * 0.5 - 1, w - sx + 1, h * 0.2);
    rect(c, w - sx, 0, sx, h * 0.7);
  },
  K: ({ c, w, h, sx }) => {
    rect(c, 0, 0, sx, h);
    slant(c, w - sx, 0, sx * 0.35, h * 0.56, sx);
    slant(c, sx * 0.35, h * 0.42, w - sx, h, sx);
  },
  L: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, sx, h);
    rect(c, 0, h - sy, w, sy);
  },
  M: ({ c, w, h, sx }) => {
    rect(c, 0, 0, sx, h);
    rect(c, w - sx, 0, sx, h);
    slant(c, 0, 0, (w - sx) / 2, h * 0.62, sx);
    slant(c, w - sx, 0, (w - sx) / 2, h * 0.62, sx);
  },
  N: ({ c, w, h, sx }) => {
    rect(c, 0, 0, sx, h);
    rect(c, w - sx, 0, sx, h);
    slant(c, 0, 0, w - sx, h, sx);
  },
  O: ({ c, w, h, sx, sy, r }) => ring(c, [0, 0, w, h], [sx, sy], all(r)),
  P: ({ c, w, h, sx, sy, r }) => {
    rect(c, 0, 0, sx, h);
    ring(c, [0, 0, w, h * 0.6], [sx, sy], right(r));
  },
  Q: (b) => {
    G.O(b);
    slant(b.c, b.w * 0.42, b.h * 0.68, b.w - b.sx, b.h, b.sx);
  },
  R: ({ c, w, h, sx, sy, r }) => {
    rect(c, 0, 0, sx, h);
    ring(c, [0, 0, w, h * 0.56], [sx, sy], right(r));
    slant(c, Math.max(0, w - sx * 2), h * 0.54, w - sx, h, sx);
  },
  S: ({ c, w, h, sx, sy, r }) => {
    const hi = h / 2 - sy / 2, lo = h / 2 + sy / 2, k = Math.min(r, lo / 2), ri = Math.max(0, k - Math.min(sx, sy));
    c.beginPath();
    c.moveTo(k, 0);
    c.arcTo(w, 0, w, h, k);
    c.lineTo(w, h * 0.24);
    c.lineTo(w - sx, h * 0.24);
    c.arcTo(w - sx, sy, sx, sy, ri);
    c.arcTo(sx, sy, sx, hi, ri);
    c.arcTo(sx, hi, w, hi, ri);
    c.arcTo(w, hi, w, h, k);
    c.arcTo(w, h, 0, h, k);
    c.arcTo(0, h, 0, 0, k);
    c.lineTo(0, h * 0.76);
    c.lineTo(sx, h * 0.76);
    c.arcTo(sx, h - sy, w, h - sy, ri);
    c.arcTo(w - sx, h - sy, w - sx, lo, ri);
    c.arcTo(w - sx, lo, 0, lo, ri);
    c.arcTo(0, lo, 0, 0, k);
    c.arcTo(0, 0, w, 0, k);
    c.closePath();
    c.fill();
  },
  T: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    rect(c, (w - sx) / 2, 0, sx, h);
  },
  U: ({ c, w, h, sx, sy, r }) => ring(c, [0, -sy - r, w, h + sy + r], [sx, sy], [0, 0, r, r]),
  V: ({ c, w, h, sx }) => poly(c, [[0, 0], [sx, 0], [w / 2, h * 0.76], [w - sx, 0], [w, 0], [w / 2 + sx * 0.6, h], [w / 2 - sx * 0.6, h]]),
  W: ({ c, w, h, sx }) => {
    rect(c, 0, 0, sx, h);
    rect(c, w - sx, 0, sx, h);
    slant(c, (w - sx) / 2, h * 0.36, 0, h, sx);
    slant(c, (w - sx) / 2, h * 0.36, w - sx, h, sx);
  },
  X: ({ c, w, h, sx }) => {
    slant(c, 0, 0, w - sx, h, sx);
    slant(c, w - sx, 0, 0, h, sx);
  },
  Y: ({ c, w, h, sx }) => {
    slant(c, 0, 0, (w - sx) / 2, h * 0.52, sx);
    slant(c, w - sx, 0, (w - sx) / 2, h * 0.52, sx);
    rect(c, (w - sx) / 2, h * 0.5, sx, h * 0.5);
  },
  Z: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    rect(c, 0, h - sy, w, sy);
    slant(c, w - sx, sy * 0.6, 0, h - sy * 0.6, sx);
  },
  0: (b) => G.O(b),
  1: ({ c, w, h, sx, sy }) => {
    rect(c, (w - sx) / 2, 0, sx, h);
    rect(c, 0, h - sy, w, sy);
    rect(c, 0, 0, w / 2, sy);
  },
  2: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    rect(c, w - sx, 0, sx, h / 2);
    rect(c, 0, h / 2 - sy / 2, w, sy);
    rect(c, 0, h / 2, sx, h / 2);
    rect(c, 0, h - sy, w, sy);
  },
  3: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    rect(c, w - sx, 0, sx, h);
    rect(c, w * 0.2, h / 2 - sy / 2, w * 0.8, sy);
    rect(c, 0, h - sy, w, sy);
  },
  4: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, sx, h * 0.64);
    rect(c, 0, h * 0.64 - sy, w, sy);
    rect(c, w - sx, 0, sx, h);
  },
  5: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    rect(c, 0, 0, sx, h / 2);
    rect(c, 0, h / 2 - sy / 2, w, sy);
    rect(c, w - sx, h / 2, sx, h / 2);
    rect(c, 0, h - sy, w, sy);
  },
  6: (b) => {
    G[5](b);
    b.c.fillRect(0, b.h / 2, b.sx, b.h / 2);
  },
  7: ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    slant(c, w - sx, 0, w * 0.18, h, sx);
  },
  8: ({ c, w, h, sx, sy, r }) => {
    ring(c, [0, 0, w, h / 2 + sy / 2], [sx, sy], all(r));
    ring(c, [0, h / 2 - sy / 2, w, h / 2 + sy / 2], [sx, sy], all(r));
  },
  9: ({ c, w, h, sx, sy, r }) => {
    ring(c, [0, 0, w, h * 0.56], [sx, sy], all(r));
    rect(c, w - sx, h * 0.3, sx, h * 0.7);
    rect(c, 0, h - sy, w, sy);
  },
  '?': ({ c, w, h, sx, sy }) => {
    rect(c, 0, 0, w, sy);
    rect(c, w - sx, 0, sx, h * 0.46);
    rect(c, (w - sx) / 2, h * 0.46 - sy, (w + sx) / 2, sy);
    rect(c, (w - sx) / 2, h * 0.4, sx, h * 0.34);
    rect(c, (w - sx) / 2, h - sy, sx, sy);
  },
  '!': ({ c, w, h, sy }) => {
    rect(c, 0, 0, w, h - sy * 1.6);
    rect(c, 0, h - sy, w, sy);
  },
  '.': ({ c, w, h, sy }) => rect(c, 0, h - sy, w, sy),
  ',': ({ c, w, h, sy }) => poly(c, [[0, h - sy], [w, h - sy], [w, h], [w * 0.4, h + sy * 0.5], [0, h + sy * 0.5]]),
  '-': ({ c, w, h, sy }) => rect(c, 0, h / 2 - sy / 2, w, sy),
  '&': (b) => G[8](b),
};

const NARROW = { I: 0.5, '!': 0.46, '.': 0.4, ',': 0.4, 1: 0.8, ' ': 0.42, M: 1.34, W: 1.34, '-': 0.6 };
export const widthOf = (ch) => NARROW[ch] ?? 1;

export function drawKey(c, ch, { x, y, w, h, sx, sy, ground }) {
  const draw = G[ch];
  if (!draw || w < 2 || h < 2) return;
  const stem = Math.min(sx, ch === 'I' ? w : w * 0.4);
  const bar = Math.min(sy, h * 0.22);
  c.save();
  c.translate(x, y);
  c.beginPath();
  c.rect(-1, 0, w + 2, h);
  c.clip();
  draw({ c, ground, w, h, sx: stem, sy: bar, r: round(w, h, stem) });
  c.restore();
}
