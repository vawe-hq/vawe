// tests/lib/release-version.test.mjs: one version for the CLI and the engine, and no engine source in the npm package.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

test('engine/Cargo.toml and Cargo.lock hold the version of package.json', () => {
  const run = spawnSync(process.execPath, ['engine/packaging/version.mjs', '--check'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
});

test('the npm package holds no file of engine/', () => {
  const { files } = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  assert.deepEqual(files.filter((f) => f.startsWith('engine')), []);
});
