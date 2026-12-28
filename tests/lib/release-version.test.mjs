// tests/lib/release-version.test.mjs: one version for the CLI, the engine and the MCP registry entry, and no engine source in the npm package.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

test('every file with the version holds the one of package.json', () => {
  const run = spawnSync(process.execPath, ['engine/packaging/version.mjs', '--check'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(run.status, 0, run.stderr);
});

test('server.json names the package that package.json claims, in at most 100 characters', () => {
  const read = (name) => JSON.parse(fs.readFileSync(path.join(ROOT, name), 'utf8'));
  assert.equal(read('package.json').mcpName, read('server.json').name);
  assert.ok(read('server.json').description.length <= 100);
});

test('the npm package holds no file of engine/', () => {
  const { files } = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  assert.deepEqual(files.filter((f) => f.startsWith('engine')), []);
});
