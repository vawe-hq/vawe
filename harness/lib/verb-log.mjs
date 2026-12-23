// One log entry and one last output line per `bin/vawe` call. Pure: bin/vawe owns the process and the clock.
import fs from 'node:fs';
import path from 'node:path';
import { filmKeyOf, namedAgent, agentId, modelId } from './runlog.mjs';
import { EXIT, EXIT_CAUSE, BROWSER_LOST } from './exit-codes.mjs';
import { step as stepOf, shellNext } from './next-step.mjs';

export const UNFILED = '_unfiled';
const pathsOf = (ext) => new RegExp(`(?:^|[\\s(\`"'=])((?:~\\/|\\/|[a-z]:[\\\\/]|\\.[\\\\/]|[\\w.-]+[\\\\/])[^\\s\`"')|]*\\.(?:${ext}))(?=$|[\\s)\`"'|,;:])`, 'gi');
const IMAGE = pathsOf('png|jpe?g|webp');
const FILE = pathsOf('mp4|webm|html|md|json');
const MAX_IMAGES = 20;
const MAX_REASON = 260;

/** The film a call is about: the page or mp4 it names (`new` names the film itself); UNFILED when it names none. */
export function filmOfCall(verb, positional, args = []) {
  if (verb === 'new' && positional[0]) return filmKeyOf(positional[0]);
  if (verb === 'footage' && positional[1]) return filmKeyOf(positional[1]);
  if (verb === 'moves' && args.includes('--only')) return args[args.indexOf('--only') + 1];
  const file = positional.find((p) => /\.(html|mp4|webm)$/i.test(p));
  return file ? filmKeyOf(file) : UNFILED;
}

/** The image paths a verb printed for the agent to Read, in order, once each. */
export function imagesIn(text) {
  return firstPaths(text, IMAGE);
}

/** The mp4, webm, html, md and json paths a verb printed, in order, once each. */
export function filesIn(text) {
  return firstPaths(text, FILE);
}

function firstPaths(text, re) {
  const seen = new Set();
  for (const m of String(text).matchAll(re)) {
    seen.add(m[1]);
    if (seen.size >= MAX_IMAGES) break;
  }
  return [...seen];
}

/** Why a call failed, in one line: the last meaningful stderr line, else the exit code or signal. */
export function reasonOf({ code, signal, stderr = '' }) {
  const line = String(stderr).split('\n').map((l) => l.trim()).filter((l) => l && !/^at /.test(l) && !/^Node\.js v\d/.test(l)).at(-1);
  const how = signal ? `killed by ${signal}` : `exit ${code}`;
  return line ? `${how}: ${line.slice(0, MAX_REASON)}` : how;
}

const CAUSES = [
  [/render slot|Navigation timeout/i, 'render slot or navigation timeout'],
  [BROWSER_LOST, 'browser lost'],
  [/killed by|exit 137/i, 'killed'],
  [/no such|missing|usage|unknown verb|not a valid|needs --/i, 'bad arguments'],
];

/** A short key that groups failures of one cause: the exit code names it, the reason text only for a call that exited 1 or was logged before the codes. */
export function causeOf(reason, code) {
  const hit = CAUSES.find(([re]) => re.test(reason ?? ''));
  if (code === EXIT.BROWSER && hit && hit[1] !== 'killed') return hit[1];
  if (EXIT_CAUSE[code]) return EXIT_CAUSE[code];
  return hit ? hit[1] : String(reason ?? 'unknown').replace(/^exit \d+: /, '').replace(/\d+(\.\d+)?/g, '#').slice(0, 50);
}

const TAGGED_VERBS = new Set(['dev', 'critique', 'ship']);

/** The stderr line for a dev, critique or ship call that names no agent or no model (the run log needs both to tell agents apart), else null. Pure. */
export function untaggedLine(verb, env = process.env) {
  if (!TAGGED_VERBS.has(verb)) return null;
  const unset = [!namedAgent(agentId(env)) && 'VAWE_AGENT', !modelId(env) && 'VAWE_MODEL'].filter(Boolean);
  return unset.length ? `vawe: ${unset.join(' and ')} not set, so the run log cannot tell this call from another agent's; export VAWE_AGENT=<name> VAWE_MODEL=<model>` : null;
}

/** What a call returned, as data: the fields bin/vawe prints as text, with paths made absolute against `work`. `next` is the step (data) when the caller has it, else the printed `next:` line as a plain-text step. */
export function resultOf({ verb, code, reason = null, text = '', work, nextStep = null, recommendedPrompt = null }) {
  const absolute = (p) => (path.isAbsolute(p) ? p : path.join(work, p));
  return {
    ok: code === 0,
    verb,
    reason: code === 0 ? null : reason,
    next: nextStep ?? /^next: (.*)$/m.exec(text)?.[1] ?? null,
    ...(recommendedPrompt ? { recommendedPrompt } : {}),
    images: imagesIn(text).map(absolute),
    files: filesIn(text).map(absolute),
    exitCode: code,
  };
}

