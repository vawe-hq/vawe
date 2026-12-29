// node engine/packaging/version.mjs [--check]
// package.json holds the one version. Writes it into every other file that has it, or with --check exits 1 when one
// differs. `npm version` runs it.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const { version } = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
const FILES = {
  'engine/Cargo.toml': /(\[workspace\.package\]\nversion = ")[^"]+/,
  'engine/Cargo.lock': /(\nname = "ve-[a-z]+"\nversion = ")[^"]+/g,
  'server.json': /("version": ")[^"]+/g,
  '.claude-plugin/plugin.json': /("version": ")[^"]+/,
  'README.md': /(releases\/download\/v|vawe-engine-darwin-arm64-)\d+\.\d+\.\d+/g,
};

const stale = [];
for (const [name, pattern] of Object.entries(FILES)) {
  const file = path.join(ROOT, name);
  const old = fs.readFileSync(file, 'utf8');
  if (old.search(pattern) < 0) throw new Error(`no version found in ${file}`);
  const next = old.replace(pattern, `$1${version}`);
  if (next === old) continue;
  stale.push(name);
  if (!process.argv.includes('--check')) fs.writeFileSync(file, next);
}
if (process.argv.includes('--check') && stale.length) {
  console.error(`${stale.join(', ')} not at ${version}\nfix: node engine/packaging/version.mjs`);
  process.exit(1);
}
console.log(`version ${version}${stale.length ? `: wrote ${stale.join(', ')}` : ''}`);
