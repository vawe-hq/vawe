// Every shape on screen that reads as sound comes from here: 0..1 at position x (0..1) and second t.
export const hash = (a, b = 0) => { const s = Math.sin(a * 127.1 + b * 311.7) * 43758.5453; return s - Math.floor(s); };
const noise = (x, seed) => {
  const i = Math.floor(x), f = x - i, k = f * f * (3 - 2 * f);
  return hash(i, seed) * (1 - k) + hash(i + 1, seed) * k;
};
const VOICE = {
  voice: (x, t) => noise(x * 14 + t * 3, 1) * 0.65 + noise(x * 47 - t * 6, 2) * 0.35,
  rain: (x, t) => 0.2 + 0.55 * noise(x * 90 + t * 31, 3) * noise(x * 23 - t * 11, 4) + 0.5 * noise(x * 60 + t * 17, 5) ** 6,
  market: (x, t) => 0.1 + 1.3 * noise(x * 7 - t * 2.3, 6) * noise(x * 31 + t * 5, 7),
  forest: (x, t) => 0.08 + noise(x * 17 - t * 2.6, 8) ** 5 * 1.1 + 0.08 * noise(x * 60 + t * 2, 9),
  harbour: (x, t) => 0.22 + 0.2 * Math.sin(x * 9 - t * 1.5) + 0.22 * noise(x * 6 - t * 0.5, 10),
  train: (x, t) => {
    const beat = (t * 2.2 - x * 1.6) % 1, knock = (p, fall) => Math.min(1, p * 9) * Math.exp(-p * fall), clack = knock((beat + 1) % 1, 6) + knock((beat + 0.72) % 1, 8) * 0.7;
    return Math.min(1, 0.12 + clack * (0.55 + 0.45 * noise(x * 40, 11)));
  },
};
export const amp = (kind, x, t) => Math.min(1, Math.max(0, VOICE[kind](x, t)));
