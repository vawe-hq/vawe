// Where the vawe-engine binary and its ANGLE libraries are. No imports from the rest of vawe: `vawe-dev doctor` runs it alone.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
/** The file name of the engine binary: cargo adds .exe on Windows, and a lookup by path needs it. Pure. */
export const engineFile = (platform = process.platform) => (platform === 'win32' ? 'vawe-engine.exe' : 'vawe-engine');
const LIB_EXT = { win32: 'dll', darwin: 'dylib' };
/** The file names of the two ANGLE libraries on a platform. Pure. */
export const angleLibs = (platform = process.platform) => ['libEGL', 'libGLESv2'].map((lib) => `${lib}.${LIB_EXT[platform] ?? 'so'}`);

const siblingBins = () => {
  const dirs = [];
  let cur = ROOT;
  for (let i = 0; i < 4; i++) {
    const parent = path.dirname(cur);
    if (parent === cur) break;
    dirs.push(path.join(parent, 'vawe-engine', 'target', 'release', engineFile()));
    cur = parent;
  }
  return dirs;
};
const localBin = () => path.join(os.homedir(), '.local', 'bin', engineFile());

export const enginePackage = (platform = process.platform, arch = process.arch) => `@vawe/engine-${platform}-${arch}`;

export function locateEngine(env = process.env, resolve = (id) => createRequire(import.meta.url).resolve(id), exists = fs.existsSync) {
  if (env.VAWE_ENGINE_BIN) return { bin: env.VAWE_ENGINE_BIN, source: 'env' };
  try { return { bin: resolve(`${enginePackage()}/bin/${engineFile()}`), source: 'package' }; } catch { /* not installed */ }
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

/** The folder that holds ANGLE for WebGL: VE_ANGLE_DIR alone when set, else the binary's folder, else the cache. Null when none has both libraries. */
export function angleDir(bin, env = process.env, exists = fs.existsSync) {
  const has = (d) => angleLibs().every((lib) => exists(path.join(d, lib)));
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

