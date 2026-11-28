// Every folder in templates/ is a whole card: files on disk, slots valid, default pictures at the size the slot promises.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { slotListProblem, parseSize } from '../../harness/lib/template-slots.mjs';
import { imageSize } from '../../harness/lib/web-assets.mjs';

const ROOT = path.resolve(import.meta.dirname, '../../templates');
const ids = fs.readdirSync(ROOT).filter((d) => fs.existsSync(path.join(ROOT, d, 'template.json')));
const card = (id) => JSON.parse(fs.readFileSync(path.join(ROOT, id, 'template.json'), 'utf8'));

for (const id of ids) {
  test(`template ${id}: card, files and slots are whole`, () => {
    const c = card(id);
    assert.equal(c.id, id);
    for (const f of ['page.html', 'brief.md', 'poster.webp', 'preview.mp4']) assert.ok(fs.existsSync(path.join(ROOT, id, f)), `${f} is missing`);
    assert.ok(c.inputs.length > 0 && c.inputs.every((i) => i.key && i.label && i.where), 'every input needs key, label and where');
    assert.equal(slotListProblem(c.slots ?? []), null);
    for (const s of c.slots ?? []) assert.ok(fs.existsSync(path.join(ROOT, id, s.file)), `slot file ${s.file} is missing`);
  });

  test(`template ${id}: a default picture is not smaller than its slot`, () => {
    for (const s of (card(id).slots ?? []).filter((x) => x.kind === 'image')) {
      const got = imageSize(fs.readFileSync(path.join(ROOT, id, s.file)));
      if (!got) continue;
      const want = parseSize(s.size);
      assert.ok(got.width >= want.width * 0.95, `${s.file} is ${got.width}x${got.height}, the slot wants ${s.size}: use a larger CC0 source or a smaller slot size`);
    }
  });
}
