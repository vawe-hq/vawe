import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { missingHooks, hookAdvice, LIVE_HOOKS } from '../../harness/lib/hook-check.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const dir = () => fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-hooks-'));
const write = (base, name, settings) => {
  fs.mkdirSync(path.join(base, '.claude'), { recursive: true });
  fs.writeFileSync(path.join(base, '.claude', name), JSON.stringify(settings));
};
const reg = (event, file, matcher = null) => ({ hooks: { [event]: [{ ...(matcher ? { matcher } : {}), hooks: [{ type: 'command', command: `node harness/live/${file}` }] }] } });
const merged = (...all) => ({ hooks: Object.assign({}, ...all.map((s) => s.hooks)) });

test('with no settings file every live hook is missing', () => {
  assert.deepEqual(missingHooks(dir(), dir()).map((h) => h.file), LIVE_HOOKS.map((h) => h.file));
});

test('a hook in the project, the user or the local settings counts as registered', () => {
  const root = dir(), home = dir();
  write(root, 'settings.json', reg('PostToolUse', 'log-read.mjs'));
  write(home, 'settings.json', reg('PreToolUse', 'verb-hint.mjs'));
  write(root, 'settings.local.json', merged(reg('UserPromptSubmit', 'stage-say.mjs'), reg('PostToolUse', 'stage-say.mjs --after-tool', 'Bash')));
  write(home, 'settings.local.json', merged(reg('PreToolUse', 'no-blanket-git.mjs'), reg('SessionStart', 'shell-env.mjs')));
  assert.deepEqual(missingHooks(root, home), []);
});

test('the stage hook after a tool counts only with --after-tool on a PostToolUse Bash matcher', () => {
  const root = dir(), home = dir();
  write(root, 'settings.json', merged(reg('UserPromptSubmit', 'stage-say.mjs'), reg('PostToolUse', 'stage-say.mjs', 'Bash')));
  const missing = missingHooks(root, home).filter((h) => h.file === 'stage-say.mjs');
  assert.deepEqual(missing.map((h) => h.args), ['--after-tool']);
  assert.match(hookAdvice(missing)[0], /stage-say\.mjs --after-tool is not registered.*"matcher":"Bash".*"command":"node harness\/live\/stage-say\.mjs --after-tool"/);
});

test('a hook on the wrong event, and a settings file that is not JSON, do not count', () => {
  const root = dir(), home = dir();
  write(root, 'settings.json', reg('PreToolUse', 'log-read.mjs'));
  fs.mkdirSync(path.join(home, '.claude'), { recursive: true });
  fs.writeFileSync(path.join(home, '.claude', 'settings.json'), '{ nope');
  assert.ok(missingHooks(root, home).some((h) => h.file === 'log-read.mjs'));
});

test('the advice line carries the JSON to add', () => {
  const [line] = hookAdvice(LIVE_HOOKS.filter((h) => h.file === 'log-read.mjs'));
  const json = JSON.parse(line.slice(line.indexOf('{"hooks"')));
  assert.deepEqual(json, { hooks: { PostToolUse: [{ matcher: 'Read', hooks: [{ type: 'command', command: 'node harness/live/log-read.mjs' }] }] } });
});

test('a worktree has no settings: the main checkout\'s hooks count', () => {
  const main = fs.realpathSync(dir()), home = dir();
  const git = (cwd, ...args) => spawnSync('git', ['-c', 'commit.gpgsign=false', '-c', 'user.name=t', '-c', 'user.email=t@t', ...args], { cwd, encoding: 'utf8' });
  git(main, 'init', '-q');
  git(main, 'commit', '-q', '--allow-empty', '-m', 'x');
  const tree = path.join(fs.realpathSync(dir()), 'wt');
  assert.equal(git(main, 'worktree', 'add', '-q', tree).status, 0);
  write(main, 'settings.json', reg('PostToolUse', 'log-read.mjs'));
  assert.ok(!missingHooks(tree, home).some((h) => h.file === 'log-read.mjs'));
});

test('doctor prints the advice for the missing hooks and keeps its exit code; --quiet prints none', () => {
  const home = dir(), root = dir();
  for (const f of ['package.json', 'harness/dev/doctor.mjs', 'harness/lib/doctor-hint.mjs', 'harness/lib/hook-check.mjs', 'harness/lib/scratch.mjs', 'harness/lib/engine-locate.mjs']) {
    fs.mkdirSync(path.dirname(path.join(root, f)), { recursive: true });
    fs.copyFileSync(path.join(REPO, f), path.join(root, f));
  }
  const run = (...flags) => spawnSync(process.execPath, [path.join(root, 'harness/dev/doctor.mjs'), ...flags], { cwd: root, encoding: 'utf8', env: { ...process.env, HOME: home, USERPROFILE: home } });
  const loud = run();
  assert.match(loud.stdout, /advice: hook stage-say\.mjs is not registered/);
  assert.equal(loud.status, /required tool\(s\) missing/.test(loud.stdout) ? 1 : 0);
  assert.doesNotMatch(run('--quiet').stdout, /advice: hook/);
});

test('no-blanket-git is a live hook, and a Bash-only registration misses the Write and Edit guard', () => {
  const root = dir(), home = dir();
  assert.ok(LIVE_HOOKS.some((h) => h.file === 'no-blanket-git.mjs'));
  const group = (matcher) => ({ hooks: { PreToolUse: [{ matcher, hooks: [{ type: 'command', command: 'node harness/live/no-blanket-git.mjs' }] }] } });
  write(root, 'settings.json', group('Bash'));
  assert.ok(missingHooks(root, home).some((h) => h.file === 'no-blanket-git.mjs'));
  write(root, 'settings.json', group('Bash|Write|Edit|NotebookEdit'));
  assert.ok(!missingHooks(root, home).some((h) => h.file === 'no-blanket-git.mjs'));
});

test('.claude/skills is tracked, so a fresh clone finds /vawe-approve', () => {
  const r = spawnSync('git', ['check-ignore', '-q', '.claude/skills'], { cwd: REPO });
  assert.equal(r.status, 1);
  // Read from the index: a Windows checkout without symlinks writes the link as a text file.
  const [mode, blob] = spawnSync('git', ['ls-files', '-s', '.claude/skills'], { cwd: REPO, encoding: 'utf8' }).stdout.split(/\s/);
  assert.equal(mode, '120000');
  assert.equal(spawnSync('git', ['cat-file', 'blob', blob], { cwd: REPO, encoding: 'utf8' }).stdout, '../skills');
});
