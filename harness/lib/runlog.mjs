import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import os from 'node:os';
import { missingHooks } from './hook-check.mjs';
import { execFileSync } from 'node:child_process';

const RUNS_SUFFIX = '.runs.jsonl';

function gitInfo(cwd) {
  try {
    const opts = { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], cwd };
    const sha = execFileSync('git', ['rev-parse', '--short', 'HEAD'], opts).trim();
    const trackedDirty = execFileSync('git', ['status', '--porcelain', '--untracked-files=no'], opts).trim().length > 0;
    return { git: sha || null, trackedDirty };
  } catch { return { git: null, trackedDirty: false }; }
}

/** A film's key: its file name, or its folder name for a page (films/<name>/page.html). */
export function filmKeyOf(film) {
  const name = path.basename(String(film));
  if (name === 'page.html') return path.basename(path.dirname(path.resolve(String(film))));
  return name.replace(/\.(json|mp4|webm|html)$/, '').replace(/\.web$/, '').replace(/-draft(-[\d.]+-[\d.]+)?$/, '');
}

/** The folder of the run logs: <root>/out, or VAWE_RUNS_DIR (a test sets it so parallel tests share no log file). */
export const runsDir = (root = '.') => process.env.VAWE_RUNS_DIR || path.join(root, 'out');

/** out/<film-key>.runs.jsonl for a scene path, a page path or a bare film name. */
export function runsPathFor(film, root = '.') {
  return path.join(runsDir(root), `${filmKeyOf(film)}${RUNS_SUFFIX}`);
}

// An Agent-tool subagent shares the session id and CLAUDE_PID with its parent (measured 2026-09-27), so
// only VAWE_AGENT names an agent. Without it the id is the session plus a tag stable over the session's
// commands, and `namedAgent` tells it from a real name by the "#".
export function agentId(env = process.env) {
  if (env.VAWE_AGENT) return env.VAWE_AGENT;
  const session = env.CLAUDE_CODE_SESSION_ID;
  const tag = createHash('sha1').update(`${session ?? ''}:${env.CLAUDE_PID ?? process.ppid}`).digest('hex').slice(0, 4);
  return `${session ? session.slice(0, 8) : 'shell'}#${tag}`;
}

// CLAUDE_CODE_SUBAGENT_MODEL is the only model name Claude Code puts in a Bash call's environment (inspected 2026-10-28).
export const modelId = (env = process.env) => env.VAWE_MODEL || env.CLAUDE_CODE_SUBAGENT_MODEL || null;

/** The agent id when a person or a brief chose it (VAWE_AGENT), else null. Old records hold a CLAUDE_PID, which counts as a name. */
export const namedAgent = (agent) => (agent && !String(agent).includes('#') ? String(agent) : null);

const LIGHT_CMDS = new Set(['read', 'next-shown', 'taste-shown', 'hook']);

/** appendRun(film, event, { root }): write one JSON line to <root>/out, the event's own fields after the common ones (harness/lib/run-events.mjs builds them). `root` is also the repo the git stamp reads. */
export function appendRun(film, event = {}, { root } = {}) {
  const { git, trackedDirty } = LIGHT_CMDS.has(event.cmd) ? { git: null, trackedDirty: false } : gitInfo(root);
  const line = {
    at: new Date().toISOString(),
    cmd: event.cmd || 'unknown',
    film: filmKeyOf(film),
    session: process.env.CLAUDE_CODE_SESSION_ID || null,
    agent: agentId(),
    model: modelId(),
    git,
    trackedDirty,
    ...event,
  };
  const out = runsPathFor(film, root);
  fs.mkdirSync(path.dirname(out) || '.', { recursive: true });
  fs.appendFileSync(out, JSON.stringify(line) + '\n');
  return line;
}

const parseRuns = (text) => text.split('\n').filter(Boolean)
  .map((l) => { try { return JSON.parse(l); } catch { return null; } })
  .filter(Boolean);

/** The runs in one log file, or null when it is not there: another vawe process may remove it after the folder was listed. */
function runsIn(file) {
  try { return parseRuns(fs.readFileSync(file, 'utf8')); } catch (e) {
    if (e.code === 'ENOENT' || e.code === 'ENOTDIR') return null;
    throw e;
  }
}

/** readRuns(film) -> every logged run, oldest first. A corrupt line is dropped, not thrown. */
export function readRuns(film, root = '.') {
  return runsIn(runsPathFor(film, root)) ?? [];
}

/** The mp4 the last successful `vawe dev` of a film wrote, wherever --out put it, or null when none is logged or the file is gone. */
export function lastDraft(film, root = '.') {
  const file = readRuns(film, root).findLast((r) => r.cmd === 'dev' && !r.failed && r.file)?.file;
  return file && fs.existsSync(file) ? file : null;
}

/** readAllRuns(dir) -> [{ film, runs }] for every <film>.runs.jsonl in dir, by film name. */
export function readAllRuns(dir = 'out') {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir).filter((f) => f.endsWith(RUNS_SUFFIX)).sort()
    .map((f) => ({ film: f.slice(0, -RUNS_SUFFIX.length), runs: runsIn(path.join(dir, f)) }))
    .filter((f) => f.runs !== null);
}

/** True when the log-read hook is registered (hook-check.mjs) or has logged a Read since `sinceMs`: false means the hook is missing, not that nothing was looked at. */
export function readHookSeen(root = '.', home = os.homedir(), sinceMs = 0) {
  if (!missingHooks(root, home).some((h) => h.file === 'log-read.mjs')) return true;
  return readAllRuns(path.join(root, 'out')).some((f) => f.runs.some((r) => r.cmd === 'read' && Date.parse(r.at) >= sinceMs));
}

const argText = (r) => [].concat(r.args ?? []).join(' ');

/** True for a run-log row of a strip: a `frame` call with --cuts or --moment (a `strip` row of an older log too). */
export const isStripRun = (r) => r.cmd === 'verb' && (r.verb === 'strip' || (r.verb === 'frame' && /--(cuts|moment)\b/.test(argText(r))));

/** True for a run-log row of a storyboard: a `frame` call with --board or --directions, `see --plan` (a `storyboard` row of an older log too). */
export const isBoardRun = (r) => r.cmd === 'verb' && (r.verb === 'storyboard' || (r.verb === 'frame' && /--(board|directions)\b/.test(argText(r))) || (r.verb === 'see' && /--plan\b/.test(argText(r))));

/** The images a film's strip calls printed since `sinceMs` and which of them no Read event (in any film's log: a custom --out folder files its reads under another name) has opened since: { printed, unread }, absolute paths. */
export function looksSince(film, sinceMs, root = '.') {
  const abs = (p) => { const a = path.resolve(root, p); try { return fs.realpathSync(a); } catch { return a; } };
  const printed = [...new Set(readRuns(film, root)
    .filter((r) => isStripRun(r) && r.exitCode === 0 && Date.parse(r.start ?? r.at) > sinceMs)
    .flatMap((r) => r.images ?? []).map(abs))];
  const opened = new Set(readAllRuns(path.join(root, 'out'))
    .flatMap((f) => f.runs).filter((r) => r.cmd === 'read' && Date.parse(r.at) >= sinceMs).map((r) => abs(r.image)));
  return { printed, unread: printed.filter((p) => !opened.has(p)) };
}
