import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { oldRuns, parseShard, pruneRuns, refusedForWebgl, shardOf, trackedPages, trackedFiles } from '../../harness/lib/e2e-runs.mjs';

const stamps = ['2026-10-01T10-00-00-000Z', '2026-10-03T10-00-00-000Z', '2026-10-02T10-00-00-000Z', '2026-10-04T10-00-00-000Z'];

test('oldRuns names every run but the newest keep, whatever the list order', () => {
  assert.deepEqual(oldRuns(stamps, 2), ['2026-10-01T10-00-00-000Z', '2026-10-02T10-00-00-000Z']);
});

test('oldRuns names nothing when there are at most keep runs', () => {
  assert.deepEqual(oldRuns(stamps, 4), []);
  assert.deepEqual(oldRuns(stamps, 9), []);
});

test('oldRuns never names latest.json or any other entry', () => {
  assert.deepEqual(oldRuns(['latest.json', 'notes', ...stamps], 1), [...stamps].sort().slice(0, 3));
});

test('pruneRuns deletes only the old run directories and keeps latest.json', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-runs-'));
  try {
    for (const s of stamps) fs.mkdirSync(path.join(dir, s, 'renders'), { recursive: true });
    fs.writeFileSync(path.join(dir, 'latest.json'), '{}');
    pruneRuns(dir, 2);
    assert.deepEqual(fs.readdirSync(dir).sort(), ['2026-10-03T10-00-00-000Z', '2026-10-04T10-00-00-000Z', 'latest.json']);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test('trackedFiles reads non-ASCII paths and gives null when git cannot run', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-utf-'));
  fs.mkdirSync(path.join(root, 'films', 'é'), { recursive: true });
  fs.writeFileSync(path.join(root, 'films', 'é', 'page.html'), 'x');
  execFileSync('git', ['init', '-q'], { cwd: root });
  execFileSync('git', ['add', '.'], { cwd: root });
  assert.ok(trackedFiles(root, ['films']).has('films/é/page.html'));
  assert.equal(trackedFiles(path.join(root, 'nope'), ['films']), null);
  assert.deepEqual(trackedPages(['a'], null), ['a']);
});

test('e2e renders tracked pages only, not an untracked work-in-progress film', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'e2e-tracked-'));
  const write = (f) => { fs.mkdirSync(path.dirname(path.join(root, f)), { recursive: true }); fs.writeFileSync(path.join(root, f), '<p>x</p>'); };
  write('films/examples/kept/page.html');
  write('films/wip/page.html');
  const git = (...a) => execFileSync('git', a, { cwd: root });
  git('init', '-q');
  git('add', 'films/examples/kept/page.html');
  const pages = ['films/examples/kept/page.html', 'films/wip/page.html'];
  assert.deepEqual(trackedPages(pages, trackedFiles(root, ['films'])), ['films/examples/kept/page.html']);
});

test('parseShard reads k/n, takes no value as the whole run, and refuses the rest', () => {
  assert.deepEqual(parseShard('2/6'), { index: 2, total: 6 });
  assert.deepEqual(parseShard('6/6'), { index: 6, total: 6 });
  assert.deepEqual(parseShard(undefined), { index: 1, total: 1 });
  for (const bad of ['', '0/6', '7/6', '1/0', '1', '1/', '/6', '-1/6', '1.5/6', ' 1/6', '1/6/2']) assert.equal(parseShard(bad), null, bad);
});

test('the shards together hold every item exactly once, also with more shards than items', () => {
  const items = Array.from({ length: 61 }, (_, i) => `page-${i}`);
  for (const total of [1, 2, 6, 61, 70]) {
    const parts = Array.from({ length: total }, (_, i) => shardOf(items, { index: i + 1, total }));
    assert.deepEqual(parts.flat().sort(), [...items].sort(), `${total} shards`);
  }
});

test('refusedForWebgl takes only the refusal of the engine, not another failure of a WebGL page', () => {
  const refusal = "error: p.html: page script error: Error: getContext('webgl2'): WebGL needs ANGLE: no ANGLE build (libEGL and libGLESv2) in /x";
  assert.equal(refusedForWebgl({ exitCode: 3, out: refusal }), true);
  assert.equal(refusedForWebgl({ exitCode: 4, out: refusal }), false);
  assert.equal(refusedForWebgl({ exitCode: 3, out: 'error: p.html: unsupported: text-wrap: pretty' }), false);
  assert.equal(refusedForWebgl({ exitCode: 0, out: '' }), false);
});

test('the engine still says the words that refusedForWebgl looks for', () => {
  const source = fs.readFileSync(new URL('../../engine/crates/ve-js/src/webgl.rs', import.meta.url), 'utf8');
  assert.ok(source.includes('"WebGL needs ANGLE: {e}.') && source.includes('"no ANGLE build (libEGL'));
});

test('CI runs every shard of e2e', () => {
  const workflow = fs.readFileSync(new URL('../../.github/workflows/gates.yml', import.meta.url), 'utf8');
  const shards = workflow.match(/shard: \[([\d, ]+)\]/)[1].split(',').map(Number);
  const total = Number(workflow.match(/e2e --shard \$\{\{ matrix\.shard \}\}\/(\d+)/)[1]);
  assert.deepEqual(shards, Array.from({ length: total }, (_, i) => i + 1));
});
