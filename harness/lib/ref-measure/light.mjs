// The key light of a film from its luminance: which side is brighter and how gradually it falls off. Frames decoded by decode.mjs.
const GRID_W = 32;
const SAMPLE_FRAMES = 24;
const MIN_FRAMES = 3;
// Below 10% of full scale the tonal spread is compression noise, not a light.
const MIN_RANGE = 25;
// A centroid within 2% of the frame size from the centre is a symmetric frame: no side is brighter.
const MIN_OFFSET = 0.02;

const r3 = (v) => Math.round(v * 1000) / 1000;
const median = (xs) => { const s = [...xs].sort((a, b) => a - b); return s[s.length >> 1]; };

function cellMeans(gray, w, h, gw) {
  const gh = Math.max(2, Math.round((gw * h) / w));
  const sum = new Float64Array(gw * gh), cnt = new Float64Array(gw * gh);
  for (let y = 0; y < h; y++) {
    const cy = Math.min(gh - 1, Math.floor((y * gh) / h));
    for (let x = 0; x < w; x++) {
      const c = cy * gw + Math.min(gw - 1, Math.floor((x * gw) / w));
      sum[c] += gray[y * w + x];
      cnt[c]++;
    }
  }
  return { gh, map: sum.map((s, i) => s / cnt[i]) };
}

function mean3(map, gw, gh, x, y) {
  let s = 0, n = 0;
  for (let yy = Math.max(0, y - 1); yy <= Math.min(gh - 1, y + 1); yy++) {
    for (let xx = Math.max(0, x - 1); xx <= Math.min(gw - 1, x + 1); xx++) { s += map[yy * gw + xx]; n++; }
  }
  return s / n;
}

function blur3(map, gw, gh) {
  return Float64Array.from(map, (_, i) => mean3(map, gw, gh, i % gw, Math.floor(i / gw)));
}

/** The light of one gray frame: { x, y, softness } or null when the frame is too flat or symmetric. Pure. */
export function lightOfFrame(gray, w, h) {
  const { gh, map: raw } = cellMeans(gray, w, h, GRID_W);
  const map = blur3(raw, GRID_W, gh);
  let lo = Infinity, hi = -Infinity;
  for (const v of map) { lo = Math.min(lo, v); hi = Math.max(hi, v); }
  const range = hi - lo;
  if (range < MIN_RANGE) return null;
  let mass = 0, cx = 0, cy = 0;
  for (let y = 0; y < gh; y++) for (let x = 0; x < GRID_W; x++) {
    const m = map[y * GRID_W + x] - lo;
    mass += m; cx += m * ((x + 0.5) / GRID_W - 0.5); cy += m * ((y + 0.5) / gh - 0.5);
  }
  const ox = cx / mass, oy = cy / mass, len = Math.hypot(ox, oy);
  if (len < MIN_OFFSET) return null;
  let peak = 0;
  for (let y = 0; y < gh - 1; y++) for (let x = 0; x < GRID_W - 1; x++) {
    const i = y * GRID_W + x;
    peak = Math.max(peak, Math.hypot(map[i + 1] - map[i], map[i + GRID_W] - map[i]));
  }
  // The 3 by 3 blur spreads a hard edge over 3 cells, so its step is a third of the range; an even ramp across the frame steps 1 / GRID_W.
  const step = peak / range, soft = 1 - (step - 1 / GRID_W) / (1 / 3 - 1 / GRID_W);
  return { x: ox / len, y: oy / len, softness: Math.min(1, Math.max(0, soft)) };
}

/** `{ direction: {x, y}, softness }`, the median over sampled frames, or null when fewer than 3 frames carry a light. x and y point from the centre to the brighter side (y down). */
export function measureLight(V) {
  const picks = Math.min(SAMPLE_FRAMES, V.n);
  const found = [];
  for (let k = 0; k < picks; k++) {
    const l = lightOfFrame(V.frame(Math.floor(((k + 0.5) * V.n) / picks)), V.w, V.h);
    if (l) found.push(l);
  }
  if (found.length < MIN_FRAMES) return null;
  const x = median(found.map((l) => l.x)), y = median(found.map((l) => l.y)), len = Math.hypot(x, y);
  if (len === 0) return null;
  return { direction: { x: r3(x / len), y: r3(y / len) }, softness: r3(median(found.map((l) => l.softness))) };
}
