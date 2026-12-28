// --engine chrome|native|auto on the render verbs (dev, ship): which renderer draws the frames.
// chrome is the default pipeline. native runs the vawe-engine binary with the same arguments and outputs where the engine CLI can.
// auto asks `vawe-engine check <page>` and adapts: native when it passes, chrome (with one line saying why) when it does not.
import fs from 'node:fs';
import { spawnSync } from 'node:child_process';
import { UsageError } from './parse.mjs';
import { ASPECTS, aspectDims } from '../../core/layout/aspects.js';
import { DataError, dataValue, paramsFilm, paramsQuery } from '../lib/page-params.mjs';
import { metaOf } from '../lib/page-meta.mjs';
import { motionPath } from '../lib/pixel-motion.mjs';

import { enginePackage, locateEngine, engineBin, angleDir, engineStatus } from '../lib/engine-locate.mjs';
export { enginePackage, engineBin, angleDir, engineStatus };

export const ENGINES = ['chrome', 'native', 'auto'];
export const engineFlag = (fallback) => ({
  name: 'engine', type: 'string', default: fallback,
  help: 'chrome, native (the vawe-engine binary: VAWE_ENGINE_BIN, else the build in engine/, else the @vawe/engine-<platform> package, else vawe-engine on PATH) or auto (native when `vawe-engine check` passes, else chrome with one line naming what native lacks). native and auto render in the foreground; the <audio> tags of the page are mixed in as on chrome (a whole render only).',
});
export const ENGINE_FLAG = engineFlag('chrome');

export function parseEngine(raw, fallback = 'chrome') {
  if (raw === undefined) return fallback;
  if (!ENGINES.includes(raw)) throw new UsageError(`unknown --engine ${raw}; valid: ${ENGINES.join(' ')}`);
  return raw;
}

/** Checks whether the vawe-engine binary resolves to an executable binary. */
export function engineAvailable(env = process.env) {
  const { bin, source } = locateEngine(env);
  const probe = spawnSync(bin, ['--help'], { encoding: 'utf8', stdio: 'ignore', timeout: 3000 });
  const available = !probe.error;
  return { available, bin, source: available ? source : source === 'path' ? 'none' : source };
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

/** What follows each `label` in the output; a text that ends in a colon goes on to the next line. */
const linesAfter = (output, label) => String(output).split('\n').flatMap((line, i, all) => {
  if (!line.startsWith(label)) return [];
  const text = line.slice(label.length).trim();
  return [text.endsWith(':') ? `${text} ${(all[i + 1] ?? '').trim()}`.trim() : text];
});

/** Why native cannot draw the page, from one failed `vawe-engine check`. Pure. */
function refusalReason({ status, output, failure }) {
  if (failure) return `vawe-engine check failed: ${failure}`;
  const features = unsupportedFeatures(output);
  if (features.length) return `native lacks ${features.join(', ')}`;
  const problems = linesAfter(output, 'page problem: ');
  if (problems.length) return `native cannot draw this page: ${problems[0]}${problems.length > 1 ? ` (and ${problems.length - 1} more)` : ''}`;
  const [error] = linesAfter(output, 'error: ');
  return `vawe-engine check exited ${status}${error ? `: ${error}` : ''}`;
}

/**
 * { use: 'native' | 'chrome' | 'refuse', line }. `probe()` returns { missing, status, output, failure } for `vawe-engine check <page>`
 * and is called only when the decision needs it. Pure given the probe.
 */
export function decideEngine({ mode, blockers, probe }) {
  const missing = 'vawe-engine was not found: run npm install @vawe/cli again, or make engine in a checkout, or set VAWE_ENGINE_BIN to the path of the binary';
  const refusedMissing = 'vawe-engine was not found\nfix: run npm install @vawe/cli again, or make engine in a checkout, or set VAWE_ENGINE_BIN to the path of the binary';
  if (mode === 'native') {
    if (blockers.length) return { use: 'refuse', line: `--engine native cannot render this call: ${blockers.join(', ')}\nfix: use --engine chrome, or --engine auto, which falls back to chrome` };
    if (probe().missing) return { use: 'refuse', line: refusedMissing };
    return { use: 'native', line: null };
  }
  if (blockers.length) return { use: 'chrome', line: `engine auto: using chrome, native cannot do ${blockers.join(', ')}` };
  const result = probe();
  if (result.missing) return { use: 'chrome', line: `engine auto: using chrome. ${missing}` };
  if (result.status === 0) return { use: 'native', line: 'engine auto: using native' };
  return { use: 'chrome', line: `engine auto: using chrome, ${refusalReason(result)}` };
}

/** The canonical JSON of the --data file, as the Chrome pipeline keys its file names with it. Throws a UsageError for a bad file. */
export function dataJson(v) {
  if (!v.data) return '';
  try { return dataValue(v.data); } catch (e) { throw e instanceof DataError ? new UsageError(e.message, e.fix) : e; }
}

/** The default output of the Chrome pipeline, which the native call must write to as well. `aspect` is the ratio of this render. Pure. */
export function defaultOut(kind, name, v, aspect = v.aspect) {
  const ratio = aspect && aspect !== 'all' ? aspect : '';
  const env = { VAWE_PARAMS: paramsQuery(v.param), VAWE_DATA: dataJson(v), VAWE_ASPECT: v.aspect === 'all' ? '' : ratio };
  const base = `${paramsFilm(name, env)}${aspect && v.aspect === 'all' ? `-${aspect.replace(':', 'x')}` : ''}`;
  if (kind === 'ship') return `out/${base}.mp4`;
  const range = v.from !== undefined || v.to !== undefined ? `-${v.from ?? 0}-${v.to ?? 'end'}` : '';
  return `out/${base}-draft${range}.mp4`;
}

/** The output size of a render, as resolveFrame of the Chrome pipeline gives it: the full canvas of the aspect, half of it for a dev draft. Pure. */
export function outputSize(kind, ratio) {
  const even = (n) => 2 * Math.round(n / 2);
  return aspectDims(ratio).map((side) => even(kind === 'ship' ? side : side / 2)).join('x');
}

const ownAspect = (page) => metaOf(fs.readFileSync(page, 'utf8'), 'aspect') || '16:9';

/** The vawe-engine argument list for one render of a dev or ship call, at `aspect` (a ratio, or undefined for the page's own). */
export function nativeArgs(kind, v, page, name, aspect = v.aspect) {
  const ratio = (aspect === 'all' ? undefined : aspect) ?? ownAspect(page);
  const size = ['--size', outputSize(kind, ratio)];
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
