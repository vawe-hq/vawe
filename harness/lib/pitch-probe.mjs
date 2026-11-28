// The blind probe: ask several fresh sessions the same request with no guides, count what they repeat, and let one fresh session pick.
// Pure text in, text out; harness/media/pitch.mjs runs the sessions. What many blind runs repeat is the typical film, so the brief says "do not do" for it.
import { pitchPrompt } from './pitch-prompts.mjs';
import { WORD_KEYS } from './measured-brief.mjs';

export const DEVICES = ['metaphor', 'transformation', 'show the invisible', 'scale shift', 'personification', 'literalise', 'part for whole', 'reversal', 'collision', 'literal'];
const STOP = new Set('the a an of to and or in on at is it its this that for with into as by from then than are be you your one each all out up'.split(' '));

export const probePrompt = (request) => pitchPrompt('probe', { request: JSON.stringify(request), devices: DEVICES.join(', ') });

/** { concept, device, first, hook } of one probe answer; a missing line is an empty string. */
export function parseProbe(text) {
  const line = (key) => new RegExp(`^\\s*${key}\\s*:\\s*(.+)$`, 'im').exec(text)?.[1].trim() ?? '';
  const device = line('device').toLowerCase();
  return { concept: line('concept'), device: DEVICES.find((d) => device.startsWith(d)) ?? device, first: line('first frame'), hook: line('hook') };
}

const words = (text) => new Set((String(text ?? '').toLowerCase().match(/[a-z]{3,}/g) ?? []).filter((w) => !STOP.has(w)));

/** What at least `min` answers share: the devices chosen, and the words of the first frame and the concept. */
export function repeatsOf(answers, min = 2) {
  const count = (items) => {
    const tally = new Map();
    for (const item of items) if (item) tally.set(item, (tally.get(item) ?? 0) + 1);
    return [...tally].filter(([, n]) => n >= min).sort((a, b) => b[1] - a[1]);
  };
  const wordTally = (pick) => count(answers.flatMap((a) => [...words(pick(a))]));
  return { n: answers.length, devices: count(answers.map((a) => a.device)), firstWords: wordTally((a) => a.first), conceptWords: wordTally((a) => a.concept) };
}

/** The `defaults.md` of a film: what the blind runs repeated, as "do not do" lines. */
export function defaultsMarkdown(request, answers, min = 2) {
  const r = repeatsOf(answers, min);
  const of = (n) => `${n} of ${r.n} blind runs`;
  const lines = [
    `# Blind-run defaults for ${JSON.stringify(request)}`,
    '',
    `${r.n} fresh sessions got this request and no guides. What they repeat is the typical film. Do not make it, unless the story needs it and the Ideas row says why.`,
    '',
    '## Do not do',
    ...(r.devices.length ? r.devices.map(([d, n]) => `- device "${d}" as the first idea (${of(n)})`) : ['- no device repeated']),
    ...(r.firstWords.length ? [`- a first frame built from: ${r.firstWords.slice(0, 8).map(([w, n]) => `${w} (${n})`).join(', ')}`] : []),
    ...(r.conceptWords.length ? [`- a concept built on: ${r.conceptWords.slice(0, 8).map(([w, n]) => `${w} (${n})`).join(', ')}`] : []),
    '',
    '## The runs',
    ...answers.map((a, i) => `${i + 1}. ${a.device || '?'}: ${a.concept} First frame: ${a.first}. Hook: ${a.hook}.`),
    '',
  ];
  return lines.join('\n');
}

/** How typical a device is in the blind runs: the share of runs that chose it (0 to 1). */
export const typicalityOf = (device, answers) => (answers.length ? answers.filter((a) => a.device === device).length / answers.length : 0);

export const pickPrompt = (concepts, defaults) => pitchPrompt('pick', { concepts, defaults });

/** { pick (number or null), because } of a picker answer. */
export function parsePick(text) {
  const pick = /^\s*PICK\s*:\s*(\d+)/im.exec(text);
  return { pick: pick ? Number(pick[1]) : null, because: /^\s*because\s+(.+)$/im.exec(text)?.[1].trim() ?? '' };
}

/** { key: answer } of `key: answer` lines whose key is in `keys`; a key with no line is left out. */
export function parseLines(text, keys) {
  const out = {};
  for (const key of keys) {
    const m = new RegExp(`^\\s*[-*]?\\s*${key}\\s*:\\s*(.+)$`, 'im').exec(text);
    if (m) out[key] = m[1].trim();
  }
  return out;
}

/** The numbered concept lines "1. device: idea" of an offer answer as [{ n, device, text }]. */
export function parseConcepts(text) {
  return [...String(text).matchAll(/^\s*(\d+)[.)]\s*([^:]+):\s*(.+)$/gm)].map((m) => ({ n: Number(m[1]), device: m[2].trim().toLowerCase(), text: m[3].trim() }));
}

/** The `bin/vawe new` call that starts the film from a card: each value is quoted for the shell. */
export function newCommand(name, request, card, said = {}) {
  const q = (v) => JSON.stringify(String(v));
  const detail = (k, v) => (v ? ` --detail ${k}=${q(v)}` : '');
  return `bin/vawe new ${name} --request ${q(request)} --defaults${detail('message', card.message)}${detail('hook', card.hook)}${detail('turn', card.turn)}${detail('peak', card.peak)}${WORD_KEYS.map((k) => detail(k, said[k])).join('')}`;
}

/** One line that names the average film of the blind runs: its commonest device and the first run's concept. */
export function averageLine(answers) {
  const [top] = repeatsOf(answers).devices;
  return `${top ? `${top[0]}: ` : ''}${answers[0]?.concept ?? 'no concept'}`;
}
