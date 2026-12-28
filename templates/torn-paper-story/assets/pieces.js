import { rng } from '../../../core/motion/springs.js';
import { noise2 } from '../../../core/surfaces/material.js';

export function canvas(w, h) {
  const c = document.createElement('canvas');
  c.width = Math.ceil(w); c.height = Math.ceil(h);
  return c;
}

export function tracePath(g, pts) {
  g.beginPath();
  pts.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
  g.closePath();
}

/* A torn edge wanders at two scales and frays; a scissor edge only wobbles. */
export function torn(points, seed, rough, step = 7) {
  const r = rng(seed), out = [];
  points.forEach(([x, y], i) => {
    const [nx, ny] = points[(i + 1) % points.length];
    const len = Math.hypot(nx - x, ny - y) || 1, n = Math.max(1, Math.round(len / step));
    let drift = 0;
    for (let k = 0; k < n; k++) {
      const u = k / n, taper = Math.min(1, Math.min(u, 1 - u) * 8);
      drift = drift * 0.82 + (r() - 0.5) * rough * 0.7;
      const j = (drift + (r() - 0.5) * rough * 0.55) * taper;
      out.push([x + (nx - x) * u - ((ny - y) / len) * j, y + (ny - y) * u + ((nx - x) / len) * j]);
    }
  });
  return out;
}

export const rect = (w, h, x = 0, y = 0) => [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];

export function speckle(g, w, h, seed, count, [dark, light] = ['rgba(60,48,30,0.16)', 'rgba(255,253,244,0.55)']) {
  const r = rng(seed);
  g.lineWidth = 1;
  for (let i = 0; i < count; i++) {
    const x = r() * w, y = r() * h, a = r() * 6.283, l = 1 + r() * r() * 11;
    g.strokeStyle = r() < 0.6 ? dark : light;
    g.beginPath(); g.moveTo(x, y); g.lineTo(x + Math.cos(a) * l, y + Math.sin(a) * l); g.stroke();
  }
}

/* A torn scrap: white fibre core showing past the printed face, loose hairs on the edge. */
export function scrap(w, h, seed, fill, print, { rough = 9, core = '#f7f2e4', lip = 7, pad = 30, shape } = {}) {
  const c = canvas(w + pad * 2, h + pad * 2), g = c.getContext('2d');
  g.translate(pad, pad);
  const base = shape ?? rect(w, h);
  const outer = torn(base, seed, rough);
  const cx = w / 2, cy = h / 2, r = rng(seed + 5);
  const inner = outer.map(([x, y], i) => {
    const d = Math.hypot(x - cx, y - cy) || 1;
    const back = lip * (0.15 + 1.7 * Math.abs(noise2(seed + 9, i * 0.09, 0.5) - 0.3));
    return [x - ((x - cx) / d) * back, y - ((y - cy) / d) * back];
  });
  g.strokeStyle = core;
  g.lineWidth = 0.8;
  outer.forEach(([x, y]) => {
    if (r() > 0.55) return;
    const a = r() * 6.283, l = 2 + r() * 5;
    g.beginPath(); g.moveTo(x, y); g.lineTo(x + Math.cos(a) * l, y + Math.sin(a) * l); g.stroke();
  });
  g.fillStyle = core; tracePath(g, outer); g.fill();
  g.save(); tracePath(g, inner); g.clip();
  g.fillStyle = fill; g.fillRect(-pad, -pad, w + pad * 2, h + pad * 2);
  print?.(g, w, h);
  speckle(g, w, h, seed + 1, Math.round((w * h) / 420));
  g.restore();
  const shadow = canvas(c.width, c.height), s = shadow.getContext('2d');
  s.translate(pad, pad); s.fillStyle = '#1c130a'; tracePath(s, outer); s.fill();
  return { img: c, shadow, w: c.width, h: c.height };
}

