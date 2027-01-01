import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { killTree } from '../../harness/lib/kill-tree.mjs';
import { pidAlive } from '../../harness/lib/pid-alive.mjs';

const gone = async (pid) => { for (let i = 0; i < 50 && pidAlive(pid); i++) await new Promise((r) => setTimeout(r, 100)); return !pidAlive(pid); };

test('killTree ends a detached process and the child it started, and is false for a pid that is gone', async () => {
  const nap = 'setTimeout(() => {}, 60000)';
  const parent = spawn(process.execPath, ['-e', `const c = require('child_process').spawn(process.execPath, ['-e', ${JSON.stringify(nap)}], { stdio: 'ignore' }); console.log(c.pid); ${nap}`], { detached: true, stdio: ['ignore', 'pipe', 'ignore'] });
  const child = Number(await new Promise((r) => parent.stdout.once('data', r)));
  assert.ok(pidAlive(child));
  assert.equal(killTree(parent.pid), true);
  assert.ok(await gone(parent.pid), 'the process runs on');
  assert.ok(await gone(child), 'its child runs on');
  assert.equal(killTree(parent.pid), false);
});
