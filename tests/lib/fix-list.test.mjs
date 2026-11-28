// harness/lib/fix-list.mjs: which findings a fix pass closed, which stayed, which are new.
import test from 'node:test';
import assert from 'node:assert/strict';
import { findingsOf, diffCritiques } from '../../harness/lib/fix-list.mjs';

const first = findingsOf(`# c1
- [9.0 s, strip] The dome shows as an amber dot through the quiet. fix: x
- [12.75 s] The wordmark cuts across the lower edge of the ring while the cluster lifts. fix: y
- [7.5 s] Small text is under the cap height floor. fix: z
not a finding line`);
const second = findingsOf(`# c2
- [12.8 s] The wordmark cuts across the ring edge while the cluster is still lifting. fix: y
- [3.0 s] A new problem about the hook question touching the frame edge. fix: q`);

test('only bullet lines with a time tag are findings', () => assert.equal(first.length, 3));

test('a finding with a near time and shared words is still open; the rest are closed or new', () => {
  const d = diffCritiques(first, second);
  assert.equal(d.open.length, 1);
  assert.equal(d.fresh.length, 1);
  assert.equal(d.closed.length, 2);
});

test('the same words far apart in time are not the same finding', () => {
  const far = findingsOf('- [20.0 s] The wordmark cuts across the lower edge of the ring while the cluster lifts. fix: y');
  assert.equal(diffCritiques(first, far).open.length, 0);
});

test('verdict lines of a critic that re-checks the old list decide closed and open', () => {
  const verdicts = findingsOf(`- [9.0 s] FIXED: no dome shows before 9 s.
- [4.7 s] NOT FIXED: the sticker is still a hairline.
- [3.0 s] A truly new problem with the hook question.`);
  const d = diffCritiques(first, verdicts);
  assert.equal(d.closed.length, 1);
  assert.equal(d.open.length, 1);
  assert.equal(d.fresh.length, 1);
});
