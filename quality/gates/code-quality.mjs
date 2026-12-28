// The code may get simpler, never more tangled: a ratchet, not a threshold.
//
//   node quality/gates/code-quality.mjs           check against the baseline
//   node quality/gates/code-quality.mjs --write   accept the current state as the new baseline
//   node quality/gates/code-quality.mjs --top     what is worst right now
//
// The baseline holds a count per file per rule: oxlint findings (limits in .oxlintrc.json), and file-size, one per started
// 100 lines over 600, for JavaScript and Rust. A number is a question, not a verdict: a flat 30-case switch scores 31.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { gateFindings } from '../../harness/lib/findings.mjs';
import { sizeFindings } from '../../harness/lib/file-size.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const BASELINE = path.join(ROOT, 'quality/baselines/code-quality-baseline.json');
const SCAN = ['core', 'scripts', 'harness', 'quality', 'generators', 'films', 'studio'];
const SIZED = ['core', 'scripts', 'harness', 'quality', 'generators', 'studio', 'engine/crates'];
const write = process.argv.includes('--write');
const top = process.argv.includes('--top');

const bin = path.join(ROOT, 'node_modules/oxlint/bin/oxlint'); // run with node: the .bin shim is a shell script Windows cannot start
if (!fs.existsSync(bin)) {
  console.error('✗ oxlint is not installed. Run `npm install` at the repo root.');
  process.exit(2);
}

export function lint(paths = SCAN) {
  const r = spawnSync(process.execPath, [bin, '-c', path.join(ROOT, '.oxlintrc.json'), '--format=json', ...paths],
    { cwd: ROOT, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  let out;
  try { out = JSON.parse(r.stdout); } catch {
    console.error('✗ oxlint produced no readable JSON:\n' + String(r.stderr).slice(0, 400));
    process.exit(2);
  }
  return (out.diagnostics || []).map((d) => ({
    file: d.filename,
    rule: (/eslint\(([^)]+)\)/.exec(d.code) || [null, d.code])[1],
    line: d.labels && d.labels[0] ? d.labels[0].span.line : 0,
    message: d.message,
  }));
}

function sizes() {
  const files = spawnSync('git', ['ls-files', '--cached', '--others', '--exclude-standard', '--', ...SIZED], { cwd: ROOT, encoding: 'utf8' }).stdout.split('\n');
  return files.filter((f) => /\.(js|mjs|rs)$/.test(f) && !/(^|\/)(tests|vendor)(\/|\.rs$)/.test(f) && fs.existsSync(path.join(ROOT, f)))
    .flatMap((f) => sizeFindings(f, fs.readFileSync(path.join(ROOT, f), 'utf8').split('\n').length - 1));
}

const tally = (rows) => {
  const t = {};
  for (const r of rows) { const k = `${r.file}::${r.rule}`; t[k] = (t[k] || 0) + 1; }
  return t;
};

const rows = [...lint(), ...sizes()];
const now = tally(rows);

if (top) {
  // The message carries the measured number, so rank on it rather than storing a second copy.
  const scored = rows.map((r) => ({ ...r, n: Number((/of (\d+)|\((\d+)\)/.exec(r.message) || [])[1]
    || (/\((\d+)\)/.exec(r.message) || [])[1] || 0) }));
  scored.sort((a, b) => b.n - a.n);
  for (const r of scored.slice(0, 25)) console.log(`  ${String(r.n).padStart(4)}  ${r.file}:${r.line}  ${r.rule}`);
  process.exit(0);
}

const base = fs.existsSync(BASELINE) ? JSON.parse(fs.readFileSync(BASELINE, 'utf8')) : null;

if (!base || write) {
  fs.writeFileSync(BASELINE, JSON.stringify(now, null, 1) + '\n');
  const total = Object.values(now).reduce((a, b) => a + b, 0);
  const files = new Set(rows.map((r) => r.file)).size;
  console.log(`✓ baseline written: ${total} finding(s) across ${files} file(s), ${Object.keys(now).length} file/rule pair(s)`);
  if (base) {
    const was = Object.values(base).reduce((a, b) => a + b, 0);
    const d = was - total;
    console.log(d > 0 ? `  ${d} fewer than the previous baseline. The line just moved down and cannot move back.`
      : d < 0 ? `  ⚠ ${-d} MORE than before. You have accepted new debt on purpose.` : '  no change');
  }
  process.exit(0);
}

const worse = [];
for (const [k, n] of Object.entries(now)) {
  const had = base[k] || 0;
  if (n > had) worse.push([k, had, n]);
}
const better = [];
for (const [k, n] of Object.entries(base)) {
  const has = now[k] || 0;
  if (has < n) better.push([k, n, has]);
}

if (better.length) {
  console.log(`  ${better.length} file/rule pair(s) improved since the baseline:`);
  for (const [k, was, has] of better.slice(0, 10)) console.log(`    ${k.replace('::', '  ')}  ${was} -> ${has}`);
  if (better.length > 10) console.log(`    and ${better.length - 10} more`);
  console.log(`  Lock it in: vawe-dev check code-quality --write\n`);
}

if (!worse.length) {
  const total = Object.values(now).reduce((a, b) => a + b, 0);
  console.log(`✓ code-quality: nothing got more tangled (${total} known finding(s) held at the baseline)`);
  process.exit(0);
}

const f = gateFindings({ line: (r) => r.summary });
console.error(`✗ code-quality: ${worse.length} file/rule pair(s) got WORSE than the baseline.\n`);
for (const [k, had, n] of worse) {
  const [file, rule] = k.split('::');
  const lines = [...new Set(rows.filter((x) => x.file === file && x.rule === rule).map((r) => `      :${r.line}  ${r.message}`))].join('\n');
  f.fail('code-quality-worse', `  ${file}  ${rule}: ${had} -> ${n}\n${lines}`, { at: `${file}::${rule}` });
}
f.emit();
console.error(`\n  Split the function or the file so it does one job. The rules and their limits are in .oxlintrc.json.`);
console.error(`  If the new shape is genuinely right and the rule is wrong, say so and run: vawe-dev check code-quality --write`);
process.exit(f.records.some((r) => r.severity === 'error') ? 1 : 0);
