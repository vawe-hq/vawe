import test from 'node:test';
import assert from 'node:assert/strict';
import { sizeFindings, SIZE_LIMIT, SIZE_STEP } from '../../harness/lib/file-size.mjs';
import { sameArms } from '../../quality/gates/dead-branch.mjs';

test('a file over the size limit gets one more finding at each started step', () => {
  const count = (lines) => sizeFindings('a.rs', lines).length;
  assert.equal(count(SIZE_LIMIT), 0);
  assert.equal(count(SIZE_LIMIT + 1), 1);
  assert.equal(count(SIZE_LIMIT + SIZE_STEP), 1);
  assert.equal(count(SIZE_LIMIT + SIZE_STEP + 1), 2);
});

test('a ternary with two equal arms is found', () => {
  assert.deepEqual(sameArms('const c = i === last ? T.green : T.green;'), ['T.green']);
});

test('optional chains, ?? and regex quantifiers are not ternaries', () => {
  for (const line of [
    "const hashOf = (entry) => (typeof entry === 'string' ? entry : entry?.hash);",
    "const el = node?.nodeType === 1 ? node : node?.parentElement;",
    'const n = a ?? 0;',
    String.raw`const re = /transition(-property)?\s*:\s*(?!none)/;`,
    '// return a ? b : b',
    'const x = ok ? a : b;',
  ]) assert.deepEqual(sameArms(line), [], line);
});
