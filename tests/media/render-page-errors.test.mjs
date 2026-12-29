import test from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { renderPage } from '../../harness/media/render-page.mjs';
import { ExitError } from '../../harness/lib/exit-codes.mjs';
import { resolveFrame } from '../../harness/media/page-open.mjs';

test('renderPage rejects with an ExitError for a missing page and leaves the process alive', async () => {
  await assert.rejects(renderPage('/no/such/page.html', '/tmp/never.mp4'), (e) => e instanceof ExitError && /no such file/.test(e.message));
});

test('renderPage rejects --audio from a later second', async () => {
  await assert.rejects(renderPage(fileURLToPath(import.meta.url), '/tmp/never.mp4', { audio: true, from: 1 }), (e) => e instanceof ExitError && /--audio needs a render from 0/.test(e.message));
});

test('resolveFrame throws an ExitError for an unknown aspect', () => {
  assert.throws(() => resolveFrame('x.html', { aspect: 'wide' }), ExitError);
});
