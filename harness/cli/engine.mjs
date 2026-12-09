// --engine chrome|native|auto on the render verbs (dev, ship): which renderer draws the frames.
// chrome is the default pipeline. native runs the vawe-engine binary with the same arguments and outputs.
// auto asks `vawe-engine check <page>` and adapts: native when it passes, chrome (with one line saying why) when it does not.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import { UsageError } from './parse.mjs';

export const ENGINES = ['chrome', 'native', 'auto'];
export const engineFlag = (fallback) => ({
  name: 'engine', type: 'string', default: fallback,
  help: 'chrome, native (the vawe-engine binary: VAWE_ENGINE_BIN, else the @vawe/engine-<platform> package, else vawe-engine on PATH) or auto (native when `vawe-engine check` passes, else chrome with one line naming what native lacks). native and auto render in the foreground; the <audio> tags of the page are mixed in as on chrome (a whole render only)',
});
export const ENGINE_FLAG = engineFlag('chrome');

export function parseEngine(raw, fallback = 'chrome') {
  if (raw === undefined) return fallback;
  if (!ENGINES.includes(raw)) throw new UsageError(`unknown --engine ${raw}; valid: ${ENGINES.join(' ')}`);
  return raw;
}

export const enginePackage = (platform = process.platform, arch = process.arch) => `@vawe/engine-${platform}-${arch}`;

// The binary: VAWE_ENGINE_BIN, then the platform package (an optional dependency), then vawe-engine on PATH.
export function engineBin(env = process.env, resolve = (id) => createRequire(import.meta.url).resolve(id)) {
  if (env.VAWE_ENGINE_BIN) return env.VAWE_ENGINE_BIN;
  try { return resolve(`${enginePackage()}/bin/vawe-engine`); } catch { return 'vawe-engine'; }
}

/** What the native engine cannot do for this call, one phrase each. Pure. */
export function nativeBlockers(v) {
  const blockers = [];
  if (v.param?.length) blockers.push('--param');
  if (v.data) blockers.push('--data');
  if (v.aspect === 'all') blockers.push('--aspect all');
  if (v.master) blockers.push('--master');
  if (v.small) blockers.push('--small');
  if (v['lock-length']) blockers.push('--lock-length');
  return blockers;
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
  if (mode === 'native') {
    if (blockers.length) return { use: 'refuse', line: `--engine native cannot render this call: ${blockers.join(', ')}; use --engine chrome (or auto, which falls back)` };
    if (probe().missing) return { use: 'refuse', line: missing };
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

const nameWithAspect = (name, aspect) => (aspect ? `${name}-${aspect.replace(':', 'x')}` : name);

/** The default output of the Chrome pipeline, which the native call must write to as well. Pure. */
export function defaultOut(kind, name, v) {
  const base = nameWithAspect(name, v.aspect);
  if (kind === 'ship') return `out/${base}.mp4`;
  const range = v.from !== undefined || v.to !== undefined ? `-${v.from ?? 0}-${v.to ?? 'end'}` : '';
  return `out/${base}-draft${range}.mp4`;
}

/** The vawe-engine argument list for a dev or ship call. Pure. */
export function nativeArgs(kind, v, page, name) {
  const size = v.aspect ? ['--aspect', v.aspect] : kind === 'ship' ? [] : ['--size', '960x540'];
  const mode = kind === 'ship' ? ['--final', '--fps', '60', '--blur', '16'] : ['--draft', '--fps', '30'];
  const range = [...(v.from === undefined ? [] : ['--from', String(v.from)]), ...(v.to === undefined ? [] : ['--to', String(v.to)])];
  return ['render', page, ...mode, ...size, ...range, '--out', v.out || defaultOut(kind, name, v)];
}

/** Whether the Chrome pipeline would mix sound into this call: not a silent dev, a whole render, a page with <audio> or <video>. */
export const wantsSound = (kind, v, page) => !(kind === 'dev' && v.silent) && v.from === undefined && v.to === undefined && pageHasMedia(page);

/**
 * The step that renders. `chrome` is the Chrome step the verb would have run; with --engine chrome it is returned as is.
 * Otherwise the step is the dispatcher, which decides at run time and runs either renderer.
 */
export function renderStep({ engine, chrome, kind, v, page, name }) {
  if (engine === 'chrome') return chrome;
  const native = nativeArgs(kind, v, page, name);
  const plan = { mode: engine, blockers: nativeBlockers(v), page, sound: wantsSound(kind, v, page), out: native.at(-1), chrome: { script: chrome.script, args: chrome.args }, native };
  return { label: chrome.label, script: 'harness/media/engine-render.mjs', args: [JSON.stringify(plan)] };
}
