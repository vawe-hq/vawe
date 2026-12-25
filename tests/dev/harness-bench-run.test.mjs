import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { agentPrompt, runOne } from '../../harness/dev/harness-bench.mjs';
import { fakeCli, withOnlyPath } from '../fixtures/fake-cli.mjs';

test('runOne starts an npm-installed claude, gives it the prompt on stdin and keeps its stream', async () => {
  const { dir, calls } = fakeCli('claude', 'console.log(JSON.stringify({ type: "result", num_turns: 4, film: process.env.VAWE_AGENT }));');
  const prompt = { id: 'p', request: 'a "sting" & more\nin 5 s.' };
  const r = await withOnlyPath(dir, () => runOne(prompt, { variant: 'base', model: 'haiku', root: dir }));
  const [{ argv, stdin }] = calls();
  assert.equal(stdin, agentPrompt(prompt, r.film));
  assert.ok(!argv.some((a) => a.includes('sting')));
  assert.deepEqual(argv.slice(-2), ['--model', 'haiku']);
  assert.equal(r.turns, 4);
  assert.match(fs.readFileSync(path.join(dir, 'out', `${r.film}.bench-stream.jsonl`), 'utf8'), new RegExp(r.film));
});

test('--dry-run still prints each prompt', () => {
  const r = spawnSync(process.execPath, ['harness/dev/harness-bench.mjs', '--dry-run', '--only', 'title-sting'], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /^claude -p "Make this film with vawe, in a film called bench-title-sting-/);
});
