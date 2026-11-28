// A page edit is one row of the table at the top of the page script: setRow changes that number and nothing else.
import test from 'node:test';
import assert from 'node:assert/strict';
import { setRow } from '../../harness/lib/set-row.mjs';
import { starterPage, starterFace } from '../../harness/cli/new.mjs';
import { STARTERS } from '../../harness/cli/route.mjs';
import fs from 'node:fs';
import path from 'node:path';

const pages = Object.keys(STARTERS).map((type) => [type, starterPage({ type, length: type === 'sting' ? 5 : 30, title: 'Acme', face: starterFace('zz-rows') })]);
pages.push(['edit', fs.readFileSync(path.join(import.meta.dirname, '../../harness/cli/starters/edit.html'), 'utf8')]);
const table = (html) => html.split(/^const \w+ = \{$/m)[1].split(/^\};/m)[0].split('\n').filter((l) => /^\s+\w+:/.test(l));
const changed = (a, b) => a.split('\n').flatMap((line, i) => (line === b.split('\n')[i] ? [] : [i]));

for (const [type, page] of pages) {
  test(`${type}: every row of the table is a plain number with a label and a unique key`, () => {
    const rows = table(page);
    assert.ok(rows.length >= 8, `${rows.length} rows`);
    for (const row of rows) assert.match(row, /^\s+\w+:\s+-?\d+(\.\d+)?,\s+\/\/ \S/, row);
    const keys = rows.map((r) => r.trim().split(':')[0]);
    assert.equal(new Set(keys).size, keys.length);
  });

  test(`${type}: setRow on each row changes that line and no other`, () => {
    for (const row of table(page)) {
      const key = row.trim().split(':')[0];
      const next = setRow(page, key, 7.25);
      const lines = changed(page, next);
      assert.equal(lines.length, 1, key);
      assert.match(next.split('\n')[lines[0]], new RegExp(`^\\s+${key}:\\s+7\\.25,\\s+// `));
      assert.equal(next.split('\n').length, page.split('\n').length);
    }
  });

  test(`${type}: setRow to the same value gives the same page`, () => {
    const row = table(page)[0];
    const key = row.trim().split(':')[0];
    const value = Number(row.match(/:\s+(-?[\d.]+),/)[1]);
    assert.equal(setRow(page, key, value), page);
  });
}

test('setRow throws on a missing key, a bad value, a key outside the table and a page with no table', () => {
  const [, page] = pages[0];
  assert.throws(() => setRow(page, 'noSuchRow', 1), /no number row/);
  assert.throws(() => setRow(page, 'beat', 1), /no number row/);
  for (const bad of [NaN, Infinity, -Infinity, '1', null, undefined]) assert.throws(() => setRow(page, 'reveal', bad), /finite number/);
  assert.throws(() => setRow('<p>none</p>', 'reveal', 1), /no table/);
  assert.throws(() => setRow(page, 'reveal) x', 1), /bad key/);
});

test('setRow edits only the first table and takes a negative or a whole number', () => {
  const html = 'const A = {\n  x: 1, // one\n  y: -2, // two\n};\nconst B = {\n  x: 9, // nine\n};\n';
  assert.equal(setRow(html, 'x', 0), html.replace('x: 1,', 'x: 0,'));
  assert.equal(setRow(html, 'y', -0.5), html.replace('y: -2,', 'y: -0.5,'));
  assert.throws(() => setRow('const A = {\n  x: 1 + 2, // sum\n};\n', 'x', 3), /no number row/);
});
