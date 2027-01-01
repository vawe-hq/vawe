// A shipped template records why it looks as it does: a concept, what it refuses, three references and a line per skill rung.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { directionGaps } from '../../harness/lib/design-record.mjs';
import { missingRungs } from '../../harness/live/stage-say.mjs';
import { STARTER_FACES } from '../../harness/cli/new.mjs';

const REPO = path.resolve(import.meta.dirname, '../..');
const TEMPLATES = path.join(REPO, 'templates');
const ids = fs.readdirSync(TEMPLATES).filter((d) => fs.existsSync(path.join(TEMPLATES, d, 'template.json')));

// Made before the record was asked for. Never add a name here, and never write a record after the fact: delete the line when the film is redesigned.
const NO_RECORD = new Set(JSON.parse(fs.readFileSync(path.join(import.meta.dirname, 'design-record-exceptions.json'), 'utf8')));
const NO_RECORD_MAX = 38;

const FULL = 'Concept: every note is a real frame and a playhead cuts them.\nRules out: cards, glow and icons.\n\n## References\n\n- refs/a.png: one flat field\n- refs/b.webp: one short line\n- refs/c.mp4: a tight grotesque\n\n## Tokens\n';

test('a full direction has no gaps, and each missing part is named', () => {
  assert.deepEqual(directionGaps(FULL), []);
  assert.match(directionGaps(FULL.replace(/^Concept.*\n/, '')).join(), /^"Concept:/);
  assert.match(directionGaps(FULL.replace(/^Rules.*$/m, '')).join(), /^"Rules out:/);
  assert.match(directionGaps(FULL.replace('- refs/c.mp4: a tight grotesque\n', '')).join(), /it has 2$/);
  assert.equal(directionGaps('').length, 3);
});

test('an unfilled placeholder is a gap, and "It rules out" counts', () => {
  assert.match(directionGaps(FULL.replace(/^Concept.*$/m, 'Concept: [one sentence about the film]')).join(), /Concept/);
  assert.deepEqual(directionGaps(FULL.replace('Rules out', 'It rules out')), []);
});

test('a frame path outside References does not count as a reference', () => {
  assert.match(directionGaps(`${FULL.replace('- refs/c.mp4: a tight grotesque\n', '')}- refs/d.png: a token\n`).join(), /it has 2$/);
});

for (const id of ids) {
  test(`template ${id}: has a design record, or is a known old film`, () => {
    const file = path.join(TEMPLATES, id, 'DESIGN.md');
    if (NO_RECORD.has(id)) {
      assert.ok(!fs.existsSync(file), `${id} has a DESIGN.md: delete its line in design-record-exceptions.json`);
      return;
    }
    assert.ok(fs.existsSync(file), `templates/${id}/DESIGN.md is missing: a concept, what it rules out, 3 references and one line per skill rung`);
    const design = fs.readFileSync(file, 'utf8');
    assert.deepEqual(directionGaps(design), []);
    assert.deepEqual(missingRungs(design), []);
  });
}

test('the list of old films only gets shorter', () => {
  assert.ok(NO_RECORD.size <= NO_RECORD_MAX);
  assert.deepEqual([...NO_RECORD].filter((id) => !ids.includes(id)), []);
});

test('a starter never opens on a face that the typeface rule refuses as a default', () => {
  const rule = fs.readFileSync(path.join(REPO, 'taste/rules/typeface-default.md'), 'utf8').match(/^range: (.*)$/m)[1];
  const refused = rule.split(/[:,.]/).map((s) => s.trim());
  assert.deepEqual(STARTER_FACES.map(([, family]) => family).filter((f) => refused.includes(f)), []);
});
