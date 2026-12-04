// The Node API (harness/api.mjs) and `vawe batch` (harness/cli/batch.mjs): argv, result line, failure, ordering, job cap.
//   node --test tests/lib/api.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { render, renderArgv } from '../../harness/api.mjs';
import { runBatch, runRows, effectiveJobs, batchCode, dataFiles } from '../../harness/cli/batch.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const OK_LINE = { ok: true, verb: 'dev', page: 'p.html', out: '/o.mp4', exitCode: 0, reason: null, durationSec: 1.2, frames: 30, warnings: [] };

test('renderArgv: a draft is dev with the judge off, a final waits, every option is a flag', () => {
  assert.deepEqual(renderArgv({ page: 'p.html' }), ['dev', 'p.html', '--no-judge', '--json']);
  assert.deepEqual(renderArgv({ page: 'p.html', out: 'o.mp4', data: 'd.json', aspect: '1:1', final: true }), ['ship', 'p.html', '--wait', '--out', 'o.mp4', '--data', 'd.json', '--aspect', '1:1', '--json']);
  assert.throws(() => renderArgv({}), TypeError);
});

test('render returns the --json line, whatever noise precedes it', async () => {
  const exec = async () => ({ code: 0, stdout: `progress\n{not json\n${JSON.stringify(OK_LINE)}\nvawe: dev ok\n`, stderr: '' });
  assert.deepEqual(await render({ page: 'p.html' }, { exec }), OK_LINE);
});

test('render passes cwd and env to the child and keeps a failed result as data', async () => {
  const seen = [];
  const failed = { ...OK_LINE, ok: false, exitCode: 3, reason: 'page breaks the contract' };
  const exec = async (argv, opts) => { seen.push([argv, opts]); return { code: 3, stdout: `${JSON.stringify(failed)}\n`, stderr: '' }; };
  const result = await render({ page: 'p.html', cwd: '/w', env: { VAWE_UNATTENDED: '1' } }, { exec });
  assert.equal(result.exitCode, 3);
  assert.deepEqual(seen[0][1], { cwd: '/w', env: { VAWE_UNATTENDED: '1' } });
});

test('render without a result line returns a failed result with the last stderr line, and never exits', async () => {
  const exec = async () => ({ code: 1, stdout: '', stderr: 'boom\nlast words\n' });
  const result = await render({ page: 'p.html' }, { exec });
  assert.equal(result.ok, false);
  assert.equal(result.exitCode, 1);
  assert.equal(result.reason, 'last words');
});

