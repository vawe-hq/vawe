import test from 'node:test';
import assert from 'node:assert/strict';
import { runProviderPrompt } from '../../studio/ai-providers.mjs';
import { pidAlive } from '../../harness/lib/pid-alive.mjs';
import { fakeCli, withOnlyPath, until } from '../fixtures/fake-cli.mjs';

const ARGS = { claude: ['-p'], codex: ['exec', '-'], gemini: [] };

for (const [provider, argv] of Object.entries(ARGS)) {
  test(`runProviderPrompt starts an npm-installed ${provider} and gives it the prompt on stdin`, async () => {
    const { dir, calls } = fakeCli(provider, 'console.log("a reply");');
    const r = await withOnlyPath(dir, () => runProviderPrompt({ provider, prompt: 'make it "blue" & bold\nthen stop', context: 'the page\nis %PATH%', cwd: dir }));
    assert.deepEqual(r, { ok: true, provider, reply: 'a reply', error: null });
    assert.deepEqual(calls().map((c) => [c.argv, c.stdin]), [[argv, 'the page\nis %PATH%\n\nmake it "blue" & bold\nthen stop']]);
  });
}

test('runProviderPrompt says when the CLI is not on PATH', async () => {
  const { dir } = fakeCli('codex');
  const r = await withOnlyPath(dir, () => runProviderPrompt({ provider: 'gemini', prompt: 'hi', cwd: dir }));
  assert.equal(r.error, 'gemini CLI not found on PATH');
});

test('runProviderPrompt reports what a failing CLI wrote', async () => {
  const { dir } = fakeCli('codex', 'console.error("please log in"); process.exitCode = 1;');
  const r = await withOnlyPath(dir, () => runProviderPrompt({ provider: 'codex', prompt: 'hi', cwd: dir }));
  assert.equal(r.ok, false);
  assert.equal(r.error, 'please log in');
});

test('runProviderPrompt ends the CLI itself at its timeout', async () => {
  const { dir, calls } = fakeCli('claude', 'setTimeout(() => {}, 60000);');
  const r = await withOnlyPath(dir, () => runProviderPrompt({ provider: 'claude', prompt: 'hi', cwd: dir, timeoutMs: 3000 }));
  assert.match(r.error, /timed out after 3000ms/);
  assert.ok(await until(() => calls().length && !pidAlive(calls()[0].pid)), 'the CLI runs on');
});
