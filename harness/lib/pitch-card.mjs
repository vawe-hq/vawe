// The pitch card of a brief: four plain lines (message, hook, turn, peak and end) the agent writes before the concepts (guides/PITCH.md).
// Pure: brief text and probes in, advice findings out. Advice only: a card is a plan, so nothing here refuses.
import { sectionOf, declaredNoText } from './board.mjs';
import { probeTracks } from './read-hold.mjs';

export const CARD_KEYS = ['message', 'hook', 'turn', 'peak and end'];
export const MESSAGE_WORDS_MAX = 6;
const PEAK_BEFORE_S = 0.5;
const PEAK_AFTER_S = 1;
const DOC = 'guides/PITCH.md';
const STOP = new Set('the a an of to and or in on at is it its this that for with into as by from then than are be you your one each all out up'.split(' '));
const words = (text) => (String(text).toLowerCase().match(/[a-z0-9]{3,}/g) ?? []).filter((w) => !STOP.has(w));

/** { message, hook, turn, 'peak and end' } of the brief's "Pitch card" section (an unfilled line is ''), or null when the brief has no such section. */
export function pitchCard(brief) {
  const section = brief ? sectionOf(brief, 'Pitch card') : undefined;
  if (section === undefined) return null;
  const card = {};
  for (const key of CARD_KEYS) {
    const value = new RegExp(`^- ${key}:\\s*(.*)$`, 'm').exec(section)?.[1].trim() ?? '';
    card[key] = value.startsWith('[') ? '' : value;
  }
  return card;
}

/** True when a probe track that shares a word with the message is on screen from half a second before the spectacle to one second after it. */
export function messageAtPeak(probe, message, spectacle, wordsTable = []) {
  const want = new Set(words(message));
  if (!want.size || !probe?.samples?.length || !Number.isFinite(spectacle)) return null;
  const tracks = probeTracks(probe.samples, probe, wordsTable);
  return tracks.some((t) => t.tIn <= spectacle + PEAK_AFTER_S && t.tOut >= spectacle - PEAK_BEFORE_S && words(t.text).some((w) => want.has(w)));
}

/** Advice findings of a brief's pitch card, as { code, rule, doc, at, value, fix }. `message` and `spectacle` are the page's meta values; `probe` is the text probe (null before the page is opened). */
export function cardFindings(brief, { message = '', spectacle = NaN, probe = null } = {}) {
  const card = pitchCard(brief);
  if (!card) return [];
  const found = [];
  const open = CARD_KEYS.filter((k) => !card[k]);
  if (open.length) found.push({ code: 'card-missing', value: `the "Pitch card" has no answer for: ${open.join(', ')}`, fix: 'write each line as one plain sentence before the concepts: the message, the question the first frame raises, the turn, the peak and the ending' });
  const long = card.message && card.message.split(/\s+/).length > MESSAGE_WORDS_MAX;
  if (long) found.push({ code: 'card-message-long', value: `the message is ${card.message.split(/\s+/).length} words`, fix: `cut it to ${MESSAGE_WORDS_MAX} words or fewer: one thought a viewer can repeat to a friend` });
  if (message && !declaredNoText(brief) && messageAtPeak(probe, message, spectacle) === false) {
    found.push({ code: 'card-peak-message', at: spectacle, value: `no word of the message "${message}" is on screen from ${(spectacle - PEAK_BEFORE_S).toFixed(1)} s to ${(spectacle + PEAK_AFTER_S).toFixed(1)} s around the spectacle`, fix: 'show the message at the big moment: the viewer remembers the peak and the ending (or waive card-peak-message with the reason, for a wordless film)' });
  }
  return found.map((f) => ({ rule: null, doc: DOC, at: null, ...f }));
}