export function tape(w, h, seed) {
  const c = canvas(w + 24, h + 24), g = c.getContext('2d'), r = rng(seed);
  g.translate(12, 12);
  const left = [], right = [];
  for (let y = 0; y <= h; y += 6) {
    left.push([r() * 9, y]);
    right.push([w - r() * 9, y]);
  }
  tracePath(g, [...left, ...right.reverse()]);
  g.save(); g.clip();
  g.fillStyle = 'rgba(222,206,160,0.66)'; g.fillRect(-12, 0, w + 24, h);
  for (let i = 0; i < w / 5; i++) {
    g.fillStyle = r() < 0.5 ? 'rgba(255,250,225,0.22)' : 'rgba(130,108,62,0.12)';
    g.fillRect(r() * w, 0, 1 + r() * 2, h);
  }
  speckle(g, w, h, seed, 90);
  g.restore();
  return { img: c, w: c.width, h: c.height };
}

/* tone(x, y) gives ink density 0..1 and mask(x, y) says where paper exists. */
export function halftone(w, h, tone, mask, { pitch = 6.2, ink = '#17140f', paper = '#e9e4d6', angle = 0.78 } = {}) {
  const c = canvas(w, h), g = c.getContext('2d');
  g.fillStyle = paper; g.fillRect(0, 0, w, h);
  g.fillStyle = ink;
  const ca = Math.cos(angle), sa = Math.sin(angle), R = Math.hypot(w, h);
  for (let v = -R; v < R; v += pitch) {
    for (let u = -R; u < R; u += pitch) {
      const x = u * ca - v * sa, y = u * sa + v * ca;
      if (x < -pitch || y < -pitch || x > w + pitch || y > h + pitch || !mask(x, y)) continue;
      const d = Math.min(1, Math.max(0, tone(x, y)));
      if (d < 0.03) continue;
      g.beginPath(); g.arc(x, y, pitch * 0.69 * Math.sqrt(d), 0, 6.2832); g.fill();
    }
  }
  return c;
}

/* A printed picture cut out with scissors, leaving a thin white margin. */
export function cutout(print, outline, seed, margin = 9) {
  const pad = margin + 16;
  const c = canvas(print.width + pad * 2, print.height + pad * 2), g = c.getContext('2d');
  g.translate(pad, pad);
  const cut = torn(outline, seed, 2.2, 22);
  g.lineJoin = 'round';
  g.strokeStyle = '#f6f2e6'; g.lineWidth = margin * 2; tracePath(g, cut); g.stroke();
  g.fillStyle = '#f6f2e6'; g.fill();
  g.save(); tracePath(g, outline); g.clip(); g.drawImage(print, 0, 0);
  speckle(g, print.width, print.height, seed + 3, Math.round((print.width * print.height) / 1500), ['rgba(40,30,20,0.2)', 'rgba(255,255,240,0.4)']);
  g.restore();
  const shadow = canvas(c.width, c.height), s = shadow.getContext('2d');
  s.translate(pad, pad); s.fillStyle = s.strokeStyle = '#1c130a'; s.lineJoin = 'round'; s.lineWidth = margin * 2;
  tracePath(s, cut); s.stroke(); s.fill();
  return { img: c, shadow, w: c.width, h: c.height };
}

