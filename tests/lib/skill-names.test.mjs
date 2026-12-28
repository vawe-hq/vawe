import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { execFileSync } from 'node:child_process';

const NOT_SKILLS = new Set(['hq', 'dev', 'agent', 'site', 'skills', 'flow', 'engine', 'docs', 'demo', 'sting', 'mark']);

test('every skill a doc names is in skills/', () => {
  const docs = execFileSync('git', ['ls-files', '*.md', 'context7.json'], { encoding: 'utf8' }).split('\n')
    .filter((f) => f && fs.existsSync(f) && !/^(engine|films|scripts)\/|CHANGELOG/.test(f));
  const missing = docs.flatMap((f) => [...fs.readFileSync(f, 'utf8').matchAll(/\bvawe-([a-z]+(?:-[a-z]+)*)/g)]
    .filter(([, name]) => !NOT_SKILLS.has(name) && !fs.existsSync(`skills/vawe-${name}/SKILL.md`)).map(([word]) => `${f}: ${word}`));
  assert.deepEqual(missing, []);
});
