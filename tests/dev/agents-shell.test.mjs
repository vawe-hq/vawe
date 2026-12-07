import test from 'node:test';
import assert from 'node:assert/strict';
import { hintFor } from '../../harness/live/verb-hint.mjs';

test('an in-place edit gets the advice to edit with the Edit tool', () => {
  assert.match(hintFor("sed -i '' 's/a/b/' AGENTS.md")?.say ?? '', /Edit tool/);
});
