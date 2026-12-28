// node engine/packaging/version.mjs [--check]
// The CLI and the engine share one version: package.json holds it. Writes it into the engine manifest and lock file, or
// with --check exits 1 when they differ. `npm version` runs it.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ENGINE = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const { version } = JSON.parse(fs.readFileSync(path.join(ENGINE, '..', 'package.json'), 'utf8'));
const FILES = {
  'Cargo.toml': /(\[workspace\.package\]\nversion = ")[^"]+/,
  'Cargo.lock': /(\nname = "ve-[a-z]+"\nversion = ")[^"]+/g,
};

const stale = [];
for (const [name, pattern] of Object.entries(FILES)) {
  const file = path.join(ENGINE, name);
  const old = fs.readFileSync(file, 'utf8');
  if (old.search(pattern) < 0) throw new Error(`no version found in ${file}`);
  const next = old.replace(pattern, `$1${version}`);
  if (next === old) continue;
  stale.push(name);
  if (!process.argv.includes('--check')) fs.writeFileSync(file, next);
}
if (process.argv.includes('--check') && stale.length) {
  console.error(`engine/${stale.join(' and engine/')} not at ${version}\nfix: node engine/packaging/version.mjs`);
  process.exit(1);
}
console.log(`version ${version}${stale.length ? `: wrote ${stale.join(', ')}` : ''}`);
