// node packaging/third-party.mjs <rust target> [cargo feature flags...]
// Prints THIRD-PARTY.md: every crate linked into the binary for that target, with its license, source and license texts.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const [target, ...features] = process.argv.slice(2);
if (!target) {
  console.error('usage: third-party.mjs <rust target> [cargo feature flags...]');
  process.exit(2);
}

function cargo(args) {
  const r = spawnSync('cargo', args, { encoding: 'utf8', maxBuffer: 1 << 28 });
  if (r.status !== 0) throw new Error(`cargo ${args[0]} failed: ${r.stderr}`);
  return r.stdout;
}

function linkedCrates() {
  const tree = cargo(['tree', '--locked', '-p', 've-cli', '--target', target, '-e', 'normal', '--prefix', 'none', '--format', '{p}', ...features]);
  return new Set(tree.split('\n').filter(Boolean).map((line) => line.split(' ').slice(0, 2).join(' ')));
}

function licenseTexts(dir) {
  return fs.readdirSync(dir).filter((f) => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && fs.statSync(path.join(dir, f)).isFile())
    .sort().map((f) => fs.readFileSync(path.join(dir, f), 'utf8').trim());
}

const linked = linkedCrates();
const { packages } = JSON.parse(cargo(['metadata', '--locked', '--format-version', '1', '--filter-platform', target]));
const crates = packages.filter((p) => linked.has(`${p.name} v${p.version}`) && !p.name.startsWith('ve-'))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));
const unnamed = crates.filter((c) => !c.license && !c.license_file);
if (unnamed.length) throw new Error(`no license named by: ${unnamed.map((c) => c.name).join(', ')}`);

console.log('# Third-party crates in vawe-engine\n\n| Crate | Version | License | Source |\n|---|---|---|---|');
for (const c of crates) console.log(`| ${c.name} | ${c.version} | ${c.license ?? 'see below'} | https://crates.io/crates/${c.name}/${c.version} |`);

const byText = new Map();
for (const c of crates) {
  for (const text of licenseTexts(path.dirname(c.manifest_path))) byText.set(text, [...(byText.get(text) ?? []), `${c.name} ${c.version}`]);
}
console.log('\n# License texts');
for (const [text, names] of byText) console.log(`\n## ${names.join(', ')}\n\n${text}`);
