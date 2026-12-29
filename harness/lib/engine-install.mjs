#!/usr/bin/env node
// Downloads the vawe-engine of this version of vawe into ~/.cache/vawe-engine/<version> and checks its SHA-256.
//   node harness/lib/engine-install.mjs
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { cachedEngine, vaweVersion } from './engine-locate.mjs';
import { isMain } from './is-main.mjs';

const RELEASES = 'https://github.com/vawe-hq/vawe/releases/download';
const TARGETS = new Set(['darwin-arm64', 'darwin-x64', 'linux-x64', 'linux-arm64']);
const BUILD_IT = 'build it in a checkout with `make engine` (needs Rust, engine/SETUP.md), or set VAWE_ENGINE_BIN to a vawe-engine';
const DOWNLOAD_MS = 10 * 60 * 1000;

const isMusl = () => process.platform === 'linux' && !process.report.getReport().header.glibcVersionRuntime;

/** The release file name for this computer. Throws with the fix when there is no engine for it. */
export function engineArchive(version, { platform = process.platform, arch = process.arch, musl = isMusl() } = {}) {
  const target = `${platform}-${arch}`;
  if (!TARGETS.has(target) || musl) throw new Error(`there is no ready vawe-engine for ${target}${musl ? ' with musl' : ''}\nfix: ${platform === 'win32' ? 'run vawe in WSL 2 or in Docker' : BUILD_IT}`);
  return `vawe-engine-${target}-${version}.tgz`;
}

const releaseUrl = (releases, version, name) => `${releases}/v${version}/${name}`;

/** The address of the engine of `version` for every computer that has one. */
export const engineUrls = (version, releases = RELEASES) => [...TARGETS].map((t) => releaseUrl(releases, version, `vawe-engine-${t}-${version}.tgz`));

async function download(url) {
  const r = await fetch(url, { signal: AbortSignal.timeout(DOWNLOAD_MS) });
  if (!r.ok) throw new Error(`${url} answered ${r.status}`);
  return Buffer.from(await r.arrayBuffer());
}

/** Throws when `bytes` do not have the SHA-256 in `sumFile`, the text `shasum -a 256` prints. */
export function checkSum(bytes, sumFile, name) {
  const expected = sumFile.trim().split(/\s+/)[0];
  const got = crypto.createHash('sha256').update(bytes).digest('hex');
  if (got !== expected) throw new Error(`${name} is damaged: its SHA-256 is ${got}, the release says ${expected}`);
}

/** Unpacks the archive beside `bin`'s folder and moves it into place in one step, so a second install at the same time cannot see half of it. */
export function unpackEngine(archive, bin) {
  const home = path.dirname(path.dirname(bin));
  fs.mkdirSync(path.dirname(home), { recursive: true });
  const work = fs.mkdtempSync(path.join(path.dirname(home), '.install-'));
  try {
    fs.writeFileSync(path.join(work, 'engine.tgz'), archive);
    const r = spawnSync('tar', ['-xzf', 'engine.tgz'], { cwd: work, encoding: 'utf8' });
    if (r.status !== 0) throw new Error(`cannot unpack the engine: ${r.error?.message ?? r.stderr.trim()}`);
    fs.chmodSync(path.join(work, 'package', 'bin', 'vawe-engine'), 0o755);
    try { fs.renameSync(path.join(work, 'package'), home); } catch (e) { if (!fs.existsSync(bin)) throw e; }
  } finally { fs.rmSync(work, { recursive: true, force: true }); }
}

export async function installEngine({ version = vaweVersion(), bin = cachedEngine(), releases = process.env.VAWE_ENGINE_RELEASES ?? RELEASES } = {}) {
  if (fs.existsSync(bin)) return bin;
  const name = engineArchive(version);
  const url = releaseUrl(releases, version, name);
  console.error(`vawe: getting its engine, once (about 35 MB): ${url}`);
  try {
    const [archive, sum] = await Promise.all([download(url), download(`${url}.sha256`)]);
    checkSum(archive, sum.toString('utf8'), name);
    unpackEngine(archive, bin);
  } catch (e) { throw new Error(`cannot get vawe-engine: ${e.cause?.code ? `${e.message} (${e.cause.code})` : e.message}\nfix: check the connection and run it again, or ${BUILD_IT}`); }
  console.error(`vawe: the engine is ready in ${path.dirname(bin)}`);
  return bin;
}

if (isMain(import.meta.url)) installEngine().catch((e) => { console.error(`error: ${e.message}`); process.exit(5); });