test('dataFiles sorts the *.json files and refuses an empty or missing directory', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-batch-'));
  try {
    assert.throws(() => dataFiles(dir), /holds no \*\.json file/);
    for (const n of ['b.json', 'a.json', 'c.txt', '10.json']) fs.writeFileSync(path.join(dir, n), '{}');
    assert.deepEqual(dataFiles(dir).map((f) => path.basename(f)), ['10.json', 'a.json', 'b.json']);
    assert.throws(() => dataFiles(path.join(dir, 'none')), /no such directory/);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('effectiveJobs is capped by the render slots; a final leaves the draft slot free', () => {
  assert.equal(effectiveJobs(1, { env: { VAWE_RENDER_SLOTS: '4' } }), 1);
  assert.equal(effectiveJobs(9, { env: { VAWE_RENDER_SLOTS: '4' } }), 4);
  assert.equal(effectiveJobs(9, { final: true, env: { VAWE_RENDER_SLOTS: '4' } }), 3);
  assert.equal(effectiveJobs(9, { final: true, env: { VAWE_RENDER_SLOTS: '1' } }), 1);
  assert.equal(effectiveJobs(0, { env: {} }), 1);
  assert.equal(effectiveJobs(undefined, { env: {} }), 1);
});

test('runRows keeps the file order in its output, whichever row ends first, and runs at most `jobs` at once', async () => {
  const files = ['a', 'b', 'c', 'd'];
  let live = 0;
  let peak = 0;
  const delays = { a: 40, b: 5, c: 20, d: 1 };
  const renderRow = async (f) => {
    peak = Math.max(peak, ++live);
    await new Promise((r) => setTimeout(r, delays[f]));
    live--;
    return { data: f, ok: true };
  };
  const seen = [];
  const rows = await runRows(files, 2, renderRow, (row) => seen.push(row.data));
  assert.deepEqual(seen, files);
  assert.deepEqual(rows.map((r) => r.data), files);
  assert.equal(peak, 2);
});

test('batchCode: 0 when all pass, the shared code of the failures, else 1', () => {
  assert.equal(batchCode([{ ok: true }]), 0);
  assert.equal(batchCode([{ ok: true }, { ok: false, exitCode: 3 }, { ok: false, exitCode: 3 }]), 3);
  assert.equal(batchCode([{ ok: false, exitCode: 3 }, { ok: false, exitCode: 4 }]), 1);
});

const batchOver = async (argv, render) => {
  const out = [];
  const err = [];
  const code = await runBatch(argv, { render, out: (t) => out.push(t), err: (t) => err.push(t), env: { VAWE_RENDER_SLOTS: '2' } });
  return { code, out, err };
};

test('runBatch renders every file in order, goes on after a failed row, prints a summary and exits non-zero', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-batch-'));
  const page = path.join(dir, 'page.html');
  fs.writeFileSync(page, '<section data-world="a"></section>');
  for (const n of ['2.json', '1.json', '3.json']) fs.writeFileSync(path.join(dir, n), JSON.stringify({ n }));
  const calls = [];
  const render = async ({ page: p, data, final }) => {
    calls.push(path.basename(data));
    return path.basename(data) === '2.json' ? { ...OK_LINE, ok: false, exitCode: 3, reason: 'bad', out: undefined } : { ...OK_LINE, out: `/o/${path.basename(data)}.mp4`, page: p, final };
  };
  try {
    const { code, out } = await batchOver([page, '--data-dir', dir, '--json'], render);
    assert.deepEqual(calls, ['1.json', '2.json', '3.json']);
    const lines = out.map((l) => JSON.parse(l));
    assert.deepEqual(lines.slice(0, 3).map((l) => path.basename(l.data)), ['1.json', '2.json', '3.json']);
    assert.deepEqual(lines.slice(0, 3).map((l) => l.ok), [true, false, true]);
    assert.deepEqual(lines[3], { summary: true, ok: false, page, total: 3, failed: 1, jobs: 1, exitCode: 3 });
    assert.equal(code, 3);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('runBatch renders files with the same content once and reports both rows', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-batch-'));
  const page = path.join(dir, 'page.html');
  fs.writeFileSync(page, '<section data-world="a"></section>');
  fs.writeFileSync(path.join(dir, 'a.json'), '{"x":1,"y":2}');
  fs.writeFileSync(path.join(dir, 'b.json'), '{ "y": 2, "x": 1 }');
  fs.writeFileSync(path.join(dir, 'c.json'), '{"x":3}');
  const calls = [];
  const render = async ({ data }) => { calls.push(path.basename(data)); return OK_LINE; };
  try {
    const { code, out, err } = await batchOver([page, '--data-dir', dir, '--jobs', '2', '--json'], render);
    assert.equal(code, 0);
    assert.deepEqual(calls.sort(), ['a.json', 'c.json']);
    const rows = out.map((l) => JSON.parse(l));
    assert.equal(rows.length, 4);
    assert.equal(path.basename(rows[1].duplicateOf), 'a.json');
    assert.equal(rows[1].out, rows[0].out);
    assert.match(err.join('\n'), /b\.json has the same content as .*a\.json/);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('runBatch lowers --jobs to the render slots, says so, and exits 0 when all pass', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-batch-'));
  const page = path.join(dir, 'page.html');
  fs.writeFileSync(page, '<section data-world="a"></section>');
  fs.writeFileSync(path.join(dir, 'a.json'), '{}');
  try {
    const { code, out, err } = await batchOver([page, '--data-dir', dir, '--jobs', '8'], async () => OK_LINE);
    assert.equal(code, 0);
    assert.match(err.join('\n'), /--jobs 8 lowered to 2/);
    assert.match(out.at(-1), /^vawe: batch ok \(1 rendered\)$/);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('runBatch usage errors: no --data-dir is 2, a missing page or directory is 5, an unknown flag is 2', async () => {
  assert.equal((await batchOver([__filename(), '--data-dir', os.tmpdir(), '--nope'], async () => OK_LINE)).code, 2);
  assert.equal((await batchOver([__filename()], async () => OK_LINE)).code, 2);
  assert.equal((await batchOver(['/no/such/page.html', '--data-dir', os.tmpdir()], async () => OK_LINE)).code, 5);
  assert.equal((await batchOver([__filename(), '--data-dir', '/no/such/dir'], async () => OK_LINE)).code, 5);
});

function __filename() { return fileURLToPath(import.meta.url); }

test('bin/vawe batch --help and a bad directory work through the real CLI', () => {
  const help = spawnSync(process.execPath, ['bin/vawe', 'batch', '--help'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(help.status, 0);
  assert.match(help.stdout, /--data-dir/);
  const bad = spawnSync(process.execPath, ['bin/vawe', 'batch', 'films/none/page.html', '--data-dir', 'nope'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(bad.status, 5);
});

const hasChrome = fs.existsSync(path.join(os.homedir(), '.cache', 'puppeteer', 'chrome'));

test('one real tiny draft through render() reads the data and returns the result line', { skip: !hasChrome && 'no Chrome in the puppeteer cache', timeout: 60_000 }, async () => {
  const name = `zz-api-test-${process.pid}`;
  const film = path.join(ROOT, 'films', name);
  fs.mkdirSync(film, { recursive: true });
  fs.writeFileSync(path.join(film, 'page.html'), '<meta name="duration" content="1">\n<meta name="message" content="hi">\n<section data-world="hello"><h1 id="t"></h1></section>\n<script>document.getElementById("t").textContent = (window.VAWE_DATA || {}).title || "none"</script>\n<style>h1 { font-size: calc(var(--vh) * 0.12) }</style>\n');
  const data = path.join(film, 'd.json');
  fs.writeFileSync(data, '{"title":"A"}');
  try {
    const result = await render({ page: `films/${name}/page.html`, data: `films/${name}/d.json`, cwd: ROOT, env: { VAWE_AGENT: 'workflow-api', VAWE_MODEL: 'test' } });
    assert.equal(result.ok, true, result.reason);
    assert.equal(result.verb, 'dev');
    assert.equal(result.exitCode, 0);
    assert.match(result.out, new RegExp(`${name}-data-[0-9a-f]{8}-draft\\.mp4$`));
    assert.ok(fs.existsSync(result.out));
    assert.equal(result.frames, 30);
  } finally {
    fs.rmSync(film, { recursive: true, force: true });
    for (const f of fs.readdirSync(path.join(ROOT, 'out')).filter((n) => n.startsWith(name))) fs.rmSync(path.join(ROOT, 'out', f), { recursive: true, force: true });
  }
});
