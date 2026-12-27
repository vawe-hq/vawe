// Read .srt and .vtt into timed words, and write both back. WebVTT: https://www.w3.org/TR/webvtt1/ ; SRT has no standard: https://www.loc.gov/preservation/digital/formats/fdd/fdd000569.shtml
import { EXIT, ExitError } from '../lib/exit-codes.mjs';

export class CaptionsError extends ExitError {
  constructor(message, fix, exitCode = EXIT.USAGE) {
    super(exitCode, message);
    this.fix = fix;
  }
}

const TIME = String.raw`(?:\d+:)?\d{1,2}:\d{2}[,.]\d{1,3}`;
const TIMING = new RegExp(String.raw`^\s*(${TIME})\s*-->\s*(${TIME})(?:\s.*)?$`);
const INLINE_TIME = new RegExp(`<(${TIME})>`);
const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ', lrm: '', rlm: '' };

/** The text of a subtitle file: UTF-8, or UTF-16 with a byte order mark. Anything else is refused, never guessed. */
export function decodeSubtitles(bytes) {
  const utf16 = bytes[0] === 0xff && bytes[1] === 0xfe ? 'utf-16le' : bytes[0] === 0xfe && bytes[1] === 0xff ? 'utf-16be' : null;
  try { return new TextDecoder(utf16 ?? 'utf-8', { fatal: true }).decode(bytes); } catch {
    throw new CaptionsError('the subtitle file is not UTF-8 text', 'save it as UTF-8 and run again');
  }
}

function seconds(stamp, line) {
  const [clock, fraction] = stamp.split(/[,.]/);
  const [s, m, h = 0] = clock.split(':').map(Number).reverse();
  if (s > 59 || m > 59) throw new CaptionsError(`line ${line}: "${stamp}" has minutes or seconds above 59`, 'write times as hh:mm:ss,mmm');
  return h * 3600 + m * 60 + s + Number(fraction.padEnd(3, '0')) / 1000;
}

const plain = (text) => text
  .replace(/\{\\[^}]*\}/g, '')
  .replace(/<\/?[A-Za-z][^>]*>/g, '')
  .replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (all, name) => {
    if (name[0] !== '#') return ENTITIES[name.toLowerCase()] ?? all;
    const code = name[1].toLowerCase() === 'x' ? parseInt(name.slice(2), 16) : Number(name.slice(1));
    return code <= 0x10ffff ? String.fromCodePoint(code) : all;
  });

/** The words of `text` shared over [start, end] by their length, for text that carries no word times. */
export function spreadWords(words, start, end) {
  const total = words.reduce((n, w) => n + w.length, 0);
  let done = 0;
  return words.map((text) => {
    const from = start + (end - start) * done / total;
    done += text.length;
    return { text, start: from, end: start + (end - start) * done / total };
  });
}

// A WebVTT inline timestamp (<00:01.500>) starts the words after it; without one the whole cue is one span.
function cueWords(text, start, end, line) {
  const parts = text.split(INLINE_TIME);
  const spans = [{ at: start, text: parts[0] }];
  for (let i = 1; i < parts.length; i += 2) {
    spans.push({ at: Math.min(end, Math.max(spans.at(-1).at, seconds(parts[i], line))), text: parts[i + 1] });
  }
  return spans.flatMap((span, i) => spreadWords(plain(span.text).split(/\s+/).filter(Boolean), span.at, spans[i + 1]?.at ?? end));
}

/** [{ start, end, words: [{ text, start, end }] }] of an .srt or .vtt text, in start order. Empty cues are left out. */
export function parseSubtitles(source) {
  const lines = source.replace(/^\uFEFF/, '').split(/\r\n|\r|\n/);
  const cues = [];
  for (let i = 0; i < lines.length; i++) {
    if (/^(NOTE|STYLE|REGION)(\s|$)/.test(lines[i]) && !lines[i - 1]?.trim()) {
      while (lines[i + 1]?.trim()) i++;
      continue;
    }
    if (!lines[i].includes('-->')) continue;
    const at = i + 1;
    const timing = TIMING.exec(lines[i]);
    if (!timing) throw new CaptionsError(`line ${at}: bad timing line "${lines[i].trim()}"`, 'write it as 00:00:01,000 --> 00:00:02,500');
    const [start, end] = [seconds(timing[1], at), seconds(timing[2], at)];
    if (end <= start) throw new CaptionsError(`line ${at}: the cue ends at or before it starts`, 'make the end time later than the start time');
    const text = [];
    while (lines[i + 1]?.trim() && !lines[i + 1].includes('-->')) text.push(lines[++i]);
    if (lines[i + 1]?.includes('-->') && /^\d+$/.test(text.at(-1)?.trim() ?? '')) text.pop();
    const words = cueWords(text.join(' '), start, end, at);
    if (words.length) cues.push({ start, end, words });
  }
  if (!cues.length) throw new CaptionsError('no cue with text in the subtitle file', 'give an .srt or .vtt file with "start --> end" lines and text under them');
  return cues.sort((a, b) => a.start - b.start || a.end - b.end);
}

const stamp = (t, mark) => {
  const ms = Math.round(t * 1000);
  const two = (n) => String(n).padStart(2, '0');
  return `${two(Math.floor(ms / 3600000))}:${two(Math.floor(ms / 60000) % 60)}:${two(Math.floor(ms / 1000) % 60)}${mark}${String(ms % 1000).padStart(3, '0')}`;
};

const textOf = (group) => group.lines.map((line) => line.map((w) => w.text).join(' ')).join('\n');

export const toSrt = (groups) => groups.map((g, i) => `${i + 1}\n${stamp(g.start, ',')} --> ${stamp(g.end, ',')}\n${textOf(g)}\n`).join('\n');

const escapeVtt = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

export const toVtt = (groups) => `WEBVTT\n\n${groups.map((g) => `${stamp(g.start, '.')} --> ${stamp(g.end, '.')}\n${escapeVtt(textOf(g))}\n`).join('\n')}`;
