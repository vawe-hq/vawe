import test from 'node:test';
import assert from 'node:assert/strict';
import { parseRows, rankRows, kindPhrases, tableLines, searchArgs } from '../../harness/lib/ref-find.mjs';

const LINES = [
  'aaa|12|500|Kinetic promo|Studio A',
  'bbb|30|NA|Type sting|Studio B',
  'ccc|90|9000|Long film|Studio C',
  'ddd|NA|100|Live stream|Studio D',
  'eee|20|2000|Pipe | in title|Studio E',
  'fff|15|800|After Effects tutorial how to|Studio F',
  'bad line',
].join('\n');

test('parseRows reads id, seconds, views, title and channel; NA becomes null; bad lines are skipped', () => {
  const rows = parseRows(LINES);
  assert.equal(rows.length, 6);
  assert.deepEqual(rows[1], { id: 'bbb', seconds: 30, views: null, title: 'Type sting', channel: 'Studio B' });
  assert.equal(rows[3].seconds, null);
  assert.equal(rows[4].title, 'Pipe | in title');
});

test('rankRows drops long, no-duration, known and junk rows and ranks by views with NA last', () => {
  const ids = rankRows(parseRows(LINES), { maxS: 45, knownIds: ['aaa'] }).map((r) => r.id);
  assert.deepEqual(ids, ['eee', 'bbb']);
  assert.deepEqual(rankRows(parseRows(LINES)).map((r) => r.id), ['eee', 'aaa', 'bbb']);
  assert.deepEqual(rankRows(parseRows(LINES), { maxS: 100 }).map((r) => r.id), ['ccc', 'eee', 'aaa', 'bbb']);
});

test('rankRows dedupes an id found by two phrases', () => {
  const rows = parseRows('aaa|10|5|One|X\naaa|10|5|One|X');
  assert.equal(rankRows(rows).length, 1);
});

test('kindPhrases caps at 3 unless all, and an unknown kind throws with the valid ones', () => {
  const bank = { a: ['1', '2', '3', '4'], b: ['x'] };
  assert.deepEqual(kindPhrases('a', { bank }), ['1', '2', '3']);
  assert.deepEqual(kindPhrases('a', { bank, all: true }), ['1', '2', '3', '4']);
  assert.throws(() => kindPhrases('zzz', { bank }), /unknown kind "zzz": use one of a, b/);
});

test('the shipped bank has 4 to 6 phrases for every kind', () => {
  for (const kind of ['saas-launch', 'logo-sting', 'dashboard', '3d-device-mockup']) {
    const n = kindPhrases(kind, { all: true }).length;
    assert.ok(n >= 4 && n <= 6, `${kind} has ${n}`);
  }
});

test('tableLines numbers rows and ends with the add line for the top row', () => {
  const lines = tableLines(rankRows(parseRows(LINES)));
  assert.match(lines[0], /^ 1\. eee/);
  assert.equal(lines.at(-1), 'next: bin/vawe refs add https://www.youtube.com/watch?v=eee');
  assert.match(tableLines([])[0], /no rows left/);
  assert.equal(searchArgs('a b', 8)[0], 'ytsearch8:a b');
});
