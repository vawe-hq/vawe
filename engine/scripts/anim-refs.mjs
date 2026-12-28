#!/usr/bin/env node
// Records in tests/anim/chrome.json what Chrome answers for every cell of tests/anim/cascade.html at 0.5 s.
// usage: node scripts/anim-refs.mjs <vawe-repo>
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const repo = process.argv[2] || process.env.VAWE_REPO;
if (!repo) {
  console.error('usage: node scripts/anim-refs.mjs <vawe-repo>');
  process.exit(2);
}
const scripts = path.dirname(fileURLToPath(import.meta.url));
const dir = path.join(scripts, '..', 'tests', 'anim');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'anim-refs-'));
const html = fs.readFileSync(path.join(dir, 'cascade.html'), 'utf8');
const dump = path.join(tmp, 'dump.js');
fs.writeFileSync(dump, '() => window.answers()\n');

function answers(only) {
  const [page, out] = [path.join(tmp, 'page.html'), path.join(tmp, 'out.json')];
  fs.writeFileSync(page, only ? html.replace('<script>', `<script>window.ONLY = ${JSON.stringify(only)};`) : html);
  execFileSync('node', [path.join(scripts, 'chrome-boxes.mjs'), repo, page, '0.5', '1920x1080', out, dump], { stdio: 'inherit' });
  return JSON.parse(fs.readFileSync(out, 'utf8'));
}

const all = answers();
for (const name of Object.keys(all).filter((n) => n.includes(':root'))) Object.assign(all, answers(name));
fs.writeFileSync(path.join(dir, 'chrome.json'), `${JSON.stringify(all, null, 1)}\n`);
console.log(`${Object.keys(all).length} cells written to ${path.join(dir, 'chrome.json')}`);
