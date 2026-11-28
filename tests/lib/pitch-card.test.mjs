import test from 'node:test';
import assert from 'node:assert/strict';
import { pitchCard, cardFindings, messageAtPeak } from '../../harness/lib/pitch-card.mjs';
import { planFindings } from '../../harness/lib/plan-findings.mjs';

const card = (m, h, t, p) => `# x: brief\n\n## Pitch card\n\nintro\n\n- message: ${m}\n- hook: ${h}\n- turn: ${t}\n- peak and end: ${p}\n\n## Other\n`;
const FILLED = card('Zero fees, ever', 'why is the price missing?', 'everyone expects a fee, until the bill is empty', 'the bill empties at 8 s, the last second holds the logo');
const PLACEHOLDER = card('[the one thing]', '[the question]', '[x until y]', '[the second]');
const sample = (t, text) => ({ t, lines: [{ text, box: [0, 0, 100, 40], block: text }] });
const probe = (samples) => ({ samples, step: 0.5, frameH: 1080 });

test('a brief with no Pitch card section has no card and no findings', () => {
  assert.equal(pitchCard('# x\n\n## Ideas\n'), null);
  assert.deepEqual(cardFindings('# x\n\n## Ideas\n'), []);
});

test('an unfilled card names every open line, a filled card names none', () => {
  assert.deepEqual(cardFindings(FILLED), []);
  const [f] = cardFindings(PLACEHOLDER);
  assert.equal(f.code, 'card-missing');
  assert.match(f.value, /message, hook, turn, peak and end/);
});

test('a message over six words is named, six words are fine', () => {
  assert.equal(cardFindings(card('one two three four five six', 'h', 't', 'p')).length, 0);
  assert.equal(cardFindings(card('one two three four five six seven', 'h', 't', 'p'))[0].code, 'card-message-long');
});

test('the message must be on screen around the spectacle: a shared word inside the window passes, none fails', () => {
  const on = probe([sample(7.5, 'Zero fees'), sample(8, 'Zero fees')]);
  const off = probe([sample(1, 'Zero fees'), sample(2, 'Zero fees'), sample(8, 'Other words')]);
  assert.equal(messageAtPeak(on, 'Zero fees, ever', 8), true);
  assert.equal(messageAtPeak(off, 'Zero fees, ever', 8), false);
  assert.equal(cardFindings(FILLED, { message: 'Zero fees, ever', spectacle: 8, probe: on }).length, 0);
  assert.equal(cardFindings(FILLED, { message: 'Zero fees, ever', spectacle: 8, probe: off })[0].code, 'card-peak-message');
});

test('with no probe, no message or no spectacle the peak check says nothing', () => {
  assert.equal(messageAtPeak(null, 'Zero fees', 8), null);
  assert.equal(messageAtPeak(probe([sample(8, 'x')]), '', 8), null);
  assert.equal(messageAtPeak(probe([sample(8, 'x')]), 'Zero fees', NaN), null);
  assert.deepEqual(cardFindings(FILLED, { message: 'Zero fees', spectacle: NaN, probe: null }), []);
});

test('a wordless film (declared no text) is not asked for the message at the peak, a film with words is', () => {
  const off = probe([sample(1, 'Other')]);
  const args = { message: 'Zero fees', spectacle: 8, probe: off };
  assert.equal(cardFindings(FILLED, args)[0].code, 'card-peak-message');
  assert.deepEqual(cardFindings(`${FILLED}\n- no text: the film has no words\n`, args), []);
});

test('plan findings carry the card findings; a brief with a filled card adds none', () => {
  const base = { duration: 10, probe: null, worlds: ['s1'] };
  assert.ok(planFindings({ ...base, brief: PLACEHOLDER }).some((f) => f.code === 'card-missing'));
  assert.ok(!planFindings({ ...base, brief: FILLED }).some((f) => f.code.startsWith('card-')));
});
