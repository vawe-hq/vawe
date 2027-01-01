import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { requireClaude, runFreshSession } from '../../harness/lib/fresh-session.mjs';
import { fakeCli, withOnlyPath } from '../fixtures/fake-cli.mjs';

const REPLY = 'process.stdout.write(JSON.stringify({ result: "PASS", total_cost_usd: 0.5 }));';

test('requireClaude accepts a claude installed with npm, and exits 2 when there is none', async () => {
  await withOnlyPath(fakeCli('claude').dir, () => requireClaude());
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-no-cli-'));
  await withOnlyPath(empty, () => assert.throws(() => requireClaude(), { exitCode: 2, message: /not installed/ }));
});

test('runFreshSession gives an npm claude its prompt on stdin, and the settings and folders whole', async () => {
  const { dir, calls } = fakeCli('claude', REPLY);
  const work = path.join(dir, 'a b & c');
  fs.mkdirSync(work);
  const prompt = 'Judge this.\n"quoted" & %PATH%';
  const got = await withOnlyPath(dir, () => runFreshSession({ prompt, dirs: [work, dir], cwd: work, timeoutS: 60, model: 'haiku' }));
  assert.deepEqual(got, { text: 'PASS', costUsd: 0.5 });
  const [{ argv, stdin }] = calls();
  assert.equal(stdin, prompt);
  assert.equal(argv[argv.indexOf('--settings') + 1], '{"disableAllHooks":true}');
  assert.deepEqual(argv.slice(-3), ['--add-dir', work, dir]);
});
