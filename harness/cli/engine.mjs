// --engine chrome|native|auto on the render verbs (dev, ship): which renderer draws the frames.
// chrome is the default pipeline. native runs the vawe-engine binary with the same arguments and outputs where the engine CLI can.
// auto asks `vawe-engine check <page>` and adapts: native when it passes, chrome (with one line saying why) when it does not.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { UsageError } from './parse.mjs';
import { ASPECTS } from '../../core/layout/aspects.js';
import { DataError, dataValue, paramsFilm } from '../lib/page-params.mjs';
import { motionPath } from '../lib/pixel-motion.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const siblingBins = () => {
  const dirs = [];
  let cur = ROOT;
  for (let i = 0; i < 4; i++) {
    const parent = path.dirname(cur);
    if (parent === cur) break;
    dirs.push(path.join(parent, 'vawe-engine', 'target', 'release', 'vawe-engine'));
    cur = parent;
  }
  return dirs;
};
const localBin = () => path.join(os.homedir(), '.local', 'bin', 'vawe-engine');

export const ENGINES = ['chrome', 'native', 'auto'];
export const engineFlag = (fallback) => ({
  name: 'engine', type: 'string', default: fallback,
  help: 'chrome, native (the vawe-engine binary: VAWE_ENGINE_BIN, else the @vawe/engine-<platform> package, else vawe-engine on PATH) or auto (native when `vawe-engine check` passes, else chrome with one line naming what native lacks). native and auto render in the foreground; the <audio> tags of the page are mixed in as on chrome (a whole render only).',
});
export const ENGINE_FLAG = engineFlag('chrome');

export function parseEngine(raw, fallback = 'chrome') {
  if (raw === undefined) return fallback;
  if (!ENGINES.includes(raw)) throw new UsageError(`unknown --engine ${raw}; valid: ${ENGINES.join(' ')}`);
  return raw;
}

export const enginePackage = (platform = process.platform, arch = process.arch) => `@vawe/engine-${platform}-${arch}`;

function locateEngine(env = process.env, resolve = (id) => createRequire(import.meta.url).resolve(id), exists = fs.existsSync) {
  if (env.VAWE_ENGINE_BIN) return { bin: env.VAWE_ENGINE_BIN, source: 'env' };
  try { return { bin: resolve(`${enginePackage()}/bin/vawe-engine`), source: 'package' }; } catch { /* not installed */ }
  for (const candidate of siblingBins()) {
    if (exists(candidate)) return { bin: candidate, source: 'sibling' };
  }
  const local = localBin();
  if (exists(local)) return { bin: local, source: 'local' };
  return { bin: 'vawe-engine', source: 'path' };
}

// The binary: VAWE_ENGINE_BIN, then the platform package, then a sibling Rust build or ~/.local/bin, then vawe-engine on PATH.
export function engineBin(env = process.env, resolve = (id) => createRequire(import.meta.url).resolve(id), exists = fs.existsSync) {
  return locateEngine(env, resolve, exists).bin;
}

/** Checks whether the vawe-engine binary resolves to an executable binary. */
export function engineAvailable(env = process.env) {
  const { bin, source } = locateEngine(env);
  const probe = spawnSync(bin, ['--help'], { encoding: 'utf8', stdio: 'ignore', timeout: 3000 });
  const available = !probe.error;
  return { available, bin, source: available ? source : source === 'path' ? 'none' : source };
}

/** The folder that holds ANGLE for WebGL: VE_ANGLE_DIR alone when set, else the binary's folder, else the cache. Null when none has both libraries. */
export function angleDir(bin, env = process.env, exists = fs.existsSync) {
  const has = (d) => exists(path.join(d, 'libEGL.dylib')) && exists(path.join(d, 'libGLESv2.dylib'));
  const candidates = env.VE_ANGLE_DIR ? [env.VE_ANGLE_DIR] : [path.dirname(bin), path.join(os.homedir(), '.cache', 'vawe-engine', 'angle')];
  return candidates.find(has) ?? null;
}

/** What `vawe-dev doctor` reports about the native engine: { found, bin, source, version, webgl }. `run(bin, args)` returns stdout or null. */
export function engineStatus(env = process.env, run = (bin, args) => { const r = spawnSync(bin, args, { encoding: 'utf8', timeout: 3000 }); return r.error || r.status !== 0 ? null : r.stdout; }, exists = fs.existsSync) {
  const { bin, source } = locateEngine(env);
  const out = run(bin, ['--version']);
  if (out === null) return { found: false, bin, source: 'none', version: null, webgl: false };
  return { found: true, bin, source, version: out.trim(), webgl: angleDir(bin, env, exists) !== null };
}

export const pageHasMedia = (page) => /<(audio|video)[\s>]/i.test(fs.readFileSync(page, 'utf8'));

/** The unsupported features `vawe-engine check` printed, as "css translate" and "dom ResizeObserver". Pure. */
export function unsupportedFeatures(output) {
  const found = [];
  for (const line of String(output).split('\n')) {
    const m = /^unsupported (css property|dom api): (.+)$/.exec(line.trim());
    if (m) found.push(`${m[1] === 'dom api' ? 'dom' : 'css'} ${m[2]}`);
  }
  return found;
}

/**
 * { use: 'native' | 'chrome' | 'refuse', line }. `probe()` returns { missing, status, output } for `vawe-engine check <page>`
 * and is called only when the decision needs it. Pure given the probe.
 */
