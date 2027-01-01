import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from './is-main.mjs';
import { measureEffect } from './sound-measure.mjs';
import { SHORTEST_FILE_S } from './sfx-chain.mjs';

export const ACTIONS = ['tap', 'click', 'pour', 'whoosh', 'pop', 'type', 'swell', 'chime', 'drop', 'impact', 'tick', 'paper', 'card', 'switch', 'stamp', 'glitch',
  'appear', 'boom', 'celebration', 'data', 'digital', 'foley', 'interface', 'machine', 'money', 'motion', 'notify', 'phone', 'prop', 'scrape', 'shape', 'shimmer', 'sting', 'time', 'tone', 'writing'];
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
    if (!e.source?.startsWith('https://')) out.push(`${name}: no source page URL`);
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
    // A row with use_for ships its own hit second, so its lead-in and tail are part of the sound.
    if (e.use_for) continue;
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
      const { syncS, ...measure } = measureEffect(path.join(dir, e.file));
      e.measure = measure;
      e.durationS = measure.durationS;
      e.sync ??= syncS;
    }
  }
  return index;
}

export function saveIndex(index, dir) {
  fs.writeFileSync(path.join(dir, 'sounds', 'index.json'), `${JSON.stringify(index, null, 2)}\n`);
  fs.writeFileSync(path.join(dir, 'sounds', 'README.md'), readme(index));
}

const LICENCE_NAMES = { cc0: 'CC0 1.0', pdm: 'public domain', by: 'CC BY' };

function sourceRows(index) {
  const rows = new Map();
  for (const e of index.effects) {
    const key = `${e.source} | ${LICENCE_NAMES[e.licence]}`;
    rows.set(key, (rows.get(key) ?? 0) + 1);
  }
  return [...rows].sort(([a], [b]) => a.localeCompare(b)).map(([k, n]) => `| ${k} | ${n} |`);
}

export function readme(index) {
  const groups = actionCounts(index).map(([action, n]) => {
    const tags = new Set(index.effects.filter((e) => e.action === action).flatMap((e) => e.tags ?? []));
    return `| ${action} | ${n} | ${[...tags].sort().slice(0, 14).join(', ')} |`;
  });
  return [
    '# Sound effects', '',
    `${index.effects.length} short effects, indexed in [index.json](index.json). \`bin/vawe sound --index --measure\` writes this file: do not edit it.`, '',
    '## Pick one', '',
    '- `bin/vawe sound --index` counts the effects of each action.',
    '- `bin/vawe sound --index whoosh` picks one and prints its `<audio>` line.',
    '- `bin/vawe sound --index "paper tear"` lists every effect whose name, action, tags or uses hold all the words.',
    '- In a page write `<audio data-sfx="name" data-at="s"></audio>`: the name is the file name with no extension, and the hit lands on second `s`.',
    '- `data-on="land:#card"` and `data-gain` work as on any `<audio>`.',
    '- Your own sounds win: a file of the same name in `films/<name>/assets/sfx/`, then in the folder of `<meta name="sounds" content="folder">`. Your file starts on the second.',
    '- Use few effects, only where an action on screen needs one, and no bed: [taste/craft/sound.md](../taste/craft/sound.md).', '',
    '## Groups', '', '| action | files | tags |', '| --- | --: | --- |', ...groups, '',
    '## Licence and credits', '',
    'Every file is CC0 1.0 or public domain, so the repository and the npm package can carry it. No credit is required. The `credit` field of each row names the author.', '',
    'SFX Kit by Wyzowl (CC0 1.0): the licence text is in [LICENSE-sfx-kit.txt](LICENSE-sfx-kit.txt).', '',
    '| source | licence | files |', '| --- | --- | --: |', ...sourceRows(index), '',
  ].join('\n');
}

export function audioLine(effect, at) {
  return `<audio data-sfx="${path.parse(effect.file).name}" data-at="${at}"></audio>`;
}

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const EMPTY = 'no recorded effects yet: add CC0 files with bin/vawe check assets --kind audio --get <id> --film sounds-pack, then list them in sounds/index.json';

const SHOWN = 30;

export function search(index, query) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const text = (e) => `${e.file} ${e.action} ${(e.tags ?? []).join(' ')} ${(e.use_for ?? []).join(' ')}`.toLowerCase();
  return index.effects.filter((e) => words.every((w) => text(e).includes(w)));
}

const row = (e) => `${path.parse(e.file).name}  ${e.durationS} s  ${e.action}  ${(e.use_for ?? e.tags ?? []).join(', ')}`;

function searchReport(index, query) {
  const found = search(index, query);
  if (!found.length) return `no effect matches "${query}"; actions: ${actionCounts(index).map(([a]) => a).join(', ')}`;
  const more = found.length > SHOWN ? [`${found.length - SHOWN} more: add a word to narrow the search`] : [];
  return [...found.slice(0, SHOWN).map(row), ...more, 'use one: <audio data-sfx="name" data-at="<s>"></audio> (the hit lands on s)'].join('\n');
}

export function indexReport(index, dir, action) {
  if (!index.effects.length) return EMPTY;
  const bad = [...problems(index, dir), ...advice(index)].map((p) => `~ ${p}`);
  if (!action) return [...actionCounts(index).map(([a, n]) => `${a}: ${n} effect${n === 1 ? '' : 's'}`), ...thinActions(index).map((t) => `~ ${t}`), ...bad].join('\n');
  const effect = pick(index, action, `${action}:${process.env.VAWE_SOUND_SEED ?? 'vawe'}`);
  if (!effect) return searchReport(index, action);
  const length = effect.durationS === undefined ? '' : `  ${effect.durationS} s`;
  return [`${effect.file}  ${effect.licence.toUpperCase()}${length}`, audioLine(effect, '<s>'), ...bad].join('\n');
}

if (isMain(import.meta.url)) {
  const args = process.argv.slice(2);
  const action = args.find((a) => !a.startsWith('--'));
  const index = loadIndex(ROOT);
  if (args.includes('--measure')) saveIndex(measureIndex(index, ROOT), ROOT);
  console.log(indexReport(index, ROOT, action));
}
