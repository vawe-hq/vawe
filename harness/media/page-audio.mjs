// harness/media/page-audio.mjs: offline audio for page films. A page holds plain <audio> elements
// (never played live); this reads them and mixes ONE ffmpeg graph onto the rendered video.
//   <audio src="music.mp3" loop data-at="0" data-gain="-3" data-fade-out="0.4"></audio>   (loop = the music bed)
//   <audio data-sfx="pop-small-in" data-on="land:#card"></audio>   (a sound by name: the film's assets/sfx/, then
//                                                        <meta name="sounds" content="folder">, then the kit in sounds/. A kit
//                                                        sound's hit lands on the second; see harness/lib/sound-kit.mjs)
//   <audio data-synth="whoosh" data-at="2.4"></audio>   (voices: core/audio/kit.mjs CUES; no data-gain
//                                                        takes the voice's DEFAULT_GAIN_DB)
//   <audio data-synth="air" data-at="2.4" data-length="0.6"></audio>   (data-length: the move's seconds, for the
//                                                        palette voices air and swoosh-long)
//   <audio data-synth="tap" data-on="world:s4" data-at="0.1"></audio>  (data-on: data-at counts from the first
//                                                        second world s4 shows; needs the page's seek)
//   <audio src="hit.mp3" data-on="land:#can"></audio>   (data-on start:, land: or leave: <selector>: the second that element's
//                                                        first move starts, first reaches its rest box, or its last move starts)
//   <audio src="hit.wav" data-trim="0.2" data-trim-end="0.9"></audio>   (play seconds 0.2 to 0.9 of the file; a 8 ms fade
//                                                        at each cut avoids a click)
//   <audio src="vo.wav" data-role="vo"></audio>          (ducks music -18 dB while it plays)
//   <video src="footage/a.mp4" data-at="2" data-trim="5.2" data-trim-end="8.4" data-rate="1" data-gain="-6" muted></video>
//                                                        (a clip's own sound: film second 2 on, source 5.2 to 8.4 s at
//                                                        data-rate speed, pitch kept; `muted` or no audio stream adds none)
//   <meta name="loudness" content="-14">   (wins over the default below)
// The mix is as written: the sum of the cues at their gains, nothing raised or lowered. Only a -1 dBTP
// safety limiter runs, and it never raises a level. <meta name="loudness"> opts in to normalising to it.
// A cue that peaks more than 6 dB above the median cue is warned about, never refused.
// CLI: node harness/media/page-audio.mjs <page.html> <video.mp4> <out.mp4>
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { playableOf } from '../lib/audio-view.mjs';
import { resolveDuration } from './page-duration.mjs';
import { MOTION_ON, startOnMotion } from './audio-on-motion.mjs';
import { balanceLines } from '../lib/cue-balance.mjs';
import { spectralChange, BED_RATE } from '../lib/bed-motion.mjs';
import { decodeMono } from '../lib/audio-onsets.mjs';
import { measureFile } from '../lib/loudness.mjs';
import { tempoChain } from '../lib/sfx-chain.mjs';
import { parseStaticAudioHtml, analyzeMonoPcm, voiceOf } from '../lib/static-audio.mjs';
import { findSound, closestNames } from '../lib/sound-kit.mjs';
import { CUES, DEFAULT_GAIN_DB, renderCue, renderCueStereo, normalize, normalizeStereo, encodeWav, wavDuration } from '../../core/audio/kit.mjs';
import { isMain } from '../lib/is-main.mjs';
import { mediaDuration, hasAudioStream } from '../lib/ffprobe.mjs';

const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const RATE = 48000;
const BANNED_SYNTH = new Set(['bed', 'pad', 'drone', 'hum', 'chord', 'swell-soft', 'braam']);
export const BANNED_MESSAGE = 'synth beds are banned (owner rule: no constant synthy sounds, pads or chords): use a real music file (<audio loop src=...>) or no bed. Sparse effects on actions are fine.';
const VO_DUCK_DB = -18;
const DUCK_ATTACK = 0.05;
const DUCK_RELEASE = 0.3;
const CUT_FADE = 0.008;
const CUE_CEILING = 0.8;
const PEAK_LIMIT_DB = -1;
const LIMITER_DB = -1.5;
const CODEC_MARGIN_DB = 0.3;