const FRAMES_LINE = /^✓ (\S+\.(?:mp4|mov|webm)): (\d+) frame/m;
const NATIVE_FRAMES_LINE = /^rendered (\d+) frames in [0-9.]+ s[^:]*: (\S+\.(?:mp4|mov|webm))/m;
const WARNING = /^(?:advice|warning): (.+)$/gm;
const MAX_WARNINGS = 20;

function printedFramesOf(text) {
  const m = FRAMES_LINE.exec(text);
  if (m) return { file: m[1], frames: Number(m[2]) };
  const n = NATIVE_FRAMES_LINE.exec(text);
  return n ? { file: n[2], frames: Number(n[1]) } : null;
}

/** The one line `--json` prints: what a script needs from a dev, ship or wait call. `page` and `out` are as given or printed; `out`, `frames` and `next` are left out when the call printed none. `running` is true for a wait that ended on STILL RUNNING. */
export function jsonResultOf({ verb, code, reason = null, text = '', work, page = null, out = null, seconds, next: nextLine = null }) {
  const printed = printedFramesOf(text);
  const file = out ?? printed?.file ?? null;
  const warnings = [...new Set([...text.matchAll(WARNING)].map((m) => m[1].trim()))].slice(0, MAX_WARNINGS);
  const next = nextLine ?? /^next: (.*)$/m.exec(text)?.[1] ?? null;
  return {
    ok: code === 0, verb, ...(page ? { page } : {}), ...(file ? { out: path.isAbsolute(file) ? file : path.join(work, file) } : {}),
    exitCode: code, reason: code === 0 ? null : reason, durationSec: tenths(seconds),
    ...(printed ? { frames: printed.frames } : {}), warnings, ...(next ? { next } : {}),
    ...(verb === 'wait' && /STILL RUNNING/.test(text) ? { running: true } : {}),
  };
}

const tenths = (s) => Math.round(s * 10) / 10;

/** The reason a verb refused to run, from its `vawe: <verb> refused: <reason>` stderr line; null when it did not refuse. */
export function refusalOf(stderr = '') {
  return /^vawe: \S+ refused: (.+)$/m.exec(stderr)?.[1] ?? null;
}

/** The runs.jsonl fields of one call. `pageHash` is the digest of the page the call concerned (the ship gate reads it on a critique). `fresh` marks a critique a separate claude session wrote (`critique --fresh`). `stage` is the loop stage of the call (verbStage, else stage-say's stage for the film); `tagged` is false for a run no VAWE_AGENT names. `help` marks a `<verb> --help` lookup, `usage` a call the argument parser rejected, `refused` the reason a verb declined to run, `alias` the old verb name the agent typed (still, frames, sheet, strip, zoom, storyboard). */
export function verbEvent({ verb, args, stage = null, startMs, endMs, exitCode, reason = null, slotWaitS = null, images = [], pageHash = null, fresh = false, verdict = null, help = false, usage = false, refused = null, alias = null, env = process.env }) {
  return {
    cmd: 'verb', verb, args, stage,
    start: new Date(startMs).toISOString(), durationS: tenths((endMs - startMs) / 1000),
    exitCode, error: exitCode === 0 ? null : reason, slotWaitS: slotWaitS == null ? null : tenths(slotWaitS),
    images, tagged: namedAgent(agentId()) !== null,
    ...(pageHash ? { pageHash } : {}),
    ...(fresh ? { fresh: true } : {}),
    ...(verdict ? { verdict } : {}),
    ...(help ? { help: true } : {}),
    ...(usage ? { usage: true } : {}),
    ...(refused ? { refused } : {}),
    ...(alias ? { alias } : {}),
    ...(verb === 'ship' && env.VAWE_UNATTENDED === '1' ? { unattended: true } : {}),
  };
}

/** The last line of every call: survives a tail, a head -1 never needed. */
export function footerLine({ verb, code, reason, seconds }) {
  return code === 0 ? `vawe: ${verb} ok in ${seconds.toFixed(1)}s` : `vawe: ${verb} FAILED (${reason}) in ${seconds.toFixed(1)}s`;
}

export const verbRanSince = (records, verb, sinceMs) => records.some((r) => r.cmd === 'verb' && r.verb === verb && r.exitCode === 0 && Date.parse(r.start ?? r.at) > sinceMs);

/** A child script reports a fact about its call (`slotWaitS`) to the bin/vawe process that started it, through the file VAWE_VERB_NOTES names. A detached job outlives the verb that removed the file; with no reader left the note is dropped. */
export function noteVerb(fields, env = process.env) {
  if (!env.VAWE_VERB_NOTES) return;
  try {
    fs.appendFileSync(env.VAWE_VERB_NOTES, `${JSON.stringify(fields)}\n`);
  } catch (e) {
    if (e.code !== 'ENOENT') throw e;
  }
}

/** The merged notes of a call, later lines winning; {} when the file is missing. */
export function readNotes(file) {
  try {
    return Object.assign({}, ...fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)));
  } catch { return {}; }
}

/** The `next: ` line a child script prints for `step` (then `tail`), and the step itself handed to bin/vawe for its result file. */
export function nextLine(step, tail = '', env = process.env) {
  const whole = stepOf(step, tail);
  noteVerb({ nextStep: whole }, env);
  return `next: ${shellNext(whole)}`;
}
