// harness/lib/web-assets.mjs: licence filter, file names, manifest merge, credits and the page audit.
import test from 'node:test';
import assert from 'node:assert/strict';
import { searchUrl, hitOf, hitsOf, safeUrl, fileName, manifestRow, mergeManifest, creditsMarkdown, auditPage } from '../../harness/lib/web-assets.mjs';

const hit = (over = {}) => hitOf({ id: 'abcdef123456', title: 'Coffee Beans!', creator: 'Ann', license: 'cc0', url: 'https://x.test/a.jpg', foreign_landing_url: 'https://x.test/p', ...over });

test('search asks only for licences a film may carry', () => {
  const q = new URL(searchUrl('image', 'coffee foam')).searchParams;
  assert.equal(q.get('license'), 'cc0,pdm,by');
  assert.equal(q.get('q'), 'coffee foam');
  assert.throws(() => searchUrl('video', 'x'), /image or audio/);
});

test('a hit with a licence outside the list, or no file, is dropped', () => {
  assert.equal(hit({ license: 'by-nc' }), null);
  assert.equal(hit({ license: 'by-sa' }), null);
  assert.equal(hit({ url: '' }), null);
  assert.equal(hitsOf({ results: [{ license: 'by-nd', url: 'u' }] }).length, 0);
});

test('only https downloads', () => {
  assert.throws(() => safeUrl('http://x.test/a.jpg'), /refusing/);
  assert.equal(safeUrl('https://x.test/a.jpg').host, 'x.test');
});

test('file name is a slug with the id start and the type extension', () => {
  assert.equal(fileName(hit(), 'image/webp'), 'coffee-beans-abcdef.webp');
  assert.equal(fileName(hit(), undefined), 'coffee-beans-abcdef.jpg');
});

test('manifest keeps one row per file, sorted', () => {
  const a = manifestRow(hit(), 'b.jpg', Buffer.from('1'), 'q');
  const b = manifestRow(hit(), 'a.jpg', Buffer.from('2'), 'q');
  const rows = mergeManifest(mergeManifest([], a), b);
  assert.deepEqual(rows.map((r) => r.file), ['a.jpg', 'b.jpg']);
  assert.equal(mergeManifest(rows, { ...a, title: 'new' }).length, 2);
});

test('credits name the BY licence version and plain CC0', () => {
  const by = manifestRow(hit({ license: 'by', license_version: '2.0' }), 'a.jpg', Buffer.from('1'), 'q');
  const zero = manifestRow(hit(), 'b.jpg', Buffer.from('2'), 'q');
  const md = creditsMarkdown([by, zero]);
  assert.match(md, /CC BY 2\.0/);
  assert.match(md, /b\.jpg: .* CC0/);
});

test('audit reports unlisted, missing, unused and credit due', () => {
  const by = manifestRow(hit({ license: 'by', license_version: '4.0' }), 'a.jpg', Buffer.from('1'), 'q');
  const spare = manifestRow(hit(), 'spare.jpg', Buffer.from('2'), 'q');
  const html = '<img src="assets/web/a.jpg"><div style="background:url(assets/web/ghost.jpg)"></div><img src="assets/web/nolist.jpg">';
  const a = auditPage(html, [by, spare], ['a.jpg', 'spare.jpg', 'nolist.jpg']);
  assert.deepEqual(a.unlisted, ['ghost.jpg', 'nolist.jpg']);
  assert.deepEqual(a.missing, ['ghost.jpg']);
  assert.deepEqual(a.unused, ['spare.jpg']);
  assert.deepEqual(a.needsCredit, ['a.jpg']);
  assert.equal(a.media, 3);
});
