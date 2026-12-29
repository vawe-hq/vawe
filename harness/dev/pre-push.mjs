#!/usr/bin/env node
// The checks of .githooks/pre-push and of `vawe-dev verify`, scoped to what changed. The hook runs push-guard itself.
//
//   node harness/dev/pre-push.mjs                                               verify: every check this branch and its uncommitted files can break
//   node harness/dev/pre-push.mjs --static                                      only the gates that need the source (CI runs this)
//   node harness/dev/pre-push.mjs --range <remote..local | sha> [--range ...]   run the guards and the planned checks
//   node harness/dev/pre-push.mjs --files a b c --dry-run                       print the plan for a file list, run nothing
//
// A range git cannot diff here (an unknown remote sha) plans every check.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { planChecks, e2eKey, renderEntries, CHECKS, STATIC_GATES } from '../lib/pre-push-plan.mjs';
import { operationInProgress } from '../lib/git-operation.mjs';
import { run as runGate } from '../lib/check-gate.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const E2E_GREEN = path.join(ROOT, 'quality/runs/e2e/green-key.json');
const UNIT_DIRS = ['tests/lib', 'tests/hooks', 'tests/dev'];

const git = (args) => spawnSync('git', args, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28 });
const node = (args, opts = {}) => spawnSync(process.execPath, args, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28, ...opts });

function branchFiles() {
  const base = git(['merge-base', 'origin/main', 'HEAD']).stdout.trim();
  const lists = [git(['diff', '--name-only', base || 'HEAD']), git(['ls-files', '--others', '--exclude-standard'])];
  return [...new Set(lists.flatMap((r) => r.stdout.split('\n').filter(Boolean)))];
}

function changedFiles(ranges) {
  const files = new Set();
  for (const range of ranges) {
    const diff = range.includes('..') ? git(['diff', '--name-only', range]) : git(['diff', '--name-only', `${git(['merge-base', 'origin/main', range]).stdout.trim()}..${range}`]);
    if (diff.status !== 0) return [];
    diff.stdout.split('\n').filter(Boolean).forEach((f) => files.add(f));
  }
  return [...files];
}

const testFiles = (dir) => fs.readdirSync(path.join(ROOT, dir), { withFileTypes: true })
  .flatMap((e) => (e.isDirectory() ? testFiles(path.join(dir, e.name)) : e.name.endsWith('.test.mjs') ? [path.join(dir, e.name)] : []));

const staticGates = () => STATIC_GATES.map((name) => runGate(name)).every((status) => status === 0);

function guards() {
  if (!staticGates()) return false;
  const warn = (out) => out.split('\n').filter((l) => /^⚠|grew/.test(l)).forEach((l) => console.error(l));
  const bench = node(['harness/dev/bench.mjs', 'fast']);
  warn(`${bench.stdout}\n${bench.stderr}`);
  return true;
}

const runInherit = (name, args) => {
  console.log(`pre-push: ${name}`);
  return node(args, { stdio: 'inherit' }).status === 0;
};

function e2eCache() {
  const tree = git(['ls-tree', 'HEAD']);
  if (tree.status !== 0) return { key: null };
  const names = renderEntries(tree.stdout).map((e) => e.name);
  const dirty = git(['status', '--porcelain', '--untracked-files=all', '--', ...names]).stdout.trim();
  return { key: dirty ? null : e2eKey(tree.stdout), dirty: Boolean(dirty) };
}

function runE2e() {
  const { key, dirty } = e2eCache();
  let green = null;
  try { green = JSON.parse(fs.readFileSync(E2E_GREEN, 'utf8')); } catch { /* no green run recorded */ }
  if (key && green?.key === key) {
    console.log(`pre-push: e2e reused, the render inputs are byte-equal to the green run at ${green.sha.slice(0, 9)}`);
    console.log(`✓ e2e passed in ${green.seconds}s`);
    return true;
  }
  console.log(`pre-push: e2e runs (${dirty ? 'the render inputs have uncommitted or untracked files, so no cached result applies' : green ? 'the render inputs changed since the last green run' : 'no green run recorded'})`);
  const ok = node(['harness/dev/e2e.mjs'], { stdio: 'inherit' }).status === 0;
  if (ok && key) {
    const report = JSON.parse(fs.readFileSync(path.join(ROOT, 'quality/runs/e2e/latest.json'), 'utf8'));
    fs.writeFileSync(E2E_GREEN, `${JSON.stringify({ key, sha: git(['rev-parse', 'HEAD']).stdout.trim(), seconds: report.seconds })}\n`);
  }
  return ok;
}

const ENGINE_STEPS = [
  ['fmt', '--all', '--', '--check'],
  ['clippy', '--locked', '--workspace', '--all-targets', '--', '-D', 'warnings'],
  ['test', '--locked', '--workspace'],
];

function runEngine() {
  for (const args of ENGINE_STEPS) {
    console.log(`pre-push: cargo ${args.join(' ')}`);
    const r = spawnSync('cargo', args, { cwd: path.join(ROOT, 'engine'), stdio: 'inherit' });
    if (r.error) console.error('cargo did not start: engine/SETUP.md says how to install Rust');
    if (r.status !== 0) return false;
  }
  return true;
}

const STEPS = {
  unit: () => runInherit(`unit tests (${UNIT_DIRS.join(', ')})`, ['--test', ...UNIT_DIRS.flatMap(testFiles).sort()]),
  e2e: runE2e,
  engine: runEngine,
};
const SLOW = {
  e2e: 'VAWE_E2E=1 or `vawe-dev verify` runs it here; CI runs it only by hand, before a release',
  engine: 'CI runs it; `vawe-dev verify` runs it here',
};

function main(argv) {
  const dryRun = argv.includes('--dry-run');
  const filesAt = argv.indexOf('--files');
  const ranges = argv.flatMap((a, i) => (argv[i - 1] === '--range' ? [a] : []));
  if (argv.includes('--static')) return staticGates() ? 0 : 1;
  const verify = filesAt < 0 && !ranges.length;
  const files = filesAt >= 0 ? argv.slice(filesAt + 1).filter((a) => !a.startsWith('--')) : verify ? branchFiles() : changedFiles(ranges);
  const { checks, reasons } = planChecks(files);
  console.log(`pre-push: ${files.length} changed file(s). Always: ${STATIC_GATES.join(', ')}, bench.`);
  for (const c of CHECKS.filter((c) => !checks.includes(c))) console.log(`pre-push: skip ${c} (no changed file can affect it)`);
  const deferred = verify ? [] : checks.filter((c) => SLOW[c] && !(c === 'e2e' && process.env.VAWE_E2E));
  const chosen = checks.filter((c) => !deferred.includes(c));
  for (const c of chosen) console.log(`pre-push: run ${c} (${reasons[c]})`);
  for (const c of deferred) console.log(`pre-push: skip ${c} (${SLOW[c]})`);
  if (dryRun) return 0;
  const pending = operationInProgress(path.resolve(ROOT, git(['rev-parse', '--git-dir']).stdout.trim()));
  if (pending) { console.error(pending); return 1; }
  if (!guards()) return 1;
  for (const c of chosen) if (!STEPS[c]()) { console.error(`pre-push blocked: ${c} failed. Fix it, or push with --no-verify when you know better.`); return 1; }
  return 0;
}

process.exit(main(process.argv.slice(2)));
