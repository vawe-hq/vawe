import test from 'node:test';
import assert from 'node:assert/strict';
import { posixPath } from '../../harness/lib/posix-path.mjs';

test('posixPath turns the separator of the OS into a forward slash and nothing else', () => {
  assert.equal(posixPath('films\\x\\page.html', '\\'), 'films/x/page.html');
  assert.equal(posixPath('C:\\a\\b.mp4', '\\'), 'C:/a/b.mp4');
  assert.equal(posixPath('films/x/page.html', '/'), 'films/x/page.html');
  assert.equal(posixPath('films/odd\\name/page.html', '/'), 'films/odd\\name/page.html');
});
