// The text of each pitch step lives in prompts/pitch/<name>.md (see its README). VAWE_PITCH_DIR points at a copy to try a change; a file missing there falls back.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HOME = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../prompts/pitch');

/** The file `name`.md as text with each {{slot}} filled; an unknown slot throws, so a renamed slot cannot go out empty. */
export function pitchPrompt(name, slots = {}) {
  const alt = process.env.VAWE_PITCH_DIR ? path.resolve(process.env.VAWE_PITCH_DIR, `${name}.md`) : null;
  const file = alt && fs.existsSync(alt) ? alt : path.join(HOME, `${name}.md`);
  return fs.readFileSync(file, 'utf8').replace(/\{\{(\w+)\}\}/g, (_, key) => {
    if (!(key in slots)) throw new Error(`prompts/pitch/${name}.md: no value for {{${key}}}`);
    return String(slots[key]);
  }).trim();
}

/** The question lines of mine.md as [[key, question]], in order. */
export function mineQuestions(average = '[the blind-run film]') {
  return pitchPrompt('mine', { average }).split('\n')
    .map((l) => /^- (\w+):\s*(.+)$/.exec(l)).filter(Boolean).map((m) => [m[1], m[2]]);
}