export function decideEngine({ mode, blockers, probe }) {
  const missing = 'vawe-engine was not found: build it and set VAWE_ENGINE_BIN to its path, or put it on PATH';
  const refusedMissing = 'vawe-engine was not found\nfix: build it and set VAWE_ENGINE_BIN to its path, or put it on PATH';
  if (mode === 'native') {
    if (blockers.length) return { use: 'refuse', line: `--engine native cannot render this call: ${blockers.join(', ')}\nfix: use --engine chrome, or --engine auto, which falls back to chrome` };
    if (probe().missing) return { use: 'refuse', line: refusedMissing };
    return { use: 'native', line: null };
  }
  if (blockers.length) return { use: 'chrome', line: `engine auto: using chrome, native cannot do ${blockers.join(', ')}` };
  const result = probe();
  if (result.missing) return { use: 'chrome', line: `engine auto: using chrome. ${missing}` };
  if (result.status === 0) return { use: 'native', line: 'engine auto: using native' };
  const features = unsupportedFeatures(result.output);
  const why = features.length ? `native lacks ${features.join(', ')}` : `vawe-engine check exited ${result.status}`;
  return { use: 'chrome', line: `engine auto: using chrome, ${why}` };
}

/** The canonical JSON of the --data file, as the Chrome pipeline keys its file names with it. Throws a UsageError for a bad file. */
export function dataJson(v) {
  if (!v.data) return '';
  try { return dataValue(v.data); } catch (e) { throw e instanceof DataError ? new UsageError(e.message, e.fix) : e; }
}

/** The default output of the Chrome pipeline, which the native call must write to as well. `aspect` is the ratio of this render. Pure. */
export function defaultOut(kind, name, v, aspect = v.aspect) {
  const ratio = aspect && aspect !== 'all' ? aspect : '';
  const env = { VAWE_DATA: dataJson(v), VAWE_ASPECT: v.aspect === 'all' ? '' : ratio };
  const base = `${paramsFilm(name, env)}${aspect && v.aspect === 'all' ? `-${aspect.replace(':', 'x')}` : ''}`;
  if (kind === 'ship') return `out/${base}.mp4`;
  const range = v.from !== undefined || v.to !== undefined ? `-${v.from ?? 0}-${v.to ?? 'end'}` : '';
  return `out/${base}-draft${range}.mp4`;
}

/** The vawe-engine argument list for one render of a dev or ship call, at `aspect` (a ratio, or undefined for the page's own). Pure. */
export function nativeArgs(kind, v, page, name, aspect = v.aspect) {
  const ratio = aspect === 'all' ? undefined : aspect;
  const size = ratio ? ['--aspect', ratio] : kind === 'ship' ? [] : ['--size', '960x540'];
  const mode = kind === 'ship' ? ['--final', '--fps', '60', '--blur', '16'] : ['--draft', '--fps', '30'];
  const range = [...(v.from === undefined ? [] : ['--from', String(v.from)]), ...(v.to === undefined ? [] : ['--to', String(v.to)])];
  const options = [...(v.param ?? []).flatMap((p) => ['--param', p]), ...(v.master === 'prores' ? ['--prores'] : [])];
  return ['render', page, ...mode, ...size, ...range, ...options, '--out', v.out || defaultOut(kind, name, v, aspect)];
}

/** One run: its arguments, its mp4 and, for a whole dev draft, the motion file the engine may write beside it (harness/lib/pixel-motion.mjs). Pure. */
function nativeRun(kind, v, page, name, aspect) {
  const native = nativeArgs(kind, v, page, name, aspect);
  const out = native.at(-1);
  const whole = v.from === undefined && v.to === undefined;
  return { native, out, ...(kind === 'dev' && whole ? { motion: motionPath(out) } : {}) };
}

/** The renders a call makes: one, or one per named aspect for --aspect all. Throws a UsageError for --out with --aspect all. */
export function nativeRuns(kind, v, page, name) {
  if (v.aspect !== 'all') return [nativeRun(kind, v, page, name, v.aspect)];
  if (v.out) throw new UsageError('--aspect all writes one file per aspect: leave out --out');
  return Object.keys(ASPECTS).map((aspect) => nativeRun(kind, v, page, name, aspect));
}

/** Whether the binary's help names the --motion flag; an older engine does not know it and renders without it. */
export function engineKnowsMotion(bin) {
  return [['--help'], ['render', '--help']].some((args) => {
    const r = spawnSync(bin, args, { encoding: 'utf8', timeout: 3000 });
    return /--motion\b/.test(`${r.stdout ?? ''}${r.stderr ?? ''}`);
  });
}

/** Whether the Chrome pipeline would mix sound into this call: not a silent dev, a whole render, a page with <audio> or <video>. */
export const wantsSound = (kind, v, page) => !(kind === 'dev' && v.silent) && v.from === undefined && v.to === undefined && pageHasMedia(page);

/**
 * The step that renders. `chrome` is the Chrome step the verb would have run; with --engine chrome it is returned as is.
 * Otherwise the step is the dispatcher, which decides at run time and runs either renderer.
 */
export function renderStep({ engine, chrome, kind, v, page, name }) {
  if (engine === 'chrome') return chrome;
  const plan = { mode: engine, blockers: [], page, sound: wantsSound(kind, v, page), small: Boolean(v.small), lockLength: Boolean(v['lock-length']), runs: nativeRuns(kind, v, page, name), chrome: { script: chrome.script, args: chrome.args } };
  return { label: chrome.label, script: 'harness/media/engine-render.mjs', args: [JSON.stringify(plan)] };
}
