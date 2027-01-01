export const REFERENCES_MIN = 3;

const line = (key) => new RegExp(`^\\W*${key}[ \\t]*:[ \\t]*[^\\s\\[].{9,}`, 'im');
const FRAME_REFERENCE = /^\s*[-*|].*[\w~./-]+\.(png|jpe?g|webp|mp4)\b/i;

/** What a DESIGN.md does not say yet about its direction: the one-sentence concept, what it rules out, and the frames it learns from. */
export function directionGaps(design) {
  const gaps = [];
  if (!line('concept').test(design)) gaps.push('"Concept: <one sentence that would be false for a rival>"');
  if (!line('(it[ \\t]+)?rules[ \\t]+out').test(design)) gaps.push('"Rules out: <the looks this concept refuses>"');
  const references = (design.split(/^##[ \t]+references\b.*$/im)[1] ?? '').split(/^##[ \t]/m)[0].split('\n').filter((l) => FRAME_REFERENCE.test(l)).length;
  if (references < REFERENCES_MIN) gaps.push(`a "## References" list with ${REFERENCES_MIN} frames (path, and the one thing each teaches), it has ${references}`);
  return gaps;
}
