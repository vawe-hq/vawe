// harness/dev/e2e.mjs: `vawe-dev e2e`. The page tests plus a half-size draft render of every page film and
// fixture page, in parallel, each checked for a non-empty mp4 of the right duration. It never stops at
// the first failure: one run reports on everything. Leaves quality/runs/e2e/<timestamp>/report.{json,md}
// and quality/runs/e2e/latest.json; only the newest KEEP_RUNS run directories stay.
// `--shard k/n` runs one part of it, for CI, and leaves latest.json alone: that file stands for a whole run.
// `--no-gpu` is for a machine with no ANGLE build: there the engine must refuse each WebGL page and say why, and that refusal is the pass.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync, spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { ensurePageFonts } from '../lib/ensure-fonts.mjs';
import { resolveDuration } from '../media/page-duration.mjs';
import { parseShard, pruneRuns, refusedForWebgl, shardOf, trackedPages, trackedFiles } from '../lib/e2e-runs.mjs';
import { mediaDuration } from '../lib/ffprobe.mjs';

const { values: options } = parseArgs({ options: { shard: { type: 'string' }, 'no-gpu': { type: 'boolean', default: false } } });
const shard = parseShard(options.shard);
if (!shard) {
  console.error(`error: --shard ${options.shard} is not k/n with k from 1 to n\n  fix: vawe-dev e2e --shard 1/6`);
  process.exit(2);
}

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const RUNS_DIR = path.join(repoRoot, 'quality', 'runs', 'e2e');
const stamp = new Date().toISOString().replace(/[:.]/g, '-');
const runDir = path.join(RUNS_DIR, stamp);
fs.mkdirSync(path.join(runDir, 'renders'), { recursive: true });

const PAGE_TESTS = ['tests/lib/pitch-card.test.mjs', 'tests/lib/constraints.test.mjs', 'tests/lib/pitch-probe.test.mjs', 'tests/lib/pitch-script.test.mjs', 'tests/lib/pitch-prompts.test.mjs', 'tests/lib/anatomy-score.test.mjs', 'tests/lib/web-assets.test.mjs', 'tests/lib/idea-markers.test.mjs', 'tests/lib/fix-list.test.mjs', 'tests/lib/material.test.mjs', 'tests/media/render-page-determinism.test.mjs', 'tests/media/render-page-draft-layout.test.mjs', 'tests/media/page-audio.test.mjs', 'tests/media/render-colour.test.mjs', 'tests/media/render-fixes.test.mjs', 'tests/media/split-glyphs.test.mjs', 'tests/media/first-draft-defaults.test.mjs', 'tests/media/page-data-dev.test.mjs', 'tests/media/pops-check.test.mjs'];
const CONCURRENCY = Math.max(2, Math.min(4, Math.floor(os.cpus().length / 2)));
const DURATION_SLACK_S = 0.15;
const KEEP_RUNS = 5;

const listDir = (dir) => (fs.existsSync(dir) ? fs.readdirSync(dir, { withFileTypes: true }) : []);

function findPages() {
  const pages = [];
  for (const d of listDir(path.join(repoRoot, 'films'))) {
    if (!d.isDirectory()) continue;
    const direct = path.join('films', d.name, 'page.html');
    if (fs.existsSync(path.join(repoRoot, direct))) pages.push(direct);
    for (const e of listDir(path.join(repoRoot, 'films', d.name))) {
      const nested = path.join('films', d.name, e.name, 'page.html');
      if (e.isDirectory() && fs.existsSync(path.join(repoRoot, nested))) pages.push(nested);
    }
  }
  for (const f of listDir(path.join(repoRoot, 'tests/fixtures/pages'))) {
    if (f.name.endsWith('.html')) pages.push(path.join('tests/fixtures/pages', f.name));
  }
  const tracked = trackedFiles(repoRoot, ['films', 'tests/fixtures/pages']);
  if (tracked === null) console.log('note: git ls-files failed, so e2e renders every page on disk, untracked films included');
  return trackedPages(pages, tracked);
}

function motionTests() {
  return listDir(path.join(repoRoot, 'tests/motion')).filter((f) => f.name.endsWith('.test.mjs')).map((f) => `tests/motion/${f.name}`);
}

function run(cmd, args) {
  const t0 = Date.now();
  return new Promise((resolve) => {
    const child = spawn(cmd, args, { cwd: repoRoot, env: { ...process.env, ...(options['no-gpu'] ? { VAWE_NO_WEBGL: '1' } : {}) } });
    let out = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { out += d; });
    child.on('error', (e) => resolve({ exitCode: 1, out: String(e.message), ms: Date.now() - t0 }));
    child.on('close', (code) => resolve({ exitCode: code ?? 1, out, ms: Date.now() - t0 }));
  });
}

