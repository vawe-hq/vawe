import test from 'node:test';
import assert from 'node:assert/strict';
import { runFreshSession } from '../../harness/lib/fresh-session.mjs';
import { fakeCli, withOnlyPath } from '../fixtures/fake-cli.mjs';

test('a session past its timeout fails with one line naming the env var', async () => {
  const { dir } = fakeCli('claude', 'setTimeout(() => {}, 30000);');
  await withOnlyPath(dir, () => assert.throws(() => runFreshSession({ prompt: 'x', dirs: [dir], cwd: dir, timeoutS: 1, timeoutVar: 'VAWE_CRITIC_TIMEOUT', name: 'critic' }),
    /the critic session ran past 1 s and was stopped: raise it with VAWE_CRITIC_TIMEOUT=<seconds>/));
});
