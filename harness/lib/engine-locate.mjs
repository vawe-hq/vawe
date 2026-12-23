// Where the vawe-engine binary and its ANGLE libraries are. No imports from the rest of vawe: `vawe-dev doctor` runs it alone.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const REPO_BUILD = path.join(ROOT, 'engine', 'target', 'release', 'vawe-engine');
const INSTALLER = path.join(ROOT, 'harness', 'lib', 'engine-install.mjs');
const resolvePackage = (id) => createRequire(import.meta.url).resolve(id);
const LIB_EXT = { win32: 'dll', darwin: 'dylib' };
/** The file names of the two ANGLE libraries on a platform, as the engine's webgl.rs loads them. Pure. */
export const angleLibs = (platform = process.platform) => ['libEGL', 'libGLESv2'].map((lib) => `${lib}.${LIB_EXT[platform] ?? 'so'}`);

export const enginePackage = (platform = process.platform, arch = process.arch) => `@vawe/engine-${platform}-${arch}`;
export const vaweVersion = () => JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version;

/** Where the engine that vawe downloads for itself is. Its folder has the version in the name, so a new vawe never runs an old engine. */
export const cachedEngine = (env = process.env, version = vaweVersion()) => path.join(env.VAWE_ENGINE_CACHE ?? path.join(os.homedir(), '.cache', 'vawe-engine'), version, 'bin', 'vawe-engine');

/** { bin, source }: VAWE_ENGINE_BIN, then the build in engine/, then the platform package, then the downloaded one. `bin` is null when none is there. */
export function locateEngine(env = process.env, resolve = resolvePackage, exists = fs.existsSync) {
  if (env.VAWE_ENGINE_BIN) return { bin: env.VAWE_ENGINE_BIN, source: 'env' };
  if (exists(REPO_BUILD)) return { bin: REPO_BUILD, source: 'repo' };
  try { return { bin: resolve(`${enginePackage()}/bin/vawe-engine`), source: 'package' }; } catch { /* not installed */ }
  const cached = cachedEngine(env);
  return exists(cached) ? { bin: cached, source: 'download' } : { bin: null, source: 'none' };
}

/** The engine to run. Downloads it when this computer has none; a failed download ends the process with the installer's message and code. */
export function engineBin(env = process.env) {
  const { bin } = locateEngine(env);
  if (bin) return bin;
  const r = spawnSync(process.execPath, [INSTALLER], { env: { ...env, NODE_USE_ENV_PROXY: '1' }, stdio: ['ignore', 'ignore', 'inherit'] });
  if (r.status !== 0) process.exit(r.status ?? 1);
  return cachedEngine(env);
}

/** The folder that holds ANGLE for WebGL: VE_ANGLE_DIR alone when set, else the binary's folder, else the cache. Null when none has both libraries. */
export function angleDir(bin, env = process.env, exists = fs.existsSync) {
  const has = (d) => angleLibs().every((lib) => exists(path.join(d, lib)));
  const candidates = env.VE_ANGLE_DIR ? [env.VE_ANGLE_DIR] : [path.dirname(bin), path.join(os.homedir(), '.cache', 'vawe-engine', 'angle')];
  return candidates.find(has) ?? null;
}

const stdoutOf = (bin, args) => { const r = spawnSync(bin, args, { encoding: 'utf8', timeout: 3000 }); return r.error || r.status !== 0 ? null : r.stdout; };

/** What `vawe-dev doctor` reports about the engine: { found, bin, source, version, webgl }. `run(bin, args)` returns stdout or null. */
export function engineStatus(env = process.env, run = stdoutOf, exists = fs.existsSync) {
  const { bin, source } = locateEngine(env, resolvePackage, exists);
  const out = bin && run(bin, ['--version']);
  if (!out) return { found: false, bin, source: 'none', version: null, webgl: false };
  return { found: true, bin, source, version: out.trim(), webgl: angleDir(bin, env, exists) !== null };
}
