// node engine/packaging/publish.mjs <dir with the engine tarballs> [--dry-run]
// Publishes each @vawe/engine-<platform> tarball, then @vawe/cli with those packages as optional dependencies.
// A version that is on npm already is skipped, so a run that stopped half way can start again.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { PLATFORMS } from './platforms.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const MANIFEST = path.join(ROOT, 'package.json');
const args = process.argv.slice(2);
const dryRun = args.includes('--dry-run');
const dir = args.find((a) => !a.startsWith('--'));
if (!dir) {
  console.error('usage: node engine/packaging/publish.mjs <dir with the engine tarballs> [--dry-run]');
  process.exit(2);
}

const original = fs.readFileSync(MANIFEST, 'utf8');
const { name, version } = JSON.parse(original);
const engines = Object.keys(PLATFORMS).map((p) => ({ name: `@vawe/engine-${p}`, tarball: path.resolve(dir, `vawe-engine-${p}-${version}.tgz`) }));
const missing = engines.filter((e) => !fs.existsSync(e.tarball));
if (missing.length) {
  console.error(`missing: ${missing.map((e) => e.tarball).join(', ')}\nfix: gh release download v${version} --dir ${dir}`);
  process.exit(2);
}

const isPublished = (pkg) => spawnSync('npm', ['view', `${pkg}@${version}`, 'version'], { encoding: 'utf8' }).stdout.trim() === version;

function publish(pkg, target) {
  if (isPublished(pkg)) return console.log(`${pkg}@${version} is on npm already`);
  const run = spawnSync('npm', ['publish', target, '--access', 'public', ...(dryRun ? ['--dry-run'] : [])], { cwd: ROOT, stdio: 'inherit' });
  if (run.status !== 0) throw new Error(`npm publish ${pkg} failed`);
}

for (const e of engines) publish(e.name, e.tarball);
try {
  const optionalDependencies = Object.fromEntries(engines.map((e) => [e.name, version]));
  fs.writeFileSync(MANIFEST, `${JSON.stringify({ ...JSON.parse(original), optionalDependencies }, null, 2)}\n`);
  publish(name, '.');
} finally {
  fs.writeFileSync(MANIFEST, original);
}
