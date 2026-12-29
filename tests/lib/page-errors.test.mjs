import test from 'node:test';
import assert from 'node:assert/strict';
import { pageProblemLines, stopOnPageProblems } from '../../harness/lib/page-errors.mjs';

const pageWith = (...problems) => ({ errors: async () => ({ problems }) });

test('each problem of the page is one line that names the page', async () => {
  const page = pageWith('films/a/lib/x.js: boom', 'films/a/missing.js: no such file');
  assert.deepEqual(await pageProblemLines(page, 'films/a/page.html'), ['films/a/page.html: films/a/lib/x.js: boom', 'films/a/page.html: films/a/missing.js: no such file']);
});

test('a tool stops on a page with problems and goes on with a clean one', async () => {
  await assert.rejects(stopOnPageProblems(pageWith('boom', 'bang'), 'p.html'), { message: 'p.html: boom\np.html: bang' });
  await stopOnPageProblems(pageWith(), 'p.html');
});
