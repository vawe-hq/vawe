import test from 'node:test';
import assert from 'node:assert/strict';
import { scoreFilm } from '../../harness/dev/anatomy-score.mjs';

const brief = (card, rows = '') => `# x\n\n## Pitch card\n\n${card}\n\n## Ideas\n\n| at | meaning | idea 1 | idea 2 | idea 3 | idea 4 | chosen | why |\n|---|---|---|---|---|---|---|---|\n${rows}\n`;
const FULL = '- message: Zero fees\n- hook: why?\n- turn: x until y\n- peak and end: 14 s';
const ROW = '| film | m | metaphor: a, 0.5 | reversal: b, 0.1 | collision: c, 0.1 | scale shift: d, 0.1 | 2 | because b |';

test('a full card, a message at the peak, a moving ending and a non-first pick score 4 of 4', () => {
  assert.deepEqual(scoreFilm(brief(FULL, ROW), []), { card: 4, peak: true, ending: true, ideas: true, total: 4 });
});

test('findings and an empty brief take points away, one part at a time', () => {
  const s = scoreFilm(brief('- message: [x]\n- hook: [y]\n- turn: [z]\n- peak and end: [w]'), [{ code: 'tail-static' }]);
  assert.deepEqual(s, { card: 0, peak: false, ending: false, ideas: false, total: 0 });
  assert.equal(scoreFilm(brief(FULL, ROW), [{ code: 'card-peak-message' }]).peak, false);
  assert.equal(scoreFilm(brief(FULL, ROW.replace('| 2 |', '| 1 |')), []).ideas, false);
});

test('a brief with no card section scores zero lines and no crash', () => {
  assert.equal(scoreFilm('# x\n', []).card, 0);
  assert.equal(scoreFilm(null, []).total, 1);
});
