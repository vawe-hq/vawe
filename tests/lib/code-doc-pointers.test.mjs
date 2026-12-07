import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const DOC = /\b((?:guides|skills|taste|prompts|core|harness|quality)\/[\w./-]*\.md)\b/g;

test('every doc path a source file names exists, so a printed pointer never sends an agent to a missing file', () => {
  const files = execFileSync('git', ['ls-files', 'harness', 'core', 'bin', 'quality/gates', '.claude'], { cwd: root, encoding: 'utf8' })
    .split('\n').filter((f) => /\.(mjs|js|sh|json)$/.test(f) && !f.includes('.test.') && !f.includes('/fixtures/'));
  const missing = [];
  for (const f of files) {
    for (const [, doc] of fs.readFileSync(path.join(root, f), 'utf8').matchAll(DOC)) {
      if (!fs.existsSync(path.join(root, doc))) missing.push(`${f}: ${doc}`);
    }
  }
  assert.deepEqual([...new Set(missing)], []);
});
