// Makes one anonymous contact sheet per film. usage: node blind-sheets.mjs <out dir> <results.json>...
// Writes <out>/sheet-<k>.png and a key file <out>/../blind-key.json (kept away from the judge).
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const [outArg, ...resultFiles] = process.argv.slice(2);
const out = path.resolve(outArg);
fs.mkdirSync(out, { recursive: true });
const dirs = JSON.parse(fs.readFileSync(path.join(path.dirname(resultFiles[0]), 'conditions.json'), 'utf8'));
const rows = resultFiles.flatMap((f) => JSON.parse(fs.readFileSync(f, 'utf8')).map((r) => ({ ...r, file: f })));
const order = rows.map((r, i) => ({ r, k: i })).sort(() => Math.random() - 0.5);
const key = {};
order.forEach(({ r }, n) => {
  const cond = JSON.parse(fs.readFileSync(path.join(path.dirname(r.file), 'conditions.json'), 'utf8')).find((c) => c.id === r.condition);
  const name = `sheet-${String.fromCharCode(97 + n)}.png`;
  const res = spawnSync(process.execPath, ['bin/vawe', 'frame', `films/${r.film}/page.html`, '--at', '0.4,1.2,2.2,3.4,4.6', '--out', path.join(out, name)], { cwd: cond.dir, encoding: 'utf8', timeout: 300000 });
  key[name] = { condition: r.condition, film: r.film, ok: res.status === 0 };
});
fs.writeFileSync(path.join(path.dirname(out), 'blind-key.json'), JSON.stringify(key, null, 1));
console.log(Object.keys(key).length, 'sheets');
void dirs;
