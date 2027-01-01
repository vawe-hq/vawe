// The shipped templates keep to few cues, fresh files and a credit for each sound.
import test from 'node:test';
import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { MAX_CUES, cueCountProblem, cueFiles, cues, reuseProblems } from '../../harness/lib/template-sounds.mjs';

const ROOT = path.resolve(import.meta.dirname, '../../templates');
const ids = fs.readdirSync(ROOT).filter((d) => fs.existsSync(path.join(ROOT, d, 'template.json')));
const read = (id, file) => fs.readFileSync(path.join(ROOT, id, file), 'utf8');
const sfxOnDisk = (id) => {
  const dir = path.join(ROOT, id, 'assets/sfx');
  return fs.existsSync(dir) ? fs.readdirSync(dir).map((f) => `sfx/${f}`).sort() : [];
};
const sha = (id, name) => crypto.createHash('sha256').update(fs.readFileSync(path.join(ROOT, id, 'assets', name))).digest('hex');

const OVER_LIMIT = { 'transit-roadmap': 'a new version of this film replaces it: delete this line with that change' };

for (const id of ids) {
  test(`template ${id}: few sound cues, or a stated reason`, () => {
    const problem = cueCountProblem(read(id, 'page.html'));
    if (OVER_LIMIT[id]) assert.ok(problem, `${id} keeps to the limit: delete its line in OVER_LIMIT`);
    else assert.equal(problem, null);
  });

  test(`template ${id}: has a sound`, () => assert.ok(cues(read(id, 'page.html')).length > 0, 'a template is never silent: bin/vawe sound --index "<words>" finds a kit sound'));

  test(`template ${id}: each sound file is used and credited`, () => {
    const used = cueFiles(read(id, 'page.html'));
    assert.deepEqual(sfxOnDisk(id), used, 'assets/sfx/ holds exactly the files that the page plays');
    const credits = read(id, 'assets/CREDITS.md').split('\n');
    const bare = used.filter((f) => !credits.some((l) => l.includes(f) && /https?:\/\//.test(l) && /CC0|public domain/i.test(l)));
    assert.deepEqual(bare, [], 'each file needs a line in CREDITS.md with its author, source page and licence');
  });
}

test('no sound file plays in more than two templates', () => {
  const films = ids.map((id) => ({ id, sounds: sfxOnDisk(id).map((name) => ({ name, hash: sha(id, name) })) }));
  assert.deepEqual(reuseProblems(films), []);
});

const page = (n, meta = '') => `${meta}${'<audio src="assets/sfx/a.mp3" data-at="1"></audio>\n'.repeat(n)}`;

test('one cue over the limit fails, and a real reason clears it', () => {
  assert.equal(cueCountProblem(page(MAX_CUES)), null);
  assert.match(cueCountProblem(page(MAX_CUES + 1)), /7 sound cues, the limit is 6/);
  assert.match(cueCountProblem(page(MAX_CUES + 1, '<meta name="sound-cues" content="on purpose">')), /limit is 6/);
  assert.equal(cueCountProblem(page(20, '<meta name="sound-cues" content="each flap on the board clacks as it turns over">')), null);
});

test('a third film with the same bytes fails, also under another name', () => {
  const film = (id, name, hash) => ({ id, sounds: [{ name, hash }] });
  assert.deepEqual(reuseProblems([film('a', 'sfx/x.mp3', '1'), film('b', 'sfx/x.mp3', '1'), film('c', 'sfx/x.mp3', '2')]), []);
  assert.match(reuseProblems([film('a', 'sfx/x.mp3', '1'), film('b', 'sfx/x.mp3', '1'), film('c', 'sfx/y.mp3', '1')])[0], /plays in 3 films \(a, b, c\)/);
});