function run(cmd, args) {
  const r = spawnSync(cmd, args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  if (r.status !== 0) throw new Error(`${cmd} failed (${r.status}): ${(r.stderr || r.error?.message || '').split('\n').slice(-12).join('\n')}`);
  return r.stderr;
}

function probeSeconds(file) {
  const d = mediaDuration(file);
  if (d === null) throw new Error(`page-audio: cannot read the duration of ${file}`);
  return d;
}

// atempo runs 0.5 to 100 per filter; 0.25 to 4 is two stages at most and stays clean.
const RATE_RANGE = [0.25, 4];

function tempoFilters(rate) {
  if (rate === 1) return [];
  if (rate < 0.5) return ['atempo=0.5', `atempo=${f(rate / 0.5)}`];
  if (rate > 2) return ['atempo=2', `atempo=${f(rate / 2)}`];
  return [`atempo=${f(rate)}`];
}

function toFilePath(rawSrc, pageUrl, pagePath) {
  if (pagePath) return path.resolve(path.dirname(pagePath), decodeURI(rawSrc.split(/[?#]/)[0]));
  const u = new URL(rawSrc, pageUrl);
  if (u.protocol === 'file:') return fileURLToPath(u);
  return path.join(REPO_ROOT, decodeURIComponent(u.pathname));
}

/**
 * readPageAudio(page, { pagePath, spans, duration }?) -> { specs, loudness, duration }  (loudness: the <meta name="loudness"> value, or null;
 * duration: the film's seconds, by default the page's own, harness/media/page-duration.mjs)
 * `page` is an EnginePage on a loaded film. `pagePath` (the page's file) makes src resolution exact;
 * without it a src resolves against the repo root.
 * spec: { src | synth, sfx, at, sync, hit, gain (dB), fadeIn, fadeOut, trim, trimEnd, duck (dB or null), role, rate (<video> clips only) }
 * A spec with `sync` starts `sync` seconds before its `hit`, the second the page asked for.
 * A <video> with sound is a spec with role "clip" after the <audio> specs; a muted or silent one, or one with data-rate outside 0.25 to 4, adds none.
 */
function soundFolders(named, url, pagePath, problems) {
  const own = toFilePath('assets/sfx', url, pagePath);
  if (!named) return [own];
  const folder = toFilePath(named, url, pagePath);
  if (!fs.existsSync(folder)) problems.push(`<meta name="sounds" content="${named}">: ${folder} does not exist`);
  return [own, folder];
}

function sfxSpec(t, src, folders, problems) {
  const where = `<audio data-sfx="${t.sfx}"> at ${t.at} s`;
  if (src || t.synth) problems.push(`${where}: give one of data-sfx, src and data-synth`);
  const found = findSound(t.sfx, folders, REPO_ROOT);
  if (!found) {
    problems.push(`${where}: no sound has that name. Closest: ${closestNames(t.sfx, folders, REPO_ROOT).join(' ')}. Search: vawe sound --index "<words>"`);
    return [];
  }
  return [{ ...t, src: found.file, sync: found.sync, gain: t.gain ?? 0, gainSet: t.gain !== null, defaultGain: 0 }];
}

function resolveSpecs(tracks, { url, pagePath, sounds }, problems) {
  const folders = soundFolders(sounds, url, pagePath, problems);
  return tracks.flatMap(({ src, tag, muted, ...t }) => {
    if (tag === 'video') return clipSpec({ src, muted, ...t }, url, pagePath, problems);
    const where = `<audio> at ${t.at} s`;
    if (t.sfx) return sfxSpec(t, src, folders, problems);
    if (t.synth) {
      if (BANNED_SYNTH.has(t.synth)) problems.push(`${where}: ${BANNED_MESSAGE}`);
      else if (!CUES[t.synth]) problems.push(`${where}: data-synth="${t.synth}" is not a voice. Voices: ${Object.keys(CUES).join(' ')}`);
      return [{ ...t, gain: t.gain ?? DEFAULT_GAIN_DB[t.synth] ?? 0, gainSet: t.gain !== null, defaultGain: DEFAULT_GAIN_DB[t.synth] ?? 0 }];
    }
    if (!src) { problems.push(`${where}: an <audio> element needs src, data-sfx or data-synth`); return [t]; }
    const file = toFilePath(src, url, pagePath);
    if (!fs.existsSync(file)) problems.push(`${where}: src="${src}" resolved to ${file}, which does not exist`);
    return [{ ...t, src: file, gain: t.gain ?? 0, gainSet: t.gain !== null, defaultGain: 0 }];
  });
}

function alignToSync(spec) {
  const start = spec.at - (spec.sync - spec.trim);
  spec.hit = spec.at;
  spec.at = +Math.max(0, start).toFixed(4);
  if (start < 0) spec.trim = +(spec.trim - start).toFixed(4);
}

function finalizeSpecs(specs, problems) {
  for (const s of specs) {
    s.role ||= 'sfx';
    if (s.dur == null && s.to != null) {
      if (s.to <= s.at) problems.push(`<audio> at ${s.at} s: data-to="${s.to}" must be after data-at`);
      else s.dur = +(s.to - s.at).toFixed(4);
    }
    if (s.dur == null && s.length != null && s.src) s.dur = s.length;
    if (s.dur != null && !(s.dur > 0)) problems.push(`<audio> at ${s.at} s: data-dur="${s.dur}" must be positive`);
    if (s.sync == null) continue;
    if (s.dur != null || s.to != null) problems.push(`<audio data-sfx="${s.sfx}"> at ${s.at} s: a stretch moves the hit, so leave off data-dur, data-to and data-length`);
    else alignToSync(s);
  }
  if (problems.length) throw new Error(problems.join('\n'), { cause: { problems } });
}

/** The audio read from the file alone: { specs, loudness, duration }, or null when the page must be open for it. */
export function readStaticPageAudio(pagePath) {
  const html = fs.readFileSync(pagePath, 'utf8');
  const parsed = parseStaticAudioHtml(html);
  if (!parsed) return null;
  const problems = [];
  const specs = resolveSpecs(parsed.tracks, { url: null, pagePath, sounds: parsed.sounds }, problems);
  finalizeSpecs(specs, problems);
  return { specs, loudness: parsed.loudness, duration: parsed.duration };
}

export async function readPageAudio(page, { pagePath, spans, duration } = {}) {
  duration ??= pagePath ? await resolveDuration(pagePath) : NaN;
  const raw = await page.evaluate(() => {
    const num = (el, k, d) => { const v = parseFloat(el.dataset[k]); return Number.isFinite(v) ? v : d; };
    const tracks = [...document.querySelectorAll('audio')].map((el) => ({
      src: el.getAttribute('src') || el.querySelector('source')?.getAttribute('src') || null,
      synth: el.dataset.synth || null, sfx: el.dataset.sfx || null, on: el.dataset.on || null, length: num(el, 'length', null),
      dur: num(el, 'dur', null), to: num(el, 'to', null), hp: num(el, 'hp', 0), lp: num(el, 'lp', 0),
      at: num(el, 'at', 0), gain: num(el, 'gain', null), fadeIn: num(el, 'fadeIn', 0), fadeOut: num(el, 'fadeOut', 0),
      trim: num(el, 'trim', 0), trimEnd: num(el, 'trimEnd', null), duck: num(el, 'duck', null), role: el.dataset.role || (el.loop ? 'music' : null),
    }));
    const clips = [...document.querySelectorAll('video')].map((el) => ({
      tag: 'video', muted: el.hasAttribute('muted'), src: el.getAttribute('src') || el.querySelector('source')?.getAttribute('src') || null,
      at: num(el, 'at', 0), gain: num(el, 'gain', null), fadeIn: num(el, 'fadeIn', 0), fadeOut: num(el, 'fadeOut', 0),
      trim: num(el, 'trim', 0), trimEnd: num(el, 'trimEnd', null), duck: num(el, 'duck', null), role: el.dataset.role || 'clip', rate: num(el, 'rate', 1),
    }));
    tracks.push(...clips);
    const meta = parseFloat(document.querySelector('meta[name="loudness"]')?.content);
    const sounds = document.querySelector('meta[name="sounds"]')?.content || null;
    return { tracks, loudness: Number.isFinite(meta) ? meta : null, url: location.href, sounds };
  });
  const problems = [];
  const specs = resolveSpecs(raw.tracks, { url: raw.url, pagePath, sounds: raw.sounds }, problems);
  problems.push(...await startOnWorlds(page, specs.filter((s) => !MOTION_ON.test(s.on ?? '')), duration, spans));
  problems.push(...await startOnMotion(page, specs));
  finalizeSpecs(specs, problems);
  return { specs, loudness: raw.loudness, duration };
}

// One <video> to [] (muted, silent, unusable rate) or [spec]. Same spec shape as an <audio> src.
function clipSpec({ src, muted, ...t }, pageUrl, pagePath, problems) {
  const where = `<video> at ${t.at} s`;
  if (muted || !src) return [];
  const file = toFilePath(src, pageUrl, pagePath);
  if (!fs.existsSync(file)) { problems.push(`${where}: src="${src}" resolved to ${file}, which does not exist`); return []; }
  if (!hasAudioStream(file)) return [];
  if (!(t.rate >= RATE_RANGE[0] && t.rate <= RATE_RANGE[1])) {
    console.warn(`page-audio: ${where}: data-rate="${t.rate}" is outside ${RATE_RANGE[0]} to ${RATE_RANGE[1]}, so the clip is muted in the mix`);
    return [];
  }
  return [{ ...t, src: file, trimEnd: t.trimEnd ?? probeSeconds(file), gain: t.gain ?? 0, gainSet: t.gain !== null, defaultGain: 0 }];
}

/** Moves each data-on="world:<id>" spec to the second world <id> first shows, plus its data-at. Returns the problems. Pure but for the `at` it sets. */
export function startOnSpans(specs, spans) {
  return specs.filter((s) => s.on).flatMap((s) => {
    if (!/^world:\S+$/.test(s.on)) return [`<audio> at ${s.at} s: data-on="${s.on}" is not world:<id>, start:<selector>, land:<selector> or leave:<selector>`];
    const span = spans.find((w) => w.id === s.on.slice(6));
    if (span?.start == null) return [`<audio> data-on="${s.on}": no world shows with that id (worlds: ${spans.map((w) => w.id).join(' ')})`];
    s.at += span.start;
    return [];
  });
}

// data-on="world:<id>" follows the page's own seek, so the cue follows the film when the animation changes.
// `spans` (from sampleWorlds) saves a second sampling when the caller has them.
async function startOnWorlds(page, specs, duration, spans) {
  const on = specs.filter((s) => s.on);
  if (!on.length) return [];
  if (!spans) {
    const bad = on.filter((s) => !/^world:\S+$/.test(s.on));
    if (bad.length) return startOnSpans(bad, []);
    if (!(duration > 0)) return ['data-on needs <meta name="duration">'];
    const { sampleWorlds } = await import('./world-sample.mjs');
    spans = await sampleWorlds(page, duration, (ms) => page.seek(ms / 1000));
  }
  return startOnSpans(specs, spans);
}

// Single-pass cached decode of a file from `trim`: yields { seconds, peakDb, lead } in 1 ffmpeg call instead of 3.
const LEAD_LEVEL = 0.03;
const LEAD_PREROLL_S = 0.002;
const PROBE_RATE = 24000;
const PROBE_CACHE_FILE = path.join(os.tmpdir(), 'vawe-audio-probe-cache.json');
const fileProbes = new Map();
let diskCacheLoaded = false;

function loadProbeDiskCache() {
  if (diskCacheLoaded) return;
  diskCacheLoaded = true;
  try {
    const raw = JSON.parse(fs.readFileSync(PROBE_CACHE_FILE, 'utf8'));
    for (const [k, v] of Object.entries(raw)) fileProbes.set(k, v);
  } catch { /* cold cache */ }
}

function saveProbeDiskCache() {
  try {
    const entries = [...fileProbes.entries()].slice(-512);
    const tmp = `${PROBE_CACHE_FILE}.${process.pid}`;
    fs.writeFileSync(tmp, JSON.stringify(Object.fromEntries(entries)));
    fs.renameSync(tmp, PROBE_CACHE_FILE);
  } catch { /* best-effort cache */ }
}

function probeAudioFile(file, trim = 0) {
  loadProbeDiskCache();
  const st = fs.statSync(file);
  const key = `${path.resolve(file)}@${trim}:${st.size}:${st.mtimeMs}`;
  if (fileProbes.has(key)) return fileProbes.get(key);
  const r = spawnSync('ffmpeg', ['-v', 'error', ...(trim > 0 ? ['-ss', String(trim)] : []), '-i', file, '-ac', '1', '-ar', String(PROBE_RATE), '-f', 'f32le', '-'], { maxBuffer: 1 << 28 });
  const pcm = new Float32Array(r.stdout.buffer, r.stdout.byteOffset, Math.floor(r.stdout.length / 4));
  const stats = analyzeMonoPcm(pcm, PROBE_RATE, { leadLevel: LEAD_LEVEL, prerollS: LEAD_PREROLL_S });
  const res = { ...stats, seconds: trim > 0 ? stats.seconds + trim : stats.seconds };
  fileProbes.set(key, res);
  saveProbeDiskCache();
  return res;
}

/** Seconds of near silence (under LEAD_LEVEL of the file's peak) at the start of `file` from `trim`, less a 2 ms pre-roll. */
export const leadSeconds = (file, trim = 0) => probeAudioFile(file, trim).lead;

/** The lead of mono samples at `rate`: the first sample at LEAD_LEVEL of the peak, in seconds, less the pre-roll. Pure. */
export const leadOf = (pcm, rate) => analyzeMonoPcm(pcm, rate, { leadLevel: LEAD_LEVEL, prerollS: LEAD_PREROLL_S }).lead;

// peakDb is the cue's loudest sample after data-gain, in dBFS, before the limiter.
function materialise(spec, tmp, i) {
  if (spec.src) {
    const info = probeAudioFile(spec.src, spec.trim);
    return { file: spec.src, seconds: info.seconds, peakDb: info.peakDb + spec.gain, lead: (spec.role === 'sfx' || !spec.role) && spec.sync == null ? info.lead : 0 };
  }
  const cue = CUES[spec.synth];
  // A palette voice draws pitch, timing and detune from its seed: the index gives each use its own.
  const samples = cue.voice
    ? normalizeStereo(renderCueStereo(cue, i + 1, (spec.length == null ? {} : { length: spec.length })), CUE_CEILING)
    : normalize(renderCue(cue), CUE_CEILING);
  const file = path.join(tmp, `cue${i}-${spec.synth}.wav`);
  fs.writeFileSync(file, encodeWav(samples));
  return { file, seconds: wavDuration(samples), peakDb: 20 * Math.log10(CUE_CEILING) + spec.gain };
}

const cueOf = ({ spec, peakDb }) => ({ name: voiceOf(spec), at: spec.at, peakDb, gain: spec.gain, gainSet: Boolean(spec.gainSet), defaultGain: spec.defaultGain ?? 0 });

const UNFIT_SFX_SECONDS = 2.5;

/** cueSpreadWarnings(tracks) -> string[]: balance lines plus beat-fit reminders for long unfitted SFX cues. */
export function cueSpreadWarnings(tracks) {
  const sfx = tracks.filter(({ spec }) => spec.role === 'sfx');
  const fit = sfx.flatMap(({ spec, seconds, lead = 0 }) => {
    if (!spec.src || spec.sync != null || spec.dur != null || spec.trimEnd != null) return [];
    const raw = Math.max(0, seconds - spec.trim - lead);
    if (raw <= UNFIT_SFX_SECONDS) return [];
    return [`${path.basename(spec.src)} at ${spec.at} s plays raw ${raw.toFixed(2)} s with no data-dur/data-to; fit it to its beat (see harness/sfx.md)`];
  });
  return [...balanceLines(sfx.map(cueOf)), ...fit];
}

const f = (n) => Number(n.toFixed(4));

function duckWindows(tracks, duration) {
  return tracks.flatMap(({ spec, seconds }) => {
    const db = spec.duck ?? (spec.role === 'vo' ? VO_DUCK_DB : null);
    if (db === null || spec.role === 'music') return [];
    const end = Math.min(duration, spec.at + playableOf(spec, seconds));
    return [{ a: spec.at, b: end, linear: 10 ** (db / 20) }];
  });
}

function duckExpr(windows) {
  return windows
    .map((w) => `(1-${f(1 - w.linear)}*clip(min((t-${f(w.a)})/${DUCK_ATTACK},(${f(w.b + DUCK_RELEASE)}-t)/${DUCK_RELEASE}),0,1))`)
    .join('*');
}

function trackChain({ spec, seconds, lead = 0 }, i, duration, windows) {
  const isMusic = spec.role === 'music';
  const room = Math.max(0.01, duration - spec.at);
  const rawPlayable = Math.max(0.01, (Math.min(seconds, spec.trimEnd ?? Infinity) - spec.trim) / (spec.rate ?? 1) - lead);
  const beatFit = !isMusic && spec.dur != null && spec.dur > 0;
  const playable = beatFit ? spec.dur : rawPlayable;
  const len = isMusic && playable < room ? room : Math.min(room, playable);
  const c = [`atrim=start=${f(spec.trim + lead)}`, 'asetpts=PTS-STARTPTS', `aresample=${RATE}`, 'aformat=channel_layouts=stereo'];
  if (spec.rate) c.push(`atrim=end=${f(rawPlayable * spec.rate)}`, 'asetpts=PTS-STARTPTS', ...tempoFilters(spec.rate), 'asetpts=PTS-STARTPTS');
  if (beatFit) {
    const stretch = Math.min(4, Math.max(0.25, rawPlayable / spec.dur));
    c.push(`atrim=end=${f(rawPlayable)}`, 'asetpts=PTS-STARTPTS', ...tempoChain(stretch), 'asetpts=PTS-STARTPTS');
  }
  if (spec.hp > 0) c.push(`highpass=f=${Math.round(spec.hp)}`);
  if (spec.lp > 0) c.push(`lowpass=f=${Math.round(spec.lp)}`);
  if (isMusic) c.push('aloop=loop=-1:size=2147483647', 'asetpts=N/SR/TB');
  c.push(`atrim=end=${f(len)}`, 'asetpts=PTS-STARTPTS', `volume=${f(spec.gain)}dB`);
  const cutIn = !isMusic && spec.trim > 0 ? CUT_FADE : 0;
  const cutOut = !isMusic && (beatFit || (spec.trimEnd != null && spec.trimEnd < seconds)) ? CUT_FADE : 0;
  const fadeIn = Math.max(spec.fadeIn, cutIn), fadeOut = Math.max(spec.fadeOut, cutOut);
  if (fadeIn > 0) c.push(`afade=t=in:st=0:d=${f(fadeIn)}`);
  if (fadeOut > 0) c.push(`afade=t=out:st=${f(Math.max(0, len - fadeOut))}:d=${f(fadeOut)}`);
  const ms = Math.round(spec.at * 1000);
  if (ms > 0) c.push(`adelay=${ms}|${ms}`, 'asetpts=N/SR/TB');
  if (isMusic && windows.length) c.push(`volume=eval=frame:volume='${duckExpr(windows)}'`);
  return `[${i}:a]${c.join(',')}[a${i}]`;
}

function lastJson(stderr) {
  const m = stderr.match(/\{[^{}]*"input_i"[^{}]*\}/g);
  if (!m) throw new Error('page-audio: loudnorm printed no measurement');
  return JSON.parse(m[m.length - 1]);
}

// The limiter lowers peaks above LIMITER_DB and passes everything below it untouched.
const LIMITER = `alimiter=limit=${f(10 ** (LIMITER_DB / 20))}:level=false`;

function normaliseFilter(mixWav, loudness) {
  const p1 = lastJson(run('ffmpeg', ['-hide_banner', '-nostats', '-i', mixWav, '-af', `loudnorm=I=${loudness}:TP=${PEAK_LIMIT_DB}:LRA=11:print_format=json`, '-f', 'null', '-']));
  if (!(parseFloat(p1.input_i) > -70)) return `aresample=${RATE}`;
  const measured = `measured_I=${p1.input_i}:measured_TP=${p1.input_tp}:measured_LRA=${p1.input_lra}:measured_thresh=${p1.input_thresh}:offset=${p1.target_offset}`;
  return `loudnorm=I=${loudness}:TP=${PEAK_LIMIT_DB}:LRA=11:${measured}:linear=true,aresample=${RATE}`;
}

/**
 * The filter graph that sums `chains` into [mix], exactly `duration` long. The pad and the trim count samples, not the mix's own
 * timestamps: an unbounded apad behind a timestamp trim once wrote a 117 GB wav under load. Pure.
 */
export function mixGraph(chains, duration) {
  const labels = chains.map((_, i) => `[a${i}]`).join('');
  return `${chains.join(';')};${labels}amix=inputs=${chains.length}:normalize=0:duration=longest:dropout_transition=0,apad=whole_len=${Math.round(duration * RATE)},asetpts=N/SR/TB,atrim=end=${f(duration)}[mix]`;
}

/** Mix the specs into `<tmp>/mix.wav` as written (no limiter, no normalising). Returns the wav path, the cue-spread warnings and the tracks ({ spec, file, seconds, peakDb }). */
function writeMix(specs, duration, tmp) {
  const tracks = specs.map((spec, i) => ({ spec, ...materialise(spec, tmp, i) }));
  const windows = duckWindows(tracks, duration);
  const graph = mixGraph(tracks.map((t, i) => trackChain(t, i, duration, windows)), duration);
  const mixWav = path.join(tmp, 'mix.wav');
  run('ffmpeg', ['-y', '-loglevel', 'error', ...tracks.flatMap((t) => ['-i', t.file]), '-filter_complex', graph, '-map', '[mix]', '-c:a', 'pcm_f32le', mixWav]);
  return { warnings: cueSpreadWarnings(tracks), mixWav, tracks };
}

const mixKey = (specs, duration) => crypto.createHash('sha1').update(JSON.stringify({
  specs, duration, kit: fs.statSync(path.join(REPO_ROOT, 'core/audio/kit.mjs')).mtimeMs,
  files: specs.filter((s) => s.src).map((s) => { const st = fs.statSync(s.src); return [st.size, st.mtimeMs]; }),
})).digest('hex');

/**
 * renderMixCached({ specs, duration, dir }) -> { mixWav, tracks, measured: { I, TP }, cached }
 * The mix as written, kept in `dir` with its tracks and loudness; a second call with the same specs, duration, source files and
 * synth kit returns them without rendering. `dir` is owned by this function.
 */
export function renderMixCached({ specs, duration, dir }) {
  const key = mixKey(specs, duration);
  const info = path.join(dir, 'mix.json');
  if (fs.existsSync(info)) {
    const kept = JSON.parse(fs.readFileSync(info, 'utf8'));
    if (kept.key === key && fs.existsSync(kept.mixWav)) return { ...kept, cached: true };
  }
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const { mixWav, tracks } = writeMix(specs, duration, dir);
  const kept = { key, mixWav, tracks, measured: measureFile(mixWav) };
  fs.writeFileSync(info, JSON.stringify(kept));
  return { ...kept, cached: false };
}

/** [{ name, change }] for every looped music file: how far its spectrum moves from half second to half second (harness/lib/bed-motion.mjs). The first BED_SECONDS only. */
function measureBeds(specs) {
  return specs.filter((s) => s.role === 'music' && s.src).map((s) => {
    const { samples } = decodeMono(s.src, BED_RATE, { seconds: 40 });
    return { name: path.basename(s.src), change: samples ? spectralChange(samples) : null };
  });
}

/** { I, TP, cues, beds }: integrated LUFS and true peak dBFS of the mix as written, before the limiter, each cue's { name, at, peakDb, gain, gainSet, defaultGain, role } and each music file's { name, change }; null when there are no specs. */
export function measureMixLevel({ specs, duration }) {
  if (!specs.length) return null;
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-audio-'));
  try {
    const { mixWav, tracks } = writeMix(specs, duration, tmp);
    const cues = tracks.map(cueOf).map((c, i) => ({ ...c, role: tracks[i].spec.role }));
    return { ...measureFile(mixWav), cues, beds: measureBeds(specs) };
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

/**
 * mixAndMux({ specs, duration, video, out, loudness = null }) -> { out, measured: { I, TP }, warnings }
 * The audio track is the mix as written plus a -1 dBTP limiter; `loudness` (LUFS) opts in to normalising
 * to it. `measured` is the loudness of the audio track as written into `out`, and one line prints it.
 * With no specs, `out` is the video copied with no audio track and `measured` is null. `warnings`
 * (cueSpreadWarnings) are printed to stderr and never fail the mix.
 */
export async function mixAndMux({ specs, duration, video, out, loudness = null }) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-audio-'));
  const tmpOut = `${out}.tmp-${process.pid}${path.extname(out) || '.mp4'}`;
  try {
    fs.mkdirSync(path.dirname(path.resolve(out)), { recursive: true });
    if (!specs.length) {
      run('ffmpeg', ['-y', '-loglevel', 'error', '-i', video, '-c', 'copy', '-movflags', '+faststart', tmpOut]);
      fs.renameSync(tmpOut, out);
      return { out, measured: null, warnings: [] };
    }
    const { warnings, mixWav } = writeMix(specs, duration, tmp);
    for (const w of warnings) console.warn(`page-audio: ${w}`);
    const af = loudness === null ? `${LIMITER},aresample=${RATE}` : `${normaliseFilter(mixWav, loudness)},${LIMITER}`;
    const encode = (trimDb) => {
      run('ffmpeg', ['-y', '-hide_banner', '-nostats', '-i', video, '-i', mixWav, '-map', '0:v', '-map', '1:a', '-c:v', 'copy', '-af', `${af},volume=${f(-trimDb)}dB`,
        '-c:a', 'aac', '-b:a', '192k', '-movflags', '+faststart', tmpOut]);
      return measureFile(tmpOut);
    };
    let measured = encode(0);
    // AAC raises sharp transients by up to about 1.5 dB over the limiter, so the encoded track is measured and lowered once by the overshoot.
    if (measured.TP > PEAK_LIMIT_DB) measured = encode(measured.TP - PEAK_LIMIT_DB + CODEC_MARGIN_DB);
    fs.renameSync(tmpOut, out);
    console.log(`page-audio: ${loudness === null ? 'mix as written' : `normalised to ${loudness} LUFS`}: ${measured.I.toFixed(1)} LUFS, ${measured.TP.toFixed(1)} dBTP`);
    if (loudness === null && measured.I < -24 && specs.some((s) => s.role === 'sfx') && !specs.some((s) => s.role === 'music')) {
      console.warn(`page-audio: SFX-only mix is quiet (${measured.I.toFixed(1)} LUFS vs -24..-16 target); raise cue data-gain by +${Math.max(1, Math.round(-20 - measured.I))} dB or set <meta name="loudness" content="-20">`);
    }
    return { out, measured, warnings };
  } finally {
    fs.rmSync(tmpOut, { force: true });
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

const stemName = (spec, i) => `cue-${String(i + 1).padStart(2, '0')}-${(spec.sfx || spec.synth || path.parse(spec.src).name).replace(/[^A-Za-z0-9_-]+/g, '-')}.wav`;

// One cue as the mix plays it (trim, gain, fades, the music duck), shifted so the file starts on the second the cue is heard.
function writeCue(track, i, duration, windows, dir) {
  const at = track.spec.at;
  const local = windows.map((w) => ({ ...w, a: w.a - at, b: w.b - at }));
  const chain = trackChain({ ...track, spec: { ...track.spec, at: 0 } }, 0, Math.max(0.01, duration - at), local);
  const file = path.join(dir, stemName(track.spec, i));
  run('ffmpeg', ['-y', '-loglevel', 'error', '-i', track.file, '-filter_complex', chain, '-map', '[a0]', '-c:a', 'pcm_s24le', file]);
  return { file, at, seconds: probeSeconds(file), name: voiceOf(track.spec), role: track.spec.role };
}

/**
 * writeStems({ specs, duration, loudness = null, dir }) -> { mix, cues: [{ file, at, seconds, name, role }] }: 48 kHz 24-bit wavs in `dir`
 * for an editor. `mix` (mix.wav) is the sound track of the final: the mix as written, `loudness` when set, the -1 dBTP limiter.
 * Each cue file holds one cue alone and starts at its `at`. With no specs: { mix: null, cues: [] }.
 */
export function writeStems({ specs, duration, loudness = null, dir }) {
  if (!specs.length) return { mix: null, cues: [] };
  fs.mkdirSync(dir, { recursive: true });
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-stems-'));
  try {
    const { mixWav, tracks } = writeMix(specs, duration, tmp);
    const af = loudness === null ? `${LIMITER},aresample=${RATE}` : `${normaliseFilter(mixWav, loudness)},${LIMITER}`;
    const mix = path.join(dir, 'mix.wav');
    run('ffmpeg', ['-y', '-loglevel', 'error', '-i', mixWav, '-af', af, '-c:a', 'pcm_s24le', mix]);
    const windows = duckWindows(tracks, duration);
    return { mix, cues: tracks.map((t, i) => writeCue(t, i, duration, windows, dir)) };
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

async function cli([pagePath, video, out]) {
  if (!pagePath || !video || !out) {
    console.error('usage: node harness/media/page-audio.mjs <page.html> <video.mp4> <out.mp4>');
    process.exit(2);
  }
  const { openPage, resolveFrame } = await import('./page-open.mjs');
  const { page, close } = await openPage(pagePath, resolveFrame(pagePath));
  let read;
  try {
    read = await readPageAudio(page, { pagePath: path.resolve(pagePath) });
  } finally {
    await close();
  }
  const r = await mixAndMux({ specs: read.specs, duration: probeSeconds(video), video, out, loudness: read.loudness });
  console.log(`${r.out}: ${read.specs.length} tracks${r.measured ? `, ${r.measured.I.toFixed(1)} LUFS, ${r.measured.TP.toFixed(1)} dBTP` : ', no audio'}`);
}

if (isMain(import.meta.url)) await cli(process.argv.slice(2));
