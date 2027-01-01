// core/surfaces/material.js: image-space material for a flat page, drawn onto a 2D canvas the page passes in.
//
//   import { meshGradient, grain, speckle, sheen, steam, foam, mosaic } from '/core/surfaces/material.js';
//   vawe.onFrame((t) => { meshGradient(cv, t, { colors: ['#ff7a3d', '#7a5cff', '#ffd7a8'] }); grain(cv, t, { amount: 0.06 }); });
//
// Every generator is a pure function of (canvas, t, params): it keeps no state between frames and all
// randomness comes from hash01(seed, ...). Positions and sizes are canvas pixels. A generator paints over what is
// on the canvas (mesh gradient and foam start from their own colours; grain, sheen and steam add on top).

import { rng } from '../motion/springs.js';

export function hash01(a, b = 0, c = 0) {
  let h = Math.imul(a | 0, 0x9e3779b1) ^ Math.imul(b | 0, 0x85ebca6b) ^ Math.imul(c | 0, 0xc2b2ae35);
  h ^= h >>> 15; h = Math.imul(h, 0x2c1b3c6d);
  h ^= h >>> 12; h = Math.imul(h, 0x297a2d39);
  h ^= h >>> 15;
  return (h >>> 0) / 4294967296;
}

export function noise2(seed, x, y) {
  const x0 = Math.floor(x), y0 = Math.floor(y);
  const fx = x - x0, fy = y - y0;
  const sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
  const a = hash01(seed, x0, y0), b = hash01(seed, x0 + 1, y0);
  const c = hash01(seed, x0, y0 + 1), d = hash01(seed, x0 + 1, y0 + 1);
  return a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy;
}

const clamp01 = (x) => Math.max(0, Math.min(1, x));
const smooth = (x) => { const c = clamp01(x); return c * c * (3 - 2 * c); };
const parseHex = (s) => { const v = s.trim().replace('#', ''); return [0, 2, 4].map((i) => parseInt(v.slice(i, i + 2), 16)); };
const mix = (a, b, k) => a.map((v, i) => Math.round(v + (b[i] - v) * k));
const lighten = (c, k) => mix(c, [255, 244, 236], k);
const average = (cols) => cols[0].map((_, i) => Math.round(cols.reduce((s, c) => s + c[i], 0) / cols.length));

const BLOBS = [[0.2, 0.3, 0.55, 0.0, 1.0], [0.8, 0.25, 0.5, 1.6, 0.9], [0.65, 0.8, 0.55, 3.1, 1.1], [0.3, 0.85, 0.45, 4.4, 0.8], [0.5, 0.5, 0.4, 5.6, 0.7]];

// colors are hex strings or [r, g, b]. Seed 0 keeps the blob phases as listed; another seed shifts each blob's start phase.
export function meshGradient(canvas, t, { colors, seed = 0, speed = 1 } = {}) {
  const ctx = canvas.getContext('2d');
  const w = canvas.width, h = canvas.height;
  const cols = colors.map((c) => (Array.isArray(c) ? c : parseHex(c)));
  ctx.globalCompositeOperation = 'source-over';
  ctx.fillStyle = `rgb(${lighten(average(cols), 0.62)})`;
  ctx.fillRect(0, 0, w, h);
  BLOBS.forEach(([x, y, r, ph0, sp], i) => {
    const ang = t * 0.55 * speed * sp + ph0 + seed * (i + 1) * 2.399;
    const cx = (x + 0.14 * Math.cos(ang) + 0.05 * Math.sin(ang * 2.1)) * w;
    const cy = (y + 0.16 * Math.sin(ang * 0.9 + 1) + 0.04 * Math.cos(ang * 1.7)) * h;
    const col = cols[i % cols.length];
    const soft = i === BLOBS.length - 1 ? lighten(col, 0.55) : lighten(col, 0.08 * i);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, r * h * 1.1);
    g.addColorStop(0, `rgba(${soft},0.95)`);
    g.addColorStop(1, `rgba(${soft},0)`);
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
  });
}

const GRAIN_FPS = 24;

export function grain(canvas, t, { amount = 0.06, seed = 1 } = {}) {
  const ctx = canvas.getContext('2d');
  const w = canvas.width, h = canvas.height;
  const img = ctx.getImageData(0, 0, w, h);
  const d = img.data, frame = Math.floor(t * GRAIN_FPS + 1e-6), spread = amount * 255;
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const n = (hash01(seed + frame * 7919, x, y) - 0.5) * spread;
      const i = (y * w + x) * 4;
      d[i] = Math.max(0, Math.min(255, d[i] + n));
      d[i + 1] = Math.max(0, Math.min(255, d[i + 1] + n));
      d[i + 2] = Math.max(0, Math.min(255, d[i + 2] + n));
    }
  }
  ctx.putImageData(img, 0, 0);
}

