import test from 'node:test';
import assert from 'node:assert/strict';
import { silentProblem } from '../../harness/lib/silent-film.mjs';

const page = (why) => ({ allow: ['silent-film'], _why: { 'silent-film': why } });

test('a film with no sound is a problem, and the line says how to add one', () => {
  for (const specs of [undefined, null, []]) assert.match(silentProblem({ specs, authoring: {} }), /no sound[\s\S]*bin\/vawe sound --index/);
});

test('one sound clears it', () => assert.equal(silentProblem({ specs: [{ at: 0 }], authoring: {} }), null));

test('a waiver needs a real reason', () => {
  assert.match(silentProblem({ specs: [], authoring: page('on purpose') }), /no sound/);
  assert.equal(silentProblem({ specs: [], authoring: page('from 0 s to 4 s this is a loop behind page text, and the player there is always muted') }), null);
});

test('a brief that declares a silent film clears it', () => {
  assert.equal(silentProblem({ specs: [], authoring: {}, brief: '## Facts\n\n- Board: no cuts; sound none.\n' }), null);
});
