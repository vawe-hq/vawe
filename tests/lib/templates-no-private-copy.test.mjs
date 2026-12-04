// A template imports the kit's generators from core/surfaces/material.js; it never defines its own copy.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(import.meta.dirname, '../../templates');
const KIT = ['meshGradient', 'grain', 'sheen', 'steam', 'foam', 'mosaic'];
const DEFINES = new RegExp(`\\b(?:function\\s+(${KIT.join('|')})\\s*\\(|(?:const|let|var)\\s+(${KIT.join('|')})\\s*=)`, 'g');

function sources(dir) {
  const out = [];
  const page = path.join(dir, 'page.html');
  if (fs.existsSync(page)) out.push(page);
  const assets = path.join(dir, 'assets');
  if (fs.existsSync(assets)) for (const f of fs.readdirSync(assets)) if (f.endsWith('.js')) out.push(path.join(assets, f));
  return out;
}

for (const id of fs.readdirSync(ROOT).filter((d) => fs.statSync(path.join(ROOT, d)).isDirectory())) {
  test(`template ${id}: no private copy of a kit generator`, () => {
    for (const file of sources(path.join(ROOT, id))) {
      const names = [...fs.readFileSync(file, 'utf8').matchAll(DEFINES)].map((m) => m[1] ?? m[2]);
      assert.deepEqual(names, [], `${path.relative(ROOT, file)} defines ${names.join(', ')}: import it from core/surfaces/material.js`);
    }
  });
}
