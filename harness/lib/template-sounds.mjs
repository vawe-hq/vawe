// The limits on the sounds of the shipped templates: how many cues a film has, and in how many films one file plays. Pure.
export const MAX_CUES = 6;
export const MAX_FILMS_PER_FILE = 2;
const REASON_MIN_CHARS = 30;

const CUE = /<audio\b[^>]*>/g;
const REASON = /<meta name="sound-cues" content="([^"]*)">/;
const FILE = /\bsrc="assets\/(sfx\/[^"]+)"/;

export const cues = (html) => html.match(CUE) ?? [];
export const cueFiles = (html) => [...new Set(cues(html).map((c) => FILE.exec(c)?.[1]).filter(Boolean))].sort();

/** The problem with the number of cues as one line, or null. */
export function cueCountProblem(html) {
  const n = cues(html).length;
  if (n <= MAX_CUES) return null;
  const reason = (REASON.exec(html)?.[1] ?? '').trim();
  if (reason.length >= REASON_MIN_CHARS) return null;
  return `${n} sound cues, the limit is ${MAX_CUES}: cut the cues that no viewer would miss, or say why the sound is the idea of the film in <meta name="sound-cues" content="...">`;
}

/** films: [{ id, sounds: [{ name, hash }] }]. One line per sound that plays in too many films. */
export function reuseProblems(films) {
  const byHash = new Map();
  for (const { id, sounds } of films) {
    for (const { name, hash } of sounds) {
      const row = byHash.get(hash) ?? { name, ids: new Set() };
      row.ids.add(id);
      byHash.set(hash, row);
    }
  }
  return [...byHash.values()]
    .filter((r) => r.ids.size > MAX_FILMS_PER_FILE)
    .map((r) => `${r.name} plays in ${r.ids.size} films (${[...r.ids].join(', ')}), the limit is ${MAX_FILMS_PER_FILE}: pick another file with bin/vawe sound --index <action>`);
}
