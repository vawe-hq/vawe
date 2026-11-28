import fs from 'node:fs';
import path from 'node:path';

export const ACTIONS = ['tap', 'click', 'pour', 'whoosh', 'pop', 'type', 'swell', 'chime', 'drop', 'impact', 'tick'];
export const LICENCES = ['cc0', 'pdm', 'by'];

export function loadIndex(dir) {
  const file = path.join(dir, 'sounds', 'index.json');
  if (!fs.existsSync(file)) return { version: 1, effects: [] };
  const index = JSON.parse(fs.readFileSync(file, 'utf8'));
  return { version: index.version ?? 1, effects: Array.isArray(index.effects) ? index.effects : [] };
}

function hash(seed) {
  let h = 2166136261;
  for (const ch of String(seed)) h = Math.imul(h ^ ch.codePointAt(0), 16777619) >>> 0;
  return h;
}

export function pick(index, action, seed) {
  const pool = index.effects.filter((e) => e.action === action).sort((a, b) => a.file.localeCompare(b.file));
  return pool.length ? pool[hash(seed) % pool.length] : null;
}

export function actionCounts(index) {
  const counts = new Map();
  for (const e of index.effects) counts.set(e.action, (counts.get(e.action) ?? 0) + 1);
  return [...counts].sort((a, b) => a[0].localeCompare(b[0]));
}

export function problems(index, dir) {
  const out = [];
  for (const e of index.effects) {
    const name = e.file ?? '(no file)';
    if (!ACTIONS.includes(e.action)) out.push(`${name}: unknown action "${e.action}"`);
    if (!LICENCES.includes(e.licence)) out.push(`${name}: bad licence "${e.licence}" (use ${LICENCES.join(', ')})`);
    if (e.licence === 'by' && !e.credit) out.push(`${name}: a BY effect needs a credit`);
    if (!e.file || !fs.existsSync(path.join(dir, e.file))) out.push(`${name}: file is missing`);
  }
  return out;
}

export function audioLine(effect, at) {
  return `<audio data-at="${at}" src="assets/sfx/${path.basename(effect.file)}"></audio>`;
}

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..', '..');
const EMPTY = 'no recorded effects yet: add CC0 files with bin/vawe check assets --kind audio --get <id> --film sounds-pack (see guides/ASSETS.md), then list them in sounds/index.json';

export function indexReport(index, dir, action) {
  if (!index.effects.length) return EMPTY;
  const bad = problems(index, dir).map((p) => `~ ${p}`);
  if (!action) return [...actionCounts(index).map(([a, n]) => `${a}: ${n} effect${n === 1 ? '' : 's'}`), ...bad].join('\n');
  const effect = pick(index, action, `${action}:${process.env.VAWE_SOUND_SEED ?? 'vawe'}`);
  if (!effect) return `no effect for "${action}"; actions: ${actionCounts(index).map(([a]) => a).join(', ')}`;
  const length = effect.durationS === undefined ? '' : `  ${effect.durationS} s`;
  return [`${effect.file}  ${effect.licence.toUpperCase()}${length}`, audioLine(effect, '<s>'), `copy it first: cp ${effect.file} films/<name>/assets/sfx/`, ...bad].join('\n');
}

if (process.argv[1] && path.resolve(process.argv[1]) === new URL(import.meta.url).pathname) {
  console.log(indexReport(loadIndex(ROOT), ROOT, process.argv[2]));
}
