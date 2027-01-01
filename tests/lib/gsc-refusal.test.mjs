import test from 'node:test';
import assert from 'node:assert/strict';
import { refusal } from '../../harness/lib/gsc.mjs';

const said = async (status, body) => (await refusal('GSC query', new Response(body, { status }))).message;

test('a refused call prints the reason that Google gives', async () => {
  assert.equal(await said(403, JSON.stringify({ error: { code: 403, message: 'Project #1 has been deleted.' } })), 'GSC query failed (403): Project #1 has been deleted.');
  assert.equal(await said(400, JSON.stringify({ error: 'invalid_grant', error_description: 'Invalid JWT Signature.' })), 'GSC query failed (400): Invalid JWT Signature.');
  assert.equal(await said(502, '<html>'), 'GSC query failed (502): no reason given');
});