// A still paper tooth on a clear canvas, drawn once: colour(v) gives the CSS colour of a cell for v in 0..1.
export function speckle(canvas, { seed = 1, cell = 1, colour = (v) => `rgb(0 0 0 / ${v * 0.06})` } = {}) {
  const ctx = canvas.getContext('2d'), random = rng(seed);
  for (let y = 0; y < canvas.height; y += cell) {
    for (let x = 0; x < canvas.width; x += cell) {
      ctx.fillStyle = colour(random());
      ctx.fillRect(x, y, cell, cell);
    }
  }
}

// angle is degrees (0 sweeps left to right); softness is the band half width as a share of the sweep (0.05 to 0.4).
export function sheen(canvas, t, { angle = 25, softness = 0.18, seed = 1, strength = 0.35 } = {}) {
  const ctx = canvas.getContext('2d');
  const w = canvas.width, h = canvas.height;
  const a = (angle * Math.PI) / 180, dx = Math.cos(a), dy = Math.sin(a);
  const half = (Math.abs(dx) * w + Math.abs(dy) * h) / 2;
  const pos = ((t * 0.22 + hash01(seed, 3)) % 1.6) - 0.3;
  const mid = (pos - 0.5) * 2 * half;
  const cx = w / 2 + dx * mid, cy = h / 2 + dy * mid, reach = softness * 2 * half;
  ctx.save();
  ctx.globalCompositeOperation = 'lighter';
  for (const [k, width, gain] of [[0, 1, strength], [0.55, 0.28, strength * 0.7]]) {
    const ox = cx - dx * reach * k, oy = cy - dy * reach * k, r = reach * width;
    const g = ctx.createLinearGradient(ox - dx * r, oy - dy * r, ox + dx * r, oy + dy * r);
    g.addColorStop(0, 'rgba(255,255,255,0)');
    g.addColorStop(0.5, `rgba(255,255,255,${gain})`);
    g.addColorStop(1, 'rgba(255,255,255,0)');
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
  }
  ctx.restore();
}

const WISPS = 5, PUFFS = 18;

export function steam(canvas, t, { x = canvas.width / 2, y = canvas.height * 0.7, width = 120, seed = 1, rise = 0.6 } = {}) {
  const ctx = canvas.getContext('2d');
  const lift = canvas.height * rise;
  ctx.save();
  for (let i = 0; i < WISPS; i++) {
    const ox = (hash01(seed, i, 1) - 0.5) * width * 1.6;
    const phase = hash01(seed, i, 2) * 6.283;
    const sway = width * (0.25 + 0.35 * hash01(seed, i, 3));
    const pace = 0.12 + 0.08 * hash01(seed, i, 4);
    for (let k = 0; k < PUFFS; k++) {
      const age = (t * pace + hash01(seed, i, 5) + k / PUFFS) % 1;
      const px = x + ox + Math.sin(age * 5 + phase) * sway * age;
      const py = y - age * lift;
      const r = width * (0.14 + 0.4 * age);
      const alpha = 0.085 * Math.sin(Math.PI * age) ** 1.5;
      const g = ctx.createRadialGradient(px, py, 0, px, py, r);
      g.addColorStop(0, `rgba(255,255,255,${alpha})`);
      g.addColorStop(1, 'rgba(255,255,255,0)');
      ctx.fillStyle = g;
      ctx.fillRect(px - r, py - r, r * 2, r * 2);
    }
  }
  ctx.restore();
}

const BUBBLES = 560;

