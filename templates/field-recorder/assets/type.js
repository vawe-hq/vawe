const $ = (id) => document.getElementById(id);
const cl = (x) => Math.min(1, Math.max(0, x));
const out = (k) => k >= 1 ? 1 : 1 - Math.pow(2, -10 * k);

// [word key, layer, x, y, size, from, to, class, widest]
const LINES = (W) => [
  [W.hook, 'over', 96, 74, 235, -0.25, 1.78, 'w', 1720],
  [W.hookNote, 'over', 104, 296, 60, 0.4, 1.72, 'm'],
  [W.maker, 'under', 96, 70, 300, 3.25, 5.45, 'w', 1730],
  [W.model, 'under', 1290, 380, 430, 3.55, 5.45, 'w red', 540],
  ...W.detail.split(/,\s*/).map((s, i) => [s, 'over', 1330, 760 + i * 68, 52, 4.0 + i * 0.14, 5.45, 'm']),
  ...W.line.split(/(?<=places,)\s/).flatMap((s) => s.split(/(?<=^\S+|not)\s/)).map((s, i) => [s, 'over', 100, 250 + i * 150, 150, 5.65 + i * 0.12, 6.76, 'w', 880, 'line']),
  [W.rain, 'over', 104, 84, 300, 7.75, 9.34, 'w on', 1100],
  [W.rainNote, 'over', 112, 362, 56, 8.0, 9.34, 'm on'],
  [W.market, 'over', 820, 790, 190, 12.05, 15.3, 'w on', 1010],
  [W.marketNote, 'over', 826, 962, 56, 12.35, 15.3, 'm on'],
  [W.forest, 'over', 100, 770, 220, 16.05, 18.65, 'w on', 1100],
  [W.forestNote, 'over', 106, 958, 56, 16.35, 18.65, 'm on'],
  [W.harbour, 'over', 100, 110, 150, 19.9, 22.45, 'w', 1100],
  [W.harbourNote, 'over', 106, 266, 56, 20.4, 22.45, 'm'],
  ...W.press.split(' ').map((s, i) => [s, 'over', 96, 330 + i * 190, 190, 22.72 + i * 0.1, 23.4, 'w on', 610]),
  ...W.all.split(/\s(?=of)/).map((s, i) => [s, 'over', 92, 66 + i * 190, 210, 24.6 + i * 0.22, 27.12, 'w on', 1500]),
  [W.maker + ' ' + W.model, 'over', 900, 306, 150, 28.35, 99, 'w', 930],
  [W.line, 'over', 906, 484, 52, 28.7, 99, 'm line'],
  [W.price, 'over', 900, 624, 130, 29.2, 99, 'w red', 420],
  [W.ships, 'over', 1300, 664, 46, 29.45, 99, 'm'],
];

export function buildType(words) {
  const keys = Object.entries(words);
  const items = LINES(words).map(([text, layer, x, y, size, from, to, cls, widest, group]) => {
    const el = document.createElement('div');
    const key = keys.find(([, w]) => w === text)?.[0];
    if (key && !$('w-' + key)) el.id = 'w-' + key;
    el.className = cls; el.textContent = text;
    Object.assign(el.style, { left: x + 'px', top: y + 'px', fontSize: size + 'px' });
    $(layer).appendChild(el);
    return { el, size, from, to, widest, group };
  });
  let fitted = false;
  const fit = () => {
    if (fitted || !document.fonts.check('900 100px Any')) return;
    fitted = true;
    const sizes = items.map(({ el, size, widest }) => widest && el.offsetWidth > widest ? size * widest / el.offsetWidth : size);
    items.forEach(({ el, group }, i) => { el.style.fontSize = Math.min(...sizes.filter((_, j) => group ? items[j].group === group : j === i)) + 'px'; });
  };
  return (t) => {
    fit();
    for (const { el, from, to } of items) {
      const on = t >= from && t < to + 0.22;
      el.style.visibility = on ? 'visible' : 'hidden';
      if (!on) continue;
      const a = out(cl((t - from) / 0.6)), b = cl((t - to) / 0.22) ** 2;
      el.style.clipPath = `inset(${b * 110 - 10}% -10% ${(1 - a) * 110 - 10}% -10%)`;
      el.style.transform = `translateY(${(1 - a) * 70 - b * 40}px)`;
    }
  };
}
