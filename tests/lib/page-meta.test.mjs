// tests/lib/page-meta.test.mjs: a <meta name> reads from any tag of the head, in any attribute order, and blank content is absent.
//   node --test tests/lib/page-meta.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { metaOf } from '../../harness/lib/page-meta.mjs';
import { metaReader } from '../../harness/lib/variety.mjs';
import { parseBlankRanges } from '../../harness/media/frame-problems.mjs';

test('metaOf: blank or empty content is absent, and a later tag with the same name is read', () => {
  assert.equal(metaOf('<meta name="message" content="">', 'message'), null);
  assert.equal(metaOf('<meta name="message" content="   ">', 'message'), null);
  assert.equal(metaOf('<meta name="message">', 'message'), null);
  assert.equal(metaOf('<meta name="message" content=""><meta name="message" content="zero fees">', 'message'), 'zero fees');
});

test('metaOf: a tag after other metas, with content before name, is found', () => {
  const head = '<meta charset="utf-8"><meta name="duration" content="3"><meta content="zero fees" name="message">';
  assert.equal(metaOf(head, 'message'), 'zero fees');
  assert.equal(metaOf(head, 'duration'), '3');
  assert.equal(metaOf(head, 'spectacle'), null);
});

test('parseBlankRanges: a blank meta listed after another meta, or with a blank tag before it, is read', () => {
  assert.deepEqual(parseBlankRanges('<meta name="duration" content="3"><meta content="1-2" name="blank">'), [[1, 2]]);
  assert.deepEqual(parseBlankRanges('<meta name="blank" content=""><meta name="blank" content="0.5-1">'), [[0.5, 1]]);
});

test('metaReader: the signature meta is read when it is not the first tag or has other attributes between', () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'meta-reader-'));
  try {
    fs.mkdirSync(path.join(root, 'films', 'a'), { recursive: true });
    fs.writeFileSync(path.join(root, 'films', 'a', 'page.html'), '<meta name="duration" content="3"><meta data-x="1" name="signature" content="s1">');
    assert.equal(metaReader(root)('a'), 's1');
    fs.mkdirSync(path.join(root, 'films', 'b'), { recursive: true });
    fs.writeFileSync(path.join(root, 'films', 'b', 'page.html'), '<meta name="signature" content="">');
    assert.equal(metaReader(root)('b'), null);
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
});
