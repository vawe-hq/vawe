// A fix list that survives between critiques: each critique is parsed into findings, and a finding of the
// older critique that has no close match in the newest one counts as fixed. Advice only, never a gate.

const STOP = new Set(['the', 'a', 'an', 'of', 'to', 'and', 'or', 'in', 'on', 'for', 'is', 'it', 'its', 'with', 'at', 'as', 'by', 'not', 'no', 'fix', 'from', 'that', 'this', 'are', 'but', 'then']);

/** The bullet lines that open with a [time] tag, with their time and a token set. */
export function findingsOf(markdown) {
  return markdown.split('\n').filter((l) => /^\s*- \[[^\]]+\]/.test(l)).map((line) => {
    const tag = /\[([^\]]+)\]/.exec(line)[1];
    const time = Number(/(\d+(?:\.\d+)?)\s*s/.exec(tag)?.[1] ?? NaN);
    const text = line.replace(/^\s*- \[[^\]]+\]\s*/, '').replace(/`[^`]*`/g, ' ');
    const tokens = new Set((text.toLowerCase().match(/[a-z]{3,}/g) ?? []).filter((t) => !STOP.has(t)));
    const status = /^(FIXED|NOT FIXED|PARTLY|MOVED)/.exec(text)?.[1] ?? null;
    return { tag, time, status, text: text.split(' fix:')[0].trim(), tokens };
  });
}

const jaccard = (a, b) => { const hit = [...a].filter((t) => b.has(t)).length; return hit / (a.size + b.size - hit || 1); };

/** A finding of the newest critique is "still open" when an older one matches it; "new" when none does; an older one with no match is "closed". */
export function diffCritiques(older, rawNewer, threshold = 0.4) {
  // A critic that re-checks the last fix list writes "FIXED: ..." or "NOT FIXED: ..." lines: those are verdicts, not new findings.
  const verdicts = rawNewer.filter((f) => f.status);
  const newer = rawNewer.filter((f) => !f.status);
  const near = (f, list) => list.some((g) => (Number.isNaN(f.time) || Number.isNaN(g.time) || Math.abs(f.time - g.time) <= 1.5) && jaccard(f.tokens, g.tokens) >= threshold);
  return {
    open: [...newer.filter((f) => near(f, older)), ...verdicts.filter((f) => f.status !== 'FIXED')],
    fresh: newer.filter((f) => !near(f, older)),
    closed: verdicts.some((f) => f.status === 'FIXED') ? verdicts.filter((f) => f.status === 'FIXED') : older.filter((f) => !near(f, newer)),
  };
}

export const fixLines = ({ open, fresh, closed }) => [
  `closed since the last critique: ${closed.length}`,
  `still open: ${open.length}`,
  ...open.map((f) => `  open [${f.tag}] ${f.text.slice(0, 110)}`),
  `new: ${fresh.length}`,
  ...fresh.map((f) => `  new [${f.tag}] ${f.text.slice(0, 110)}`),
];
