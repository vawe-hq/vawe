// The chosen idea, as the page shows it: elements marked data-idea="<name>". A sample says which marks
// are visible at one second; this finds the seconds where two or more marks are on screen together.

/** samples: [{ t, visible: ['date', 'bloom'] }] -> { ideas: { name: [first, last] }, together: [[from, to]] } */
export function ideaOverlap(samples, step) {
  const ideas = {};
  for (const { t, visible } of samples) for (const name of visible) ideas[name] = [Math.min(ideas[name]?.[0] ?? t, t), Math.max(ideas[name]?.[1] ?? t, t)];
  const together = [];
  for (const { t, visible } of samples) {
    if (new Set(visible).size < 2) continue;
    const last = together.at(-1);
    if (last && t - last[1] <= step * 1.01) last[1] = t;
    else together.push([t, t]);
  }
  return { ideas, together };
}

export function ideaLines({ ideas, together }, names) {
  const missing = names.filter((n) => !ideas[n]);
  const lines = Object.entries(ideas).map(([n, [a, b]]) => `${n}: on screen ${a.toFixed(2)}-${b.toFixed(2)} s`);
  if (missing.length) lines.push(`~ never visible: ${missing.join(', ')}`);
  if (names.length > 1 && !together.length) lines.push(`~ ${names.join(' and ')} are never on screen together: the idea needs them in one frame`);
  if (together.length) lines.push(`together: ${together.map(([a, b]) => `${a.toFixed(2)}-${b.toFixed(2)} s`).join(', ')}`);
  return lines;
}