async function renderCheck(page) {
  const name = page.replace(/[\\/]/g, '__').replace(/\.html$/, '');
  const mp4 = path.join(runDir, 'renders', `${name}.mp4`);
  const r = await run(process.execPath, ['harness/media/render-page.mjs', page, mp4]);
  if (options['no-gpu'] && refusedForWebgl(r)) return { name: `render ${page}`, pass: true, ms: r.ms, detail: 'refused, as it must be here: the page needs WebGL', log: '' };
  const problems = [];
  if (r.exitCode !== 0) problems.push(`render exited ${r.exitCode}`);
  else if (!fs.existsSync(mp4) || fs.statSync(mp4).size === 0) problems.push('no mp4 or an empty mp4');
  else {
    const want = await resolveDuration(path.join(repoRoot, page));
    const got = mediaDuration(mp4, NaN);
    if (!(got > 0)) problems.push('mp4 has no readable duration');
    else if (Number.isFinite(want) && want > 0 && Math.abs(got - want) > DURATION_SLACK_S) problems.push(`duration ${got.toFixed(2)}s, expected ${want}s`);
  }
  return { name: `render ${page}`, pass: problems.length === 0, ms: r.ms, detail: problems.join('; '), log: problems.length ? r.out.split('\n').slice(-8).join('\n') : '' };
}

function printResult(r) {
  console.log(`${r.pass ? '✓' : '✗'} ${r.name} (${(r.ms / 1000).toFixed(1)}s)${r.detail ? `: ${r.detail}` : ''}`);
  if (r.log) console.log(r.log.replace(/^/gm, '    '));
}

async function pool(tasks, limit) {
  const results = new Array(tasks.length);
  let next = 0;
  await Promise.all(Array.from({ length: Math.min(limit, tasks.length) }, async () => {
    while (next < tasks.length) { const i = next++; results[i] = await tasks[i](); printResult(results[i]); }
  }));
  return results;
}

const t0 = Date.now();
const pages = shardOf(findPages(), shard);
for (const p of pages) ensurePageFonts(path.join(repoRoot, p));
const tests = shardOf([...PAGE_TESTS, ...motionTests()].filter((f) => fs.existsSync(path.join(repoRoot, f))), shard);
const testRun = tests.length ? [
  async () => {
    const r = await run(process.execPath, ['--test', ...tests]);
    return { name: `node --test (${tests.length} file(s))`, pass: r.exitCode === 0, ms: r.ms, detail: r.exitCode === 0 ? '' : `exit ${r.exitCode}`, log: r.exitCode === 0 ? '' : r.out.split('\n').slice(-25).join('\n') };
  },
] : [];
const tasks = [...testRun, ...pages.map((p) => () => renderCheck(p))];
const results = await pool(tasks, CONCURRENCY);

let sha = 'unknown';
try { sha = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: repoRoot, encoding: 'utf8' }).trim(); } catch { /* no git, still report */ }
const pass = results.every((r) => r.pass);
const report = { timestamp: new Date().toISOString(), sha, pass, seconds: Number(((Date.now() - t0) / 1000).toFixed(1)), pages: pages.length, checks: results };
fs.writeFileSync(path.join(runDir, 'report.json'), JSON.stringify(report, null, 2) + '\n');
if (shard.total === 1) fs.writeFileSync(path.join(RUNS_DIR, 'latest.json'), JSON.stringify(report, null, 2) + '\n');
fs.writeFileSync(path.join(runDir, 'report.md'), [
  `# e2e run · ${report.timestamp}`,
  '',
  `${pass ? 'PASS' : 'FAIL'} · ${report.seconds}s · ${pages.length} page(s) · commit ${sha.slice(0, 8)}`,
  '',
  '| check | result | seconds | detail |',
  '| --- | --- | --- | --- |',
  ...results.map((r) => `| ${r.name} | ${r.pass ? 'pass' : 'FAIL'} | ${(r.ms / 1000).toFixed(1)} | ${r.detail} |`),
  '',
  ...results.filter((r) => r.log).map((r) => `## ${r.name}\n\n\`\`\`\n${r.log}\n\`\`\`\n`),
].join('\n'));

pruneRuns(RUNS_DIR, KEEP_RUNS);

console.log(`\n${pass ? '✓' : '✗'} e2e ${pass ? 'passed' : 'FAILED'} in ${report.seconds}s`);
console.log(`report: quality/runs/e2e/${stamp}/report.md`);
process.exit(pass ? 0 : 1);
