// The blind probe: ask several fresh sessions the same request with no guides, count what they repeat, and let one fresh session pick.
// Pure text in, text out; harness/media/pitch.mjs runs the sessions. What many blind runs repeat is the typical film, so the brief says "do not do" for it.

export const DEVICES = ['metaphor', 'transformation', 'show the invisible', 'scale shift', 'personification', 'literalise', 'part for whole', 'reversal', 'collision', 'literal'];
const STOP = new Set('the a an of to and or in on at is it its this that for with into as by from then than are be you your one each all out up'.split(' '));

export const probePrompt = (request) => `A person asks for a short film: ${JSON.stringify(request)}.
Write the first concept that comes to you, not a film made for another subject. Do not read any file. Do not ask a question. Answer in exactly four lines:
concept: <one sentence>
device: <one of: ${DEVICES.join(', ')}>
first frame: <the literal first thing on screen>
hook: <the first line of text or sound, or "none">`;

/** { concept, device, first, hook } of one probe answer; a missing line is an empty string. */
export function parseProbe(text) {
  const line = (key) => new RegExp(`^\\s*${key}\\s*:\\s*(.+)$`, 'im').exec(text)?.[1].trim() ?? '';
  const device = line('device').toLowerCase();
  return { concept: line('concept'), device: DEVICES.find((d) => device.startsWith(d)) ?? device, first: line('first frame'), hook: line('hook') };
}

const words = (text) => new Set((text.toLowerCase().match(/[a-z]{3,}/g) ?? []).filter((w) => !STOP.has(w)));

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

export const pickPrompt = (filmRow, defaults) => `You choose the concept for a short film. You did not write the concepts and you see no page.
Below are the concepts, then the defaults that blind runs repeated. Choose the one concept that is the least like the defaults and the most specific to its subject. Do not choose the obvious film for this subject.
Answer in two lines:
PICK: <the number of the concept>
because <one reason, one sentence>

Concepts:
${filmRow}

Defaults:
${defaults}`;

/** { pick (number or null), because } of a picker answer. */
export function parsePick(text) {
  const pick = /^\s*PICK\s*:\s*(\d+)/im.exec(text);
  return { pick: pick ? Number(pick[1]) : null, because: /^\s*because\s+(.+)$/im.exec(text)?.[1].trim() ?? '' };
}
