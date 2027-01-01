// core/surfaces/pattern.js: a moving ground from a seeded pattern, painted on a 2D canvas the page passes in.
//
//   import { contourLines, lowPoly, turningTiles } from '/core/surfaces/pattern.js';
//   vawe.onFrame((t) => contourLines(cv, t, { ground: '#101418', ink: '#e8c27a' }));
//
// Like material.js, every generator is a pure function of (canvas, t, params). Sizes are canvas pixels.

import { hash01, noise2 } from './material.js';

// The segments of one level through one grid cell, by marching squares. Corners go clockwise from top left.
export function cellSegments([a, b, c, d], level, x, y, size) {
  const at = (from, to) => (level - from) / (to - from);
  const cross = [];
  if ((a > level) !== (b > level)) cross.push([x + at(a, b) * size, y]);
  if ((b > level) !== (c > level)) cross.push([x + size, y + at(b, c) * size]);
  if ((d > level) !== (c > level)) cross.push([x + at(d, c) * size, y + size]);
  if ((a > level) !== (d > level)) cross.push([x, y + at(a, d) * size]);
  return cross.length === 4 ? [[cross[0], cross[1]], [cross[2], cross[3]]] : cross.length === 2 ? [cross] : [];
}

export function contourLines(canvas, t, { ground, ink, seed = 1, levels = 14, hill = canvas.height / 2.6, cell = 8, drift = 0.12 } = {}) {
  const ctx = canvas.getContext('2d');
  const { width: w, height: h } = canvas;
  const cols = Math.ceil(w / cell) + 1, rows = Math.ceil(h / cell) + 1;
  const height = new Float32Array(cols * rows);
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < cols; i++) {
      const x = (i * cell) / hill, y = (j * cell) / hill;
      height[j * cols + i] = noise2(seed, x + t * drift, y) * 0.7 + noise2(seed + 1, x * 2.1, y * 2.1 - t * drift * 1.6) * 0.3;
    }
  }
  ctx.fillStyle = ground;
  ctx.fillRect(0, 0, w, h);
  ctx.strokeStyle = ink;
  ctx.lineCap = 'round';
  for (let n = 1; n < levels; n++) {
    const index = n % 4 === 0;
    ctx.globalAlpha = index ? 1 : 0.55;
    ctx.lineWidth = h / (index ? 300 : 600);
    ctx.beginPath();
    for (let j = 0; j < rows - 1; j++) {
      for (let i = 0; i < cols - 1; i++) {
        const k = j * cols + i;
        const corners = [height[k], height[k + 1], height[k + cols + 1], height[k + cols]];
        for (const [from, to] of cellSegments(corners, n / levels, i * cell, j * cell, cell)) {
          ctx.moveTo(...from);
          ctx.lineTo(...to);
        }
      }
    }
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
}

const rgb = (hex) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));

// A point of the triangle mesh: its grid place, moved off the grid by the seed, then swaying with time.
export function meshPoint(i, j, t, { seed, size, sway = 0.16 }) {
  const turn = t * (0.6 + hash01(seed, i, j) * 0.8) + hash01(seed + 1, i, j) * Math.PI * 2;
  const x = i + (hash01(seed + 2, i, j) - 0.5) * 0.7 + Math.cos(turn) * sway;
  const y = j + (hash01(seed + 3, i, j) - 0.5) * 0.7 + Math.sin(turn) * sway;
  return [x * size, y * size, noise2(seed + 4, i * 0.55 + t * 0.25, j * 0.55)];
}

// Flat triangles over a slow height field, lit from one side. colors run from the shaded face to the lit one.
export function lowPoly(canvas, t, { colors, seed = 1, size = canvas.height / 6 } = {}) {
  const ctx = canvas.getContext('2d');
  const stops = colors.map(rgb);
  const shade = (k) => {
    const at = Math.max(0, Math.min(0.999, k)) * (stops.length - 1), i = Math.floor(at);
    return `rgb(${stops[i].map((v, c) => Math.round(v + (stops[i + 1][c] - v) * (at - i))).join(',')})`;
  };
  const face = (a, b, c) => {
    const slope = (a[2] - b[2]) * 0.9 + (a[2] - c[2]) * 0.9;
    ctx.fillStyle = ctx.strokeStyle = shade(0.5 + slope + ((a[0] + b[0] + c[0]) / (3 * canvas.width) - 0.5) * 0.5);
    ctx.beginPath();
    ctx.moveTo(a[0], a[1]);
    ctx.lineTo(b[0], b[1]);
    ctx.lineTo(c[0], c[1]);
    ctx.closePath();
    ctx.fill();
    ctx.stroke();
  };
  const at = (i, j) => meshPoint(i, j, t, { seed, size });
  for (let j = -1; j <= canvas.height / size; j++) {
    for (let i = -1; i <= canvas.width / size; i++) {
      const a = at(i, j), b = at(i + 1, j), c = at(i + 1, j + 1), d = at(i, j + 1);
      if (hash01(seed + 5, i, j) < 0.5) { face(a, b, c); face(a, c, d); } else { face(a, b, d); face(b, c, d); }
    }
  }
}

// Quarter turns a tile has made: a wave crosses the grid every `every` seconds and turns each tile it passes.
export function tileTurns(t, i, j, { seed = 1, every = 1.6, spread = 0.07, turnSeconds = 0.6 } = {}) {
  const late = (i + j) * spread + hash01(seed + 9, i, j) * spread;
  const waves = (t - late) / every;
  if (waves < 0) return 0;
  const p = Math.min(1, ((waves % 1) * every) / turnSeconds);
  return Math.floor(waves) + p * p * (3 - 2 * p);
}

// Quarter arcs on square tiles join into long paths; turning a tile re-routes them.
export function turningTiles(canvas, t, { ground, ink, accent = ink, seed = 1, size = canvas.height / 6, ...wave } = {}) {
  const ctx = canvas.getContext('2d');
  ctx.fillStyle = ground;
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.lineWidth = size * 0.16;
  for (let j = 0; j * size < canvas.height; j++) {
    for (let i = 0; i * size < canvas.width; i++) {
      const turns = tileTurns(t, i, j, { seed, ...wave }) + Math.floor(hash01(seed, i, j) * 4);
      ctx.save();
      ctx.translate((i + 0.5) * size, (j + 0.5) * size);
      ctx.rotate((turns * Math.PI) / 2);
      [[-1, -1, 0, ink], [1, 1, Math.PI, accent]].forEach(([x, y, from, color]) => {
        ctx.strokeStyle = color;
        ctx.beginPath();
        ctx.arc((x * size) / 2, (y * size) / 2, size / 2, from, from + Math.PI / 2);
        ctx.stroke();
      });
      ctx.restore();
    }
  }
}
