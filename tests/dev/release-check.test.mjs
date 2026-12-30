import test from 'node:test';
import assert from 'node:assert/strict';
import { hasSecret, isBeta, newestTag, notesProblems, packageProblems, removedCommands, tagProblems, versionProblems } from '../../harness/lib/release-rules.mjs';
import { engineArchive, engineUrls } from '../../harness/lib/engine-install.mjs';

const verb = (name, ...flags) => ({ name, flags });

test('removedCommands names each command, flag and choice that is gone, and no new one', () => {
  const before = [verb('dev', { name: 'engine', choices: ['chrome', 'native'] }, { name: 'from' }), verb('shot'), { name: 'ship' }];
  const after = [verb('dev', { name: 'engine', choices: ['native'] }, { name: 'speed' }), { name: 'ship' }, verb('critique')];
  assert.deepEqual(removedCommands(before, after), ['vawe dev --engine chrome', 'vawe dev --from', 'vawe shot']);
});

test('a flag that now takes any text removed no choice', () => {
  assert.deepEqual(removedCommands([verb('dev', { name: 'engine', choices: ['a'] })], [verb('dev', { name: 'engine' })]), []);
});

test('a release that takes a command away needs a new first number', () => {
  const removed = ['vawe shot'];
  assert.match(versionProblems({ published: '2.0.1', next: '2.1.0', removed })[0], /must be 3\.0\.0:\n {4}vawe shot/);
  assert.deepEqual(versionProblems({ published: '2.0.1', next: '3.0.0', removed }), []);
  assert.deepEqual(versionProblems({ published: '2.0.1', next: '2.0.2', removed: [] }), []);
});

test('in the 0.x beta, a release that takes a command away needs a new second number', () => {
  const removed = ['vawe shot'];
  assert.match(versionProblems({ published: '0.1.4', next: '0.1.5', removed })[0], /must be 0\.2\.0:/);
  for (const next of ['0.2.0', '1.0.0']) assert.deepEqual(versionProblems({ published: '0.1.4', next, removed }), [], next);
  assert.deepEqual(versionProblems({ published: '0.1.4', next: '0.1.5', removed: [] }), []);
  assert.deepEqual(['0.1.0', '1.0.0', '10.0.0'].map(isBeta), [true, false, false]);
});

test('newestTag compares numbers and leaves out the tag of this release and tags of another shape', () => {
  assert.equal(newestTag(['v0.9.0', 'v0.10.0', 'v0.2.0', 'old-v9.0.0'], 'v0.11.0'), 'v0.10.0');
  assert.equal(newestTag(['v0.1.0'], 'v0.1.0'), null);
  assert.equal(newestTag([], 'v0.1.0'), null);
});

test('the version compares as numbers, and must be newer than the one on GitHub', () => {
  assert.deepEqual(versionProblems({ published: '2.9.0', next: '2.10.0', removed: [] }), []);
  for (const next of ['2.0.1', '2.0.0', '1.9.9']) assert.equal(versionProblems({ published: '2.0.1', next, removed: [] }).length, 1, next);
});

test('the tag must be new on GitHub and sit on the newest commit', () => {
  const facts = { tag: 'v3.0.0', head: 'a'.repeat(40), tagCommit: 'a'.repeat(40), remoteTags: ['v2.0.1'] };
  assert.deepEqual(tagProblems(facts), []);
  assert.deepEqual(tagProblems({ ...facts, tagCommit: null }), []);
  assert.match(tagProblems({ ...facts, tagCommit: 'b'.repeat(40) })[0], /is on bbbbbbbbb, but the newest commit is aaaaaaaaa/);
  assert.match(tagProblems({ ...facts, remoteTags: ['v3.0.0'] })[0], /on GitHub already/);
});

test('the package refuses private files, big files and a template with no page', () => {
  const file = (path, size = 10) => ({ path, size });
  const good = [file('bin/vawe'), file('films/examples/a/page.html'), file('templates/a/page.html'), file('core/keyboard.js')];
  assert.deepEqual(packageProblems({ files: good, size: 1e6, templates: ['a'] }), []);
  const bad = ['.env', 'harness/.env.local', 'x/server.pem', 'films/mine/page.html', 'engine/Cargo.toml', 'studio/node_modules/a.js'];
  assert.equal(packageProblems({ files: [...good, ...bad.map((p) => file(p))], size: 1e6, templates: ['a'] }).length, bad.length);
  assert.deepEqual(packageProblems({ files: [...good, file('core/a.mp4', 6e6)], size: 31e6, templates: ['a', 'b'] }),
    ['core/a.mp4 is 6.0 MB', 'templates/b/page.html is not in the package', 'the package is 31.0 MB, more than 30 MB']);
});

test('hasSecret finds a real key shape and leaves a placeholder alone', () => {
  assert.ok(hasSecret(`token = "ghp_${'a1'.repeat(18)}"`));
  assert.ok(hasSecret(`-----BEGIN OPENSSH ${'PRIVATE'} KEY-----`));
  assert.ok(!hasSecret('export ANTHROPIC_API_KEY=sk-ant-...'));
});

test('the notes exist, name the tag and count the templates right', () => {
  const facts = { file: 'docs/releases/v3.0.0.md', tag: 'v3.0.0', templates: 24 };
  assert.deepEqual(notesProblems({ ...facts, text: 'v3.0.0 has 24 templates' }), []);
  assert.deepEqual(notesProblems({ ...facts, text: null }), ['docs/releases/v3.0.0.md is not there']);
  assert.equal(notesProblems({ ...facts, text: 'v2.1.0 has 34 templates' }).length, 2);
});

test('the release is asked for the same file names that an install downloads', () => {
  const urls = engineUrls('3.0.0');
  assert.equal(urls.length, 4);
  assert.ok(urls.some((u) => u.endsWith(`/v3.0.0/${engineArchive('3.0.0', { platform: 'linux', arch: 'x64', musl: false })}`)));
});
