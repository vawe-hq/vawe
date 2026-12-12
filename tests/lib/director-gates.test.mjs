import test from 'node:test';
import assert from 'node:assert/strict';
import { seamTimes, modeOf, FRAME } from '../../harness/cli/frame.mjs';
import { collidingCues, mickeyMouseWarning, balanceLines } from '../../harness/lib/cue-balance.mjs';
import { posterSeconds, storyboardOf } from '../../harness/lib/storyboard.mjs';

test('seamTimes produces 5 evenly spaced non-negative timestamps around a cut', () => {
  assert.equal(seamTimes(10.6), '10.2,10.4,10.6,10.8,11');
  assert.equal(seamTimes(10.6, 1.2), '10,10.3,10.6,10.9,11.2');
  assert.equal(seamTimes(0.2, 0.8), '0,0.2,0.4,0.6');
  assert.throws(() => seamTimes(-1), /--seam/);
});

test('frame verb recognises --seam mode and builds a 5-column labelled sheet step', () => {
  assert.equal(modeOf({ seam: '10.6' }), 'seam');
  const steps = FRAME.build({ seam: '10.6' }, ['films/examples/colour-sting/page.html']);
  assert.equal(steps.length, 1);
  assert.equal(steps[0].script, 'harness/media/sheet.mjs');
  assert.ok(steps[0].args.includes('10.2,10.4,10.6,10.8,11'));
  assert.ok(steps[0].args.includes('--labels'));
  assert.ok(steps[0].args.includes('--cols'));
});

test('collidingCues flags accidental same-frame SFX collisions but allows riser into impact', () => {
  const hit = collidingCues([
    { name: 'whoosh.mp3', at: 4.0, peakDb: -6 },
    { name: 'slide.mp3', at: 4.04, peakDb: -6 },
  ]);
  assert.equal(hit.length, 1);
  const riserPair = collidingCues([
    { name: 'riser.mp3', at: 17.15, peakDb: -6 },
    { name: 'deep-impact.mp3', at: 17.2, peakDb: -6 },
  ]);
  assert.equal(riserPair.length, 0);
  const lines = balanceLines([
    { name: 'whoosh.mp3', at: 4.0, peakDb: -6, gain: -6, gainSet: false, defaultGain: 0 },
    { name: 'slide.mp3', at: 4.03, peakDb: -6, gain: -6, gainSet: false, defaultGain: 0 },
  ]);
  assert.ok(lines.some((l) => /collide/.test(l)));
});

test('mickeyMouseWarning nudges toward intentional silence when every cut is scored', () => {
  const cuts = [4, 8, 12, 16, 20];
  const allScored = cuts.map((at, i) => ({ name: `w${i}.mp3`, at, peakDb: -6 }));
  assert.ok(mickeyMouseWarning(allScored, cuts));
  const selective = [cuts[0], cuts[2], cuts[4]].map((at, i) => ({ name: `w${i}.mp3`, at, peakDb: -6 }));
  assert.equal(mickeyMouseWarning(selective, cuts), null);
});

test('posterSeconds and storyboardOf always include opening and closing poster frames', () => {
  assert.deepEqual(posterSeconds(28), { open: 0, close: 27.9 });
  assert.deepEqual(posterSeconds(0.05), { open: 0, close: 0 });
  const board = storyboardOf({
    film: 'demo',
    read: {
      duration: 10,
      spans: [{ id: 's1', start: 0, end: 5 }, { id: 's2', start: 5, end: 10 }],
      specs: [],
      anims: [],
    },
  });
  assert.equal(board.posters.length, 2);
  assert.equal(board.posters[0].at, 0);
  assert.equal(board.posters[1].at, 9.9);
});
