import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

test('no tracked file names a folder of one person’s machine', () => {
  const r = spawnSync('git', ['grep', '-nIE', '/(Users|home)/[a-z][a-z0-9_-]+/', '--', '.', ':!engine/vendor', ':!tests'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(r.status, 1, `write a repo path or ~ instead:\n${r.stdout.slice(0, 2000)}${r.stderr}`);
});
