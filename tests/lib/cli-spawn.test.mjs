import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { findCli, spawnCli, spawnCliSync } from '../../harness/lib/cli-spawn.mjs';
import { pidAlive } from '../../harness/lib/pid-alive.mjs';
import { fakeCli, withOnlyPath, until } from '../fixtures/fake-cli.mjs';

const WINDOWS = process.platform === 'win32';
const STAY = 'setTimeout(() => {}, 60000);';
const PIPES = { stdio: ['pipe', 'pipe', 'pipe'] };
const closed = (child) => new Promise((resolve) => {
  let out = '';
  child.stdout?.on('data', (c) => { out += c; });
  child.on('error', (error) => resolve({ error, out }));
  child.on('close', (code) => resolve({ code, out }));
});

test('findCli finds the file npm installs, and null when PATH has no such tool', () => {
  const { dir } = fakeCli('codex');
  assert.equal(findCli('codex', { PATH: dir })?.toLowerCase(), path.join(dir, WINDOWS ? 'codex.cmd' : 'codex').toLowerCase());
  assert.equal(findCli('gemini', { PATH: dir }), null);
  assert.equal(findCli('codex', { PATH: '' }), null);
});

test('findCli reads PATH before a variable that differs only in case, and Path where that is the name', () => {
  const { dir } = fakeCli('codex');
  assert.ok(findCli('codex', { path: '/nowhere', PATH: dir }));
  if (WINDOWS) assert.ok(findCli('codex', { Path: dir }));
});

test('findCli skips a script file Windows cannot start, though PATHEXT lists it', { skip: !WINDOWS && 'PATHEXT is Windows only' }, () => {
  const { dir } = fakeCli('codex');
  fs.writeFileSync(path.join(dir, 'codex.js'), '');
  assert.match(findCli('codex', { PATH: dir, PATHEXT: '.JS;.CMD' }), /codex\.cmd$/i);
});

test('every argument reaches the tool as given, and none runs as a command', async () => {
  const { dir, calls } = fakeCli('claude');
  const mark = path.join(dir, 'pwned.txt');
  const args = ['plain', '', 'two words', '{"disableAllHooks":true}', 'Read,Edit(films/a b/page.html)', '%PATH%', '100%', '^caret^', 'a!b!', '<in >out |pipe', 'é ü 日本', 'C:\\dir\\', 'C:\\two words\\', 'back\\"quote',
    `x & echo 1 > ${mark}`, `x" & echo 1 > "${mark}" & "`];
  const r = await withOnlyPath(dir, () => spawnCliSync('claude', args, { input: '', encoding: 'utf8' }));
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(calls()[0].argv, args);
  assert.equal(fs.existsSync(mark), false);
});

test('input reaches stdin whole: newlines, quotes and shell characters', async () => {
  const input = 'line one\nline "two" & echo %PATH%\r\n\n日本 ^ | > end';
  const { dir, calls } = fakeCli('claude', 'process.stdout.write("done");');
  const { out } = await withOnlyPath(dir, () => closed(spawnCli('claude', ['-p'], { ...PIPES, input })));
  assert.equal(out, 'done');
  assert.equal(calls()[0].stdin, input);
});

test('a { flag, text } argument reaches the tool: inline where that is safe, else as <flag>-file, removed after the run', async () => {
  const text = 'rule one & echo x\nrule "two" %PATH%';
  const { dir, calls } = fakeCli('claude');
  await withOnlyPath(dir, () => closed(spawnCli('claude', ['-p', { flag: '--append-system-prompt', text }, '--verbose'], { ...PIPES, input: 'hi' })));
  const [{ argv, files }] = calls();
  if (!WINDOWS) return assert.deepEqual(argv, ['-p', '--append-system-prompt', text, '--verbose']);
  assert.deepEqual([argv[0], argv[1], argv[3]], ['-p', '--append-system-prompt-file', '--verbose']);
  assert.equal(files['--append-system-prompt-file'], text);
  assert.equal(fs.existsSync(argv[2]), false);
});

test('a newline in an argument is refused for a .cmd tool, never cut short', { skip: !WINDOWS && 'cmd.exe only' }, async () => {
  const { dir, calls } = fakeCli('claude');
  await withOnlyPath(dir, () => assert.throws(() => spawnCliSync('claude', ['-p', 'one\ntwo'], {}), /line break/));
  assert.deepEqual(calls(), []);
});

test('a tool in a folder with spaces, brackets and a percent sign starts', async () => {
  const dir = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-fake-cli-')), 'a b (c) 100%');
  fs.mkdirSync(dir);
  const { calls } = fakeCli('gemini', '', { dir });
  const r = await withOnlyPath(dir, () => spawnCliSync('gemini', ['x y'], { input: '', encoding: 'utf8' }));
  assert.equal(r.status, 0, r.stderr);
  assert.deepEqual(calls()[0].argv, ['x y']);
});

test('the exit code comes through', async () => {
  const { dir } = fakeCli('claude', 'process.exitCode = 3;');
  assert.equal((await withOnlyPath(dir, () => closed(spawnCli('claude', [], { ...PIPES, input: '' })))).code, 3);
});

test('a tool that is not on PATH is ENOENT, async and sync, with input waiting', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-fake-cli-'));
  await withOnlyPath(dir, async () => {
    assert.equal((await closed(spawnCli('claude', [], { ...PIPES, input: 'hi' }))).error?.code, 'ENOENT');
    assert.equal(spawnCliSync('claude', [], { input: 'hi' }).error?.code, 'ENOENT');
  });
});

test('the PATH of the env option decides which tool starts', () => {
  const { dir, calls } = fakeCli('claude');
  spawnCliSync('claude', ['x'], { input: '', env: { ...process.env, PATH: dir, Path: dir } });
  assert.equal(calls().length, 1);
});

test('kill() ends the tool itself, not only the shell that started it', async () => {
  const { dir, calls } = fakeCli('claude', STAY);
  const child = await withOnlyPath(dir, () => spawnCli('claude', [], { ...PIPES, input: '' }));
  const done = closed(child);
  await until(() => calls().length);
  const [{ pid }] = calls();
  assert.ok(pidAlive(pid));
  child.kill();
  assert.ok(await until(() => !pidAlive(pid)), 'the tool runs on');
  await done;
});

test('a sync run past its timeout ends the tool itself', async () => {
  const { dir, calls } = fakeCli('claude', STAY);
  const r = await withOnlyPath(dir, () => spawnCliSync('claude', [], { input: '', timeout: 3000 }));
  assert.equal(r.error?.code, 'ETIMEDOUT');
  const [{ pid }] = calls();
  assert.ok(await until(() => !pidAlive(pid)), 'the tool runs on');
});
