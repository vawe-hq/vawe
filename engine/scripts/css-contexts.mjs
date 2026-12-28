#!/usr/bin/env node
// Writes tests/css/contexts.json: the values of tests/css/values.json, and `will-change` of every property, that make a block
// a stacking context ("s") or the containing block of its absolute ("a") or fixed ("f") descendants in Chrome.
// crates/ve-style/tests/css_contexts.rs asks the engine for the same.
// usage: node scripts/css-contexts.mjs <vawe-repo>
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const [repo] = process.argv.slice(2);
if (!repo) {
  console.error('usage: node scripts/css-contexts.mjs <vawe-repo>');
  process.exit(2);
}
const here = path.dirname(fileURLToPath(import.meta.url));
const css = path.join(here, '..', 'tests', 'css');
const values = JSON.parse(fs.readFileSync(path.join(css, 'values.json'), 'utf8'));
const cases = Object.fromEntries(Object.entries(values).map(([name, of]) => [name, Object.keys(of)]));
cases['will-change'] = [...new Set([...cases['will-change'], ...Object.keys(values)])];

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'css-contexts-'));
const [page, dump, out] = ['page.html', 'dump.js', 'out.json'].map((f) => path.join(tmp, f));
fs.writeFileSync(page, `<!doctype html><html><head><meta name="duration" content="1"><style>
html,body{margin:0;height:100%}
#wrap{width:100px;height:60px}
#a{position:absolute;width:100%}
#f{position:fixed;width:100%}
#z{position:absolute;inset:-9000px;width:20000px;height:20000px;z-index:5;visibility:visible;pointer-events:auto}
#over{position:fixed;inset:0;z-index:1}
</style></head><body><div id="wrap"><div id="t"><div id="a"></div><div id="f"></div><div id="z"></div></div></div><div id="over"></div></body></html>`);
fs.writeFileSync(dump, `() => {
  const cases = ${JSON.stringify(cases)};
  const [t, a, f, z] = ['t', 'a', 'f', 'z'].map((id) => document.getElementById(id));
  const flags = () => {
    if (!z.checkVisibility()) return '';
    const over = document.elementFromPoint(400, 400)?.id === 'over';
    return (over ? 's' : '') + (a.offsetWidth !== innerWidth ? 'a' : '') + (f.offsetWidth !== innerWidth ? 'f' : '');
  };
  const out = {};
  for (const [name, list] of Object.entries(cases)) {
    for (const v of list) {
      t.setAttribute('style', name + ':' + v);
      const made = flags();
      if (made) (out[name] ??= {})[v] = made;
    }
  }
  return out;
}`);
execFileSync('node', [path.join(here, 'chrome-boxes.mjs'), repo, page, '0', '1920x1080', out, dump], { stdio: 'inherit' });
const answers = JSON.parse(fs.readFileSync(out, 'utf8'));
const rows = Object.keys(answers).sort().map((name) => `${JSON.stringify(name)}: ${JSON.stringify(answers[name])}`);
fs.writeFileSync(path.join(css, 'contexts.json'), `{\n${rows.join(',\n')}\n}\n`);
console.log(`${rows.length} properties make a context: ${Object.keys(answers).join(', ')}`);
