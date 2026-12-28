import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { videoStill } from '../../harness/media/still.mjs';
import { referenceLook } from '../../harness/media/reference-look.mjs';

const REF = path.resolve('prompts/moves/clips/overwhelm-collapse.mp4');
const PIXEL = '<svg xmlns="http://www.w3.org/2000/svg"/>';
let dir, page, same;

const declare = (ref, body = '') => {
  fs.writeFileSync(path.join(dir, 'reference.json'), JSON.stringify({ ref }));
  fs.writeFileSync(page, `<!doctype html>${body}<div data-world="s1">${PIXEL}</div>`);
};
const orange = () => {
  const file = path.join(dir, 'orange.ppm');
  fs.writeFileSync(file, Buffer.concat([Buffer.from('P6\n64 36\n255\n'), Buffer.from(Array.from({ length: 64 * 36 }, () => [255, 90, 0]).flat())]));
  return file;
};

before(() => {
  dir = fs.mkdtempSync(path.join(os.tmpdir(), 'reference-look-'));
  page = path.join(dir, 'page.html');
  same = path.join(dir, 'same.png');
  videoStill(REF, 0.5, same);
});
after(() => fs.rmSync(dir, { recursive: true, force: true }));

test('a film with no reference is not compared', () => {
  fs.writeFileSync(page, '<!doctype html>');
  assert.equal(referenceLook(page, [{ id: 's1', at: 0.5, file: same }]), null);
});

test('the frame of the reference passes, another look stops the board and says how to fix it', () => {
  declare(REF);
  assert.equal(referenceLook(page, [{ id: 's1', at: 0.5, file: same }]).ok, true);
  const other = referenceLook(page, [{ id: 's1', at: 0.5, file: orange() }]);
  assert.equal(other.ok, false);
  assert.match(other.lines.join('\n'), /s1 at 0\.5 s: gap [\d.]+\nA remix keeps the look[^\n]+\nfix: bin\/vawe frame .+ --at 0\.5,/);
});

test('a waiver with a place and a measure lets another look through', () => {
  declare(REF, '<script type="application/json" id="authoring">{"allow":["look-gap"],"_why":{"look-gap":"world s1: the person asked for an orange ground, gap 80%"}}</script>');
  assert.equal(referenceLook(page, [{ id: 's1', at: 0.5, file: orange() }]).ok, true);
});

test('a missing reference is an error, never a pass', () => {
  declare(path.join(dir, 'gone.mp4'));
  const r = referenceLook(page, [{ id: 's1', at: 0.5, file: same }]);
  assert.equal(r.ok, false);
  assert.match(r.lines[0], /not compared, the reference is missing/);
});
