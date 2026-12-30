export const PAPER = '#f1eadb';
export const DEEP = '#0a52ff';

export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const lerp = (a, b, u) => a + (b - a) * u;
export const span = (t, a, b) => clamp((t - a) / (b - a));

// The playhead of the vawe mark: shield head on a thin line, tip at (0, 0).
export const playhead = (height, colour = PAPER) =>
  `<svg width="40" height="${height}" viewBox="-20 0 40 ${height}" style="overflow:visible;display:block">` +
  `<path fill="${colour}" d="M-18 0H18V24L4 38V${height}H-4V38L-18 24Z"/></svg>`;

export function grain(canvas, alpha = 0.13) {
  canvas.width = 1920;
  canvas.height = 1080;
  const g = canvas.getContext('2d');
  let a = 7;
  const rand = () => { a = (Math.imul(a, 48271) >>> 0) % 2147483647; return a / 2147483647; };
  for (const [colour, count] of [[PAPER, 9000], ['#0030a8', 9000]]) {
    g.fillStyle = colour;
    g.globalAlpha = alpha * 2;
    for (let i = 0; i < count; i++) g.fillRect(Math.floor(rand() * 960) * 2, Math.floor(rand() * 540) * 2, 2, 2);
  }
}
