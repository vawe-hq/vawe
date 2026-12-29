// tests/lib/readme-quickstart.test.mjs: the first commands a new user copies write the page that the next command reads.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function quickstart(file) {
  const text = fs.readFileSync(path.join(ROOT, file), 'utf8');
  const block = /```bash\n(npm install github:vawe-hq\/vawe\n[\s\S]*?)```/.exec(text)[1];
  return block.split('\n').filter((line) => line.startsWith('npx vawe ')).map((line) => line.split(' ').slice(2));
}

for (const file of ['README.md', 'README.zh-CN.md', 'README.ja.md']) {
  test(`${file}: the new command writes the page that dev renders`, () => {
    const work = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-quickstart-'));
    const [create, draft] = quickstart(file);
    assert.equal(create[0], 'new');
    assert.equal(draft[0], 'dev');
    const run = spawnSync(process.execPath, [path.join(ROOT, 'bin/vawe'), ...create], { cwd: work, env: { ...process.env, VAWE_WORK: work }, encoding: 'utf8' });
    assert.equal(run.status, 0, run.stderr);
    assert.ok(fs.existsSync(path.join(work, draft[1])), `${draft[1]} is not there after: vawe ${create.join(' ')}`);
  });
}
