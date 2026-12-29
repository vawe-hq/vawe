import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const DIR = path.resolve(import.meta.dirname, '../../prompts/types');
const GROUPS = ['marks', 'words', 'sell', 'teach', 'screens', 'data', 'places'];
const LINES = ['Also', 'Scale', 'Use when', 'Not when', 'Length', 'Beats', 'Build', 'Rules', 'Avoid', 'See'];
const read = (name) => fs.readFileSync(path.join(DIR, `${name}.md`), 'utf8');
const anchor = (title) => title.toLowerCase().replaceAll(' ', '-');

const entries = GROUPS.flatMap((group) => read(group).split(/^### /m).slice(1).map((text) => {
  const [title, ...body] = text.trimEnd().split('\n');
  return { group, title, body };
}));

test('each type has every line of an entry, filled, in the same order', () => {
  for (const { group, title, body } of entries) {
    const labels = body.filter(Boolean).map((l) => l.match(/^- ([^:]+): \S/)?.[1] ?? l);
    assert.deepEqual(labels, LINES, `${group}.md, ${title}`);
  }
});

test('the index has one row for each type, and no row without a type', () => {
  const rows = [...read('README').matchAll(/^\| \[([^\]]+)\]\((\w+)\.md#([\w-]+)\) \|/gm)].map(([, title, group, id]) => `${group}/${title}/${id}`);
  assert.deepEqual(rows, entries.map((e) => `${e.group}/${e.title}/${anchor(e.title)}`));
  assert.ok(read('README').includes(`"${entries.length} types of motion graphics`), 'the count in the front matter');
});

test('each link to a file of the repo opens, and each anchor names a type', () => {
  const missing = [];
  for (const file of fs.readdirSync(DIR)) {
    for (const [, target] of fs.readFileSync(path.join(DIR, file), 'utf8').matchAll(/\]\((?!https?:)([^)]+)\)/g)) {
      const [rel, id] = target.split('#');
      const full = path.join(DIR, rel);
      if (!fs.existsSync(full)) missing.push(`${file}: ${target}`);
      else if (id && !entries.some((e) => `${e.group}.md` === rel && anchor(e.title) === id)) missing.push(`${file}: ${target}`);
    }
  }
  assert.deepEqual(missing, []);
});