// grow 0 draws nothing; 1 is the full disc. Bubbles pop in as the disc grows.
export function foam(canvas, t, { cx = canvas.width / 2, cy = canvas.height / 2, r = 160, seed = 1, grow = 1, color = '#d8b27c' } = {}) {
  const g01 = clamp01(grow);
  if (g01 <= 0) return;
  const ctx = canvas.getContext('2d');
  const base = parseHex(color), dark = mix(base, [40, 20, 8], 0.55), light = lighten(base, 0.6);
  const R = r * Math.sqrt(smooth(g01));
  ctx.save();
  const shadow = ctx.createRadialGradient(cx, cy + R * 0.04, R * 0.9, cx, cy + R * 0.04, R * 1.22);
  shadow.addColorStop(0, 'rgba(20,8,0,0.45)');
  shadow.addColorStop(1, 'rgba(20,8,0,0)');
  ctx.fillStyle = shadow;
  ctx.beginPath(); ctx.arc(cx, cy, R * 1.22, 0, 6.283); ctx.fill();
  ctx.beginPath(); ctx.arc(cx, cy, R, 0, 6.283); ctx.clip();
  const body = ctx.createRadialGradient(cx - R * 0.25, cy - R * 0.3, R * 0.1, cx, cy, R);
  body.addColorStop(0, `rgb(${lighten(base, 0.25)})`);
  body.addColorStop(0.75, `rgb(${base})`);
  body.addColorStop(1, `rgb(${dark})`);
  ctx.fillStyle = body;
  ctx.fillRect(cx - R, cy - R, R * 2, R * 2);
  for (let i = 0; i < BUBBLES; i++) {
    const born = hash01(seed, i, 1);
    if (born > g01 * 1.15) continue;
    const ang = hash01(seed, i, 2) * 6.283, dist = Math.sqrt(hash01(seed, i, 3)) * 0.97;
    const size = (0.012 + 0.07 * hash01(seed, i, 4) ** 3.2) * r;
    const wobble = 1.4 * Math.sin(t * 1.3 + i);
    const bx = cx + Math.cos(ang) * dist * R + wobble * 0.5;
    const by = cy + Math.sin(ang) * dist * R + wobble * 0.3;
    const pop = smooth((g01 * 1.15 - born) * 6);
    const br = size * pop;
    const tone = hash01(seed, i, 5);
    ctx.fillStyle = `rgba(${mix(base, dark, 0.2 + 0.4 * tone)},0.55)`;
    ctx.beginPath(); ctx.arc(bx, by, br, 0, 6.283); ctx.fill();
    const lit = ctx.createRadialGradient(bx - br * 0.35, by - br * 0.4, 0, bx - br * 0.2, by - br * 0.2, br);
    lit.addColorStop(0, `rgba(${light},0.85)`);
    lit.addColorStop(0.45, `rgba(${light},0.18)`);
    lit.addColorStop(1, `rgba(${light},0)`);
    ctx.fillStyle = lit;
    ctx.beginPath(); ctx.arc(bx, by, br, 0, 6.283); ctx.fill();
    ctx.lineWidth = Math.max(0.6, br * 0.12);
    ctx.strokeStyle = `rgba(${dark},0.5)`;
    ctx.beginPath(); ctx.arc(bx, by, br, 0.2, 1.5); ctx.stroke();
    ctx.strokeStyle = 'rgba(255,248,235,0.7)';
    ctx.beginPath(); ctx.arc(bx, by, br * 0.92, 3.5, 4.6); ctx.stroke();
  }
  const inner = ctx.createRadialGradient(cx, cy, R * 0.72, cx, cy, R);
  inner.addColorStop(0, 'rgba(30,12,2,0)');
  inner.addColorStop(1, 'rgba(30,12,2,0.4)');
  ctx.fillStyle = inner;
  ctx.fillRect(cx - R, cy - R, R * 2, R * 2);
  ctx.restore();
  ctx.save();
  ctx.lineWidth = Math.max(1.5, R * 0.018);
  ctx.strokeStyle = `rgba(${light},0.55)`;
  ctx.beginPath(); ctx.arc(cx, cy, R - ctx.lineWidth / 2, 3.5, 5.0); ctx.stroke();
  ctx.restore();
}

// Area-average the source down in halves, then one step to the cell grid, then scale up with no smoothing; one big step would skip pixels.
export function mosaic(canvas, source, block) {
  const ctx = canvas.getContext('2d');
  const W = canvas.width, H = canvas.height;
  ctx.clearRect(0, 0, W, H);
  if (block <= 1) { ctx.drawImage(source, 0, 0, W, H); return; }
  const make = (width, height) => Object.assign(canvas.ownerDocument.createElement('canvas'), { width, height });
  const w = Math.ceil(W / block), h = Math.ceil(H / block);
  let src = source, sw = source.width, sh = source.height;
  while (sw / 2 >= w * 2) {
    const dst = make(Math.ceil(sw / 2), Math.ceil(sh / 2));
    const d = dst.getContext('2d');
    d.imageSmoothingEnabled = true;
    d.drawImage(src, 0, 0, sw, sh, 0, 0, dst.width, dst.height);
    src = dst; sw = dst.width; sh = dst.height;
  }
  const small = make(w, h);
  const sm = small.getContext('2d');
  sm.imageSmoothingEnabled = true;
  sm.drawImage(src, 0, 0, sw, sh, 0, 0, w, h);
  ctx.imageSmoothingEnabled = false;
  ctx.drawImage(small, 0, 0, w, h, 0, 0, W, H);
}
