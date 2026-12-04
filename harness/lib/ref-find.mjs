// Pure parsing and ranking for `vawe refs find`: no network, no files except the keyword bank.
import fs from 'node:fs';
import path from 'node:path';

export const JUNK = ['tutorial', 'how to', 'free template', 'download', 'reaction', 'after effects', 'premiere', 'course', 'review', 'unboxing', 'template', 'fiverr', 'for sale', 'custom logo'];
export const MAX_PHRASES = 3;
const BANK = path.resolve(import.meta.dirname, '../data/ref-keywords.json');

export const searchArgs = (words, n) => [`ytsearch${n}:${words}`, '--flat-playlist', '--print', '%(id)s|%(duration)s|%(view_count)s|%(title)s|%(channel)s'];

const num = (s) => (/^\d+(\.\d+)?$/.test(s) ? Number(s) : null);

/** Printed yt-dlp lines to rows { id, seconds, views, title, channel }; a line with no id or a bad shape is skipped. */
export function parseRows(text) {
  const rows = [];
  for (const line of String(text).split('\n')) {
    const parts = line.trim().split('|');
    if (parts.length < 5 || !parts[0]) continue;
    const [id, seconds, views] = parts;
    rows.push({ id, seconds: num(seconds), views: num(views), channel: parts.at(-1), title: parts.slice(3, -1).join('|') });
  }
  return rows;
}

export const isJunk = (title) => JUNK.some((w) => title.toLowerCase().includes(w));

/** Keeps the rows with a duration up to maxS that are not junk and not in knownIds, dedupes by id, ranks by views (null last). */
export function rankRows(rows, { maxS = 45, knownIds = [] } = {}) {
  const known = new Set(knownIds);
  const seen = new Set();
  const kept = rows.filter((r) => {
    if (r.seconds === null || r.seconds <= 0 || r.seconds > maxS || known.has(r.id) || isJunk(r.title) || seen.has(r.id)) return false;
    seen.add(r.id);
    return true;
  });
  return kept.sort((a, b) => (b.views ?? -1) - (a.views ?? -1));
}

export function kindPhrases(kind, { all = false, bank = JSON.parse(fs.readFileSync(BANK, 'utf8')) } = {}) {
  const phrases = bank[kind];
  if (!phrases) throw new Error(`unknown kind "${kind}": use one of ${Object.keys(bank).join(', ')}`);
  return all ? phrases : phrases.slice(0, MAX_PHRASES);
}

export function tableLines(rows) {
  if (!rows.length) return ['no rows left: try other words, or a larger --max-s'];
  const lines = rows.map((r, i) => `${String(i + 1).padStart(2)}. ${r.id}  ${String(Math.round(r.seconds)).padStart(3)}s  ${(r.views === null ? 'NA' : String(r.views)).padStart(9)} views  ${r.title}  (${r.channel})`);
  return [...lines, `next: bin/vawe refs add https://www.youtube.com/watch?v=${rows[0].id}`];
}
