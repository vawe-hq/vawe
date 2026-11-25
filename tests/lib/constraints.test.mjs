import test from 'node:test';
import assert from 'node:assert/strict';
import { CARDS, drawConstraints } from '../../harness/lib/constraints.mjs';

test('the same request draws the same cards, in the same order', () => {
  assert.deepEqual(drawConstraints('a launch film for a fee-free card'), drawConstraints('a launch film for a fee-free card'));
});

test('case and outer spaces in the request do not change the draw', () => {
  assert.deepEqual(drawConstraints('  Zero Fees  '), drawConstraints('zero fees'));
});

test('a draw gives two distinct cards from two different groups', () => {
  for (const request of ['a', 'b', 'c', 'zero fees', 'a story about tides', '', undefined]) {
    const cards = drawConstraints(request);
    assert.equal(cards.length, 2, `request ${JSON.stringify(request)}`);
    assert.notEqual(cards[0].id, cards[1].id);
    assert.notEqual(cards[0].group, cards[1].group);
  }
});

test('different requests do not all draw the same pair', () => {
  const pairs = new Set(Array.from({ length: 40 }, (_, i) => drawConstraints(`request ${i}`).map((c) => c.id).join('+')));
  assert.ok(pairs.size >= 10, `${pairs.size} different pairs in 40 requests`);
});

test('every card has a unique id and a one-line text with no em dash', () => {
  assert.equal(new Set(CARDS.map((c) => c.id)).size, CARDS.length);
  for (const c of CARDS) {
    assert.ok(c.text && !c.text.includes('\n') && !c.text.includes(String.fromCharCode(8212)), c.id);
  }
});
