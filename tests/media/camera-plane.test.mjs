// A 3D plane that crosses the camera plane is named, with the fix. Needs Chrome.
//   node --test tests/media/camera-plane.test.mjs
// floor-through-camera.html: a 2000 px deep floor (half depth 1000 px) under perspective 600 px, with a blurred stage.
// floor-clear-of-camera.html: the same page at perspective 1200 px.
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { launchPage } from '../../harness/lib/render-harness.mjs';
import { cameraPlaneLine, planesCrossingCamera } from '../../harness/lib/camera-plane.mjs';

let session;
before(async () => { session = await launchPage({ width: 1600, height: 900 }); });
after(async () => { await session?.close(); });

async function rows(name) {
  await session.page.setContent(fs.readFileSync(`tests/fixtures/pages/${name}.html`, 'utf8'));
  return session.page.evaluate(planesCrossingCamera);
}

test('a floor whose far edge is past the camera plane is found, with its reach', async () => {
  const found = await rows('floor-through-camera');
  assert.equal(found.length, 1);
  assert.equal(found[0].label, 'div.floor');
  assert.equal(found[0].perspective, 600);
  assert.ok(found[0].reach > 600, `reach ${found[0].reach}`);
});

test('the same floor under a perspective above its depth is clear', async () => {
  assert.deepEqual(await rows('floor-clear-of-camera'), []);
});

test('cameraPlaneLine names the element, the amount and both fixes, and is empty for none', () => {
  assert.equal(cameraPlaneLine([]), '');
  const line = cameraPlaneLine([{ label: 'div.floor', reach: 900, perspective: 600 }, { label: 'div.floor', reach: 1000, perspective: 600 }]);
  assert.match(line, /div\.floor \(reaches 1000 px, 400 px past the camera at perspective 600 px\)/);
  assert.match(line, /Raise `perspective` above 1000 px or shorten/);
});
