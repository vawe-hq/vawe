// `vawe footage captions <film>`: films/<film>/captions.json, .srt and .vtt from the clips' transcripts or a subtitle file, in film seconds.
import fs from 'node:fs';
import path from 'node:path';
import { aspectDims } from '../../core/layout/aspects.js';
import { isAspect } from '../lib/page-params.mjs';
import { EXIT } from '../lib/exit-codes.mjs';
import { CaptionsError, decodeSubtitles, parseSubtitles, spreadWords, toSrt, toVtt } from './subtitles.mjs';

// Netflix timed text general requirements: two lines, 5/6 s to 7 s a cue, 42 characters a line (https://backlothelp.netflix.com/hc/en-us/articles/215758617).
// 32 and 22 are this repo's own, for the larger type a square and a portrait frame need.
const LINE_CHARS = { wide: 42, square: 32, tall: 22 };
const MAX_LINES = 2;
const MIN_SECONDS = 5 / 6;
const MAX_SECONDS = 7;
const PAUSE_SECONDS = 0.6;
const BRIDGE_SECONDS = 0.3;
const SENTENCE_END = /[.!?…。！？]["'”’)\]]*$/;
const CLAUSE_END = /[,;:、，]$/;

const ms = (t) => Math.round(t * 1000) / 1000;
const lineText = (words) => words.map((w) => w.text).join(' ');

/** The <video> clips of the page that play a footage proxy, with their timing attributes. */
export function clipsOf(html) {
  const tags = html.replace(/<!--[\s\S]*?-->/g, '').match(/<video\b(?:"[^"]*"|'[^']*'|[^>"'])*>/gi) ?? [];
  return tags.flatMap((tag) => {
    const attrs = Object.fromEntries([...tag.slice(6).matchAll(/([\w-]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'>]+)))?/g)].map((m) => [m[1].toLowerCase(), m[2] ?? m[3] ?? m[4] ?? '']));
    const slug = /(?:^|\/)footage\/([^/?#]+)\.mp4(?:[?#].*)?$/.exec(attrs.src ?? '')?.[1];
    if (!slug) return [];
    const num = (name, fallback) => (attrs[name] === undefined ? fallback : Number(attrs[name]));
    const clip = { slug, at: num('data-at', 0), trim: num('data-trim', 0), trimEnd: num('data-trim-end', Infinity), rate: num('data-rate', 1), muted: 'muted' in attrs };
    if (!(clip.rate > 0) || Number.isNaN(clip.at + clip.trim + clip.trimEnd)) throw new CaptionsError(`<video src="${attrs.src}">: data-at, data-trim, data-trim-end and data-rate need numbers, data-rate above 0`, 'fix the attributes in page.html', EXIT.CONTRACT);
    return [clip];
  });
}

/** The words of the source file that the clip plays, in film seconds: { words, limit: the film second the clip ends at }. A word is kept when its middle is inside the trim. */
export function onClip(words, clip) {
  const filmAt = (s) => clip.at + (Math.min(Math.max(s, clip.trim), clip.trimEnd) - clip.trim) / clip.rate;
  return {
    words: words.filter((w) => (w.start + w.end) / 2 >= clip.trim && (w.start + w.end) / 2 < clip.trimEnd).map((w) => ({ text: w.text, start: filmAt(w.start), end: filmAt(w.end) })),
    limit: clip.at + (clip.trimEnd - clip.trim) / clip.rate,
  };
}

// One caption is on screen at a time: an earlier segment is squeezed to end where the next begins; two that begin together become one.
export function removeOverlaps(segments) {
  const out = [];
  let overlaps = 0;
  for (const next of segments.filter((s) => s.words.length).sort((a, b) => a.words[0].start - b.words[0].start)) {
    const last = out.at(-1);
    const from = last?.words[0].start;
    const to = last?.words.at(-1).end;
    const begin = next.words[0].start;
    if (!last || begin >= to) { out.push(next); continue; }
    overlaps++;
    if (begin - from < 0.001) {
      const both = [...last.words, ...next.words];
      const words = spreadWords(both.map((w) => w.text), from, Math.max(to, next.words.at(-1).end));
      out[out.length - 1] = { words, limit: Math.max(last.limit, next.limit) };
      continue;
    }
    const squeeze = (t) => from + (t - from) * (begin - from) / (to - from);
    out[out.length - 1] = { words: last.words.map((w) => ({ text: w.text, start: squeeze(w.start), end: squeeze(w.end) })), limit: last.limit };
    out.push(next);
  }
  return { segments: out, overlaps };
}

function greedyLines(words, maxChars) {
  const lines = [[]];
  for (const w of words) {
    if (lines.at(-1).length && lineText([...lines.at(-1), w]).length > maxChars) lines.push([]);
    lines.at(-1).push(w);
  }
  return lines;
}

// Two lines break where the longer one is shortest; punctuation wins over a few characters of balance.
export function balanceLines(words, maxChars) {
  if (lineText(words).length <= maxChars) return [words];
  const cost = (i) => Math.max(lineText(words.slice(0, i)).length, lineText(words.slice(i)).length) - (SENTENCE_END.test(words[i - 1].text) || CLAUSE_END.test(words[i - 1].text) ? 4 : 0);
  const fits = (part) => part.length === 1 || lineText(part).length <= maxChars;
  const splits = words.map((_, i) => i).slice(1).filter((i) => fits(words.slice(0, i)) && fits(words.slice(i)));
  if (!splits.length) return greedyLines(words, maxChars);
  const best = splits.reduce((a, b) => (cost(b) < cost(a) ? b : a));
  return [words.slice(0, best), words.slice(best)];
}

// A run is the words between two hard breaks: a sentence end or a long pause.
function runsOf(words) {
  const runs = [];
  words.forEach((word, i) => {
    const previous = words[i - 1];
    if (!previous || (word.start > previous.start && (SENTENCE_END.test(previous.text) || word.start - previous.end >= PAUSE_SECONDS))) runs.push([word]);
    else runs.at(-1).push(word);
  });
  return runs;
}

function fill(words, maxChars) {
  const out = [];
  for (const word of words) {
    const open = out.at(-1);
    const full = open && word.start > open[0].start && (word.end - open[0].start > MAX_SECONDS || greedyLines([...open, word], maxChars).length > MAX_LINES);
    if (!open || full) out.push([word]);
    else open.push(word);
  }
  return out;
}

// The narrowest width that needs no extra group, so a long sentence does not end on one stray word.
function chunks(words, maxChars) {
  const count = fill(words, maxChars).length;
  let width = maxChars;
  while (width > 1 && fill(words, width - 1).length === count) width--;
  return fill(words, width);
}

/** The caption groups of the segments: a segment end is always a break. Each group stays up MIN_SECONDS when the next one and its clip leave room. */
export function groupCaptions(segments, maxChars) {
  const groups = segments.flatMap((s) => runsOf(s.words).flatMap((run) => chunks(run, maxChars)).map((words) => ({ words, limit: s.limit })));
  return groups.map(({ words, limit }, i) => {
    const start = words[0].start;
    const spoken = words.at(-1).end;
    const next = groups[i + 1]?.words[0].start ?? Infinity;
    let end = Math.max(spoken, Math.min(start + MIN_SECONDS, limit));
    if (next - end < BRIDGE_SECONDS) end = next;
    end = Math.max(ms(end), ms(start) + 0.001);
    const timed = (w) => ({ text: w.text, start: ms(w.start), end: ms(Math.min(w.end, end)) });
    return { start: ms(start), end: ms(end), lines: balanceLines(words, maxChars).map((line) => line.map(timed)) };
  });
}

const read = (file, fix) => {
  try { return fs.readFileSync(file); } catch (e) { throw new CaptionsError(`cannot read ${file}: ${e.code === 'ENOENT' ? 'no such file' : e.message}`, fix, EXIT.IO); }
};

function transcriptOf(filmDir, slug) {
  const file = path.join(filmDir, 'footage', `${slug}.words.json`);
  const fix = `run bin/vawe footage log ${path.basename(filmDir)} (it transcribes each clip), or pass --from <file.srt|.vtt>`;
  const bytes = read(file, fix);
  try { return JSON.parse(bytes).map((w) => ({ text: String(w.word).trim(), start: Number(w.start), end: Number(w.end) })).filter((w) => w.text); } catch (e) {
    throw new CaptionsError(`${file} is not a word list (${e.message})`, fix);
  }
}

function pageOf(filmDir) {
  const file = path.join(filmDir, 'page.html');
  return fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : '';
}

function segmentsFor(filmDir, html, { from, clip }) {
  const cues = from ? parseSubtitles(decodeSubtitles(read(from, 'pass the path of an .srt or .vtt file to --from'))) : null;
  if (cues && !clip) return cues.map((c) => ({ words: c.words, limit: Infinity }));
  const clips = clipsOf(html).filter((c) => (clip ? c.slug === clip : !c.muted));
  if (!clips.length) {
    throw new CaptionsError(clip ? `page.html has no <video src="footage/${clip}.mp4">` : 'page.html has no unmuted <video src="footage/..."> clip to caption',
      clip ? 'name a clip the page plays' : 'add the clip to the page, or pass --from <file.srt|.vtt> with film times', EXIT.CONTRACT);
  }
  if (cues) return clips.flatMap((c) => cues.map((cue) => onClip(cue.words, c)));
  const logged = clips.filter((c) => clip || fs.existsSync(path.join(filmDir, 'footage', `${c.slug}.words.json`)));
  return (logged.length ? logged : clips).map((c) => onClip(transcriptOf(filmDir, c.slug), c));
}

function frameOf(html, aspect) {
  const name = aspect ?? /<meta\s+name=["']aspect["']\s+content=["']([^"']+)["']/i.exec(html)?.[1] ?? '16:9';
  if (!isAspect(name)) throw new CaptionsError(`--aspect "${name}" is not a W:H ratio of whole numbers`, 'pass for example --aspect 9:16');
  const [w, h] = aspectDims(name);
  return { aspect: name, maxChars: LINE_CHARS[w > h ? 'wide' : w === h ? 'square' : 'tall'] };
}

const OUTPUTS = ['json', 'srt', 'vtt'];
const captionsFile = (filmDir, ext) => path.join(filmDir, `captions.${ext}`);

function refuseOverwrite(filmDir, from) {
  if (!from || !fs.existsSync(from)) return;
  const source = fs.statSync(from);
  const same = OUTPUTS.map((ext) => captionsFile(filmDir, ext)).find((file) => {
    const target = fs.statSync(file, { throwIfNoEntry: false });
    return target?.ino === source.ino && target?.dev === source.dev;
  });
  if (same) throw new CaptionsError(`--from ${from} would overwrite itself: this command writes ${same}`, 'rename the source, for example talk.vtt, and pass that to --from');
}

/** Writes captions.json, captions.srt and captions.vtt in the film folder; returns { files, groups, overlaps, silent: clips with no transcript }. */
export function writeCaptions(filmDir, { from, clip, aspect, maxChars } = {}) {
  if (!fs.existsSync(filmDir)) throw new CaptionsError(`no film folder ${filmDir}`, 'check the film name, or run bin/vawe new <name>', EXIT.IO);
  if (maxChars !== undefined && !(Number.isInteger(maxChars) && maxChars >= 8)) throw new CaptionsError(`--max-chars needs a whole number from 8, got ${maxChars}`, 'pass for example --max-chars 32');
  refuseOverwrite(filmDir, from);
  const html = pageOf(filmDir);
  const frame = frameOf(html, aspect);
  const chars = maxChars ?? frame.maxChars;
  const { segments, overlaps } = removeOverlaps(segmentsFor(filmDir, html, { from, clip }));
  const groups = groupCaptions(segments, chars);
  if (!groups.length) throw new CaptionsError('no words to caption inside the trims of the clips', 'check data-trim and data-trim-end, and the transcript in footage.md', EXIT.CONTRACT);
  const outputs = { json: `${JSON.stringify({ aspect: frame.aspect, maxChars: chars, groups })}\n`, srt: toSrt(groups), vtt: toVtt(groups) };
  const files = Object.entries(outputs).map(([ext, text]) => {
    const file = captionsFile(filmDir, ext);
    fs.writeFileSync(file, text);
    return file;
  });
  const silent = from || clip ? [] : clipsOf(html).filter((c) => !c.muted && !fs.existsSync(path.join(filmDir, 'footage', `${c.slug}.words.json`))).map((c) => c.slug);
  return { files, groups, overlaps, silent: [...new Set(silent)] };
}