export function moon(R, seed, farSide = false) {
  const D = R * 2, height = new Float32Array(D * D), albedo = new Float32Array(D * D), r = rng(seed);
  const maria = farSide ? [[0.34, -0.42, 0.14], [-0.3, 0.55, 0.2]]
    : [[-0.34, -0.36, 0.34], [0.14, -0.4, 0.22], [0.36, -0.14, 0.24], [-0.56, 0.06, 0.28], [-0.2, 0.3, 0.17], [0.5, 0.2, 0.16]];
  for (let y = 0; y < D; y++) {
    for (let x = 0; x < D; x++) {
      const u = (x - R) / R, v = (y - R) / R, i = y * D + x;
      const warp = (noise2(seed, u * 4, v * 4) - 0.5) * 0.3 + (noise2(seed + 1, u * 11, v * 11) - 0.5) * 0.12;
      let dark = 0;
      for (const [mx, my, mr] of maria) dark = Math.max(dark, Math.min(1, Math.max(0, (mr - Math.hypot(u - mx, v - my) - warp) * 9)));
      albedo[i] = (farSide ? 0.7 : 0.86) - dark * 0.42 + (noise2(seed + 2, u * 9, v * 9) - 0.5) * 0.22 + (noise2(seed + 3, u * 34, v * 34) - 0.5) * 0.14;
    }
  }
  const craters = farSide ? 760 : 300;
  for (let n = 0; n < craters; n++) {
    const a = r() * 6.283, d = Math.sqrt(r()) * 0.98;
    const size = n < (farSide ? 9 : 5) ? 0.09 + r() * 0.08 : 0.012 + Math.pow(r(), 3) * 0.07;
    const cx = R + Math.cos(a) * d * R, cy = R + Math.sin(a) * d * R, cr = size * R, reach = Math.ceil(cr * 1.6);
    const ray = !farSide && n === 2;
    for (let y = Math.max(0, Math.floor(cy - reach)); y < Math.min(D, cy + reach); y++) {
      for (let x = Math.max(0, Math.floor(cx - reach)); x < Math.min(D, cx + reach); x++) {
        const q = Math.hypot(x - cx, y - cy) / cr;
        if (q > 1.6) continue;
        const bowl = q < 1 ? (q * q - 1) * 0.55 : 0, rim = Math.exp(-(q - 1) * (q - 1) * 14) * 0.32;
        height[y * D + x] += (bowl + rim) * cr * 0.42;
        if (ray && q < 1.6) albedo[y * D + x] += (1.6 - q) * 0.12;
      }
    }
  }
  return (x, y) => {
    const px = Math.min(D - 2, Math.max(1, Math.round(x))), py = Math.min(D - 2, Math.max(1, Math.round(y))), i = py * D + px;
    const u = (x - R) / R, v = (y - R) / R, z = Math.sqrt(Math.max(0, 1 - u * u - v * v));
    const gx = (height[i + 1] - height[i - 1]) / 2, gy = (height[i + D] - height[i - D]) / 2;
    const light = Math.max(0, (-(u - gx * 0.9) * 0.45 - (v - gy * 0.9) * 0.4 + z * 0.8));
    const lum = albedo[i] * Math.min(1.12, 0.2 + light * 0.95);
    return 1 - Math.min(1, Math.max(0, (lum - 0.12) * 1.3));
  };
}

export const disc = (r, n = 90) => Array.from({ length: n }, (_, i) => [r + Math.cos((i / n) * 6.2832) * r, r + Math.sin((i / n) * 6.2832) * r]);

export function moonPiece(R, seed, farSide, opts, margin) {
  const print = halftone(R * 2, R * 2, moon(R, seed, farSide), (x, y) => Math.hypot(x - R, y - R) < R + 4, opts);
  return cutout(print, disc(R), seed + 4, margin);
}

export function earthPiece(R, seed) {
  const tone = (x, y) => {
    const u = (x - R) / R, v = (y - R) / R, z = Math.sqrt(Math.max(0, 1 - u * u - v * v));
    const lon = Math.atan2(u, z), lat = v;
    const land = noise2(seed, lon * 2.2 + 3, lat * 2.6) * 0.7 + noise2(seed + 1, lon * 6, lat * 7) * 0.3 > 0.54;
    const cloud = Math.max(0, noise2(seed + 2, lon * 3 + lat * 2, lat * 8) - 0.62) * 2.2;
    const shade = Math.max(0, -u * 0.45 - v * 0.4 + z * 0.8);
    return (land ? 0.3 : 0.78) - cloud + (0.75 - shade) * 0.55;
  };
  const print = halftone(R * 2, R * 2, tone, (x, y) => Math.hypot(x - R, y - R) < R + 4, { pitch: 6.4, ink: '#1e4560', paper: '#e6e1d0' });
  return cutout(print, disc(R), seed + 4, 8);
}

/* A studio photograph drawn by hand: paint in greys, then screen it like newsprint. */
export function photo(w, h, outline, paint, seed, margin = 9) {
  const c = canvas(w, h), g = c.getContext('2d');
  paint(g, w, h);
  const data = g.getImageData(0, 0, w, h).data;
  const at = (x, y) => (Math.min(h - 1, Math.max(0, Math.round(y))) * w + Math.min(w - 1, Math.max(0, Math.round(x)))) * 4;
  const tone = (x, y) => 1 - data[at(x, y)] / 255 + (noise2(seed, x / 5, y / 5) - 0.5) * 0.24;
  const print = halftone(w, h, tone, (x, y) => data[at(x, y) + 3] > 0, { pitch: 4.4 });
  return cutout(print, outline, seed, margin);
}
