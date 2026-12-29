import fs from 'node:fs';
import path from 'node:path';
import { measureEffect } from './sound-measure.mjs';
import { SHORTEST_FILE_S } from './sfx-chain.mjs';

export const ACTIONS = ['tap', 'click', 'pour', 'whoosh', 'pop', 'type', 'swell', 'chime', 'drop', 'impact', 'tick', 'paper', 'card', 'switch', 'stamp', 'glitch', 'machine', 'scrape'];
export const LICENCES = ['cc0', 'pdm', 'by'];
export const MIN_PER_ACTION = 3;
export const LIMITS = { peakDb: -1, silenceShare: 0.4, leadingSilenceS: 0.15 };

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

export function advice(index) {
  const out = [];
  for (const e of index.effects) {
    const name = e.file ?? '(no file)';
    const m = e.measure;
    if (!m) { out.push(`${name}: no measure stored: run bin/vawe sound --index --measure`); continue; }
    if (m.peakDb > LIMITS.peakDb) out.push(`${name}: clips (peak ${m.peakDb} dB, above ${LIMITS.peakDb} dB)`);
    if (m.silenceShare > LIMITS.silenceShare && m.durationS > SHORTEST_FILE_S + 0.03) out.push(`${name}: ${Math.round(m.silenceShare * 100)} percent silence: trim it`);
    if (m.leadingSilenceS > LIMITS.leadingSilenceS) out.push(`${name}: ${m.leadingSilenceS} s of leading silence, it lands late on its action: trim it`);
  }
  return out;
}

export function thinActions(index) {
  const counts = new Map(actionCounts(index));
  return ACTIONS.filter((a) => (counts.get(a) ?? 0) < MIN_PER_ACTION).map((a) => {
    const n = counts.get(a) ?? 0;
    return `${a} has ${n} effect${n === 1 ? '' : 's'}: add more with bin/vawe check assets --kind audio --search "${a} sound" ...`;
  });
}

export function measureIndex(index, dir) {
  for (const e of index.effects) {
    if (e.file && fs.existsSync(path.join(dir, e.file))) {
      e.measure = measureEffect(path.join(dir, e.file));
      e.durationS = e.measure.durationS;
    }
  }
  return index;
}

export function saveIndex(index, dir) {
  fs.writeFileSync(path.join(dir, 'sounds', 'index.json'), `${JSON.stringify(index, null, 2)}\n`);
}

export function audioLine(effect, at) {
  return `<audio data-at="${at}" src="assets/sfx/${path.basename(effect.file)}"></audio>`;
}

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..', '..');
const EMPTY = 'no recorded effects yet: add CC0 files with bin/vawe check assets --kind audio --get <id> --film sounds-pack, then list them in sounds/index.json';

export function indexReport(index, dir, action) {
  if (!index.effects.length) return EMPTY;
  const bad = [...problems(index, dir), ...advice(index)].map((p) => `~ ${p}`);
  if (!action) return [...actionCounts(index).map(([a, n]) => `${a}: ${n} effect${n === 1 ? '' : 's'}`), ...thinActions(index).map((t) => `~ ${t}`), ...bad].join('\n');
  const effect = pick(index, action, `${action}:${process.env.VAWE_SOUND_SEED ?? 'vawe'}`);
  if (!effect) return `no effect for "${action}"; actions: ${actionCounts(index).map(([a]) => a).join(', ')}`;
  const length = effect.durationS === undefined ? '' : `  ${effect.durationS} s`;
  return [`${effect.file}  ${effect.licence.toUpperCase()}${length}`, audioLine(effect, '<s>'), `copy it first: cp ${effect.file} films/<name>/assets/sfx/`, ...bad].join('\n');
}

if (process.argv[1] && path.resolve(process.argv[1]) === new URL(import.meta.url).pathname) {
  const args = process.argv.slice(2);
  const action = args.find((a) => !a.startsWith('--'));
  const index = loadIndex(ROOT);
  if (args.includes('--measure')) saveIndex(measureIndex(index, ROOT), ROOT);
  console.log(indexReport(index, ROOT, action));
}
