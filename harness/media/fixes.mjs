#!/usr/bin/env node
// `vawe check fixes <page.html>`: compares the newest critique of a film with the one before it (out/<name>.critique-<n>.md):
// what is closed, what is still open, what is new. Run it after a fix pass and before the next critique. Advice only; exit 0.
import fs from 'node:fs';
import path from 'node:path';
import { findingsOf, diffCritiques, fixLines } from '../lib/fix-list.mjs';

const page = process.argv[2];
if (!page || page.startsWith('--')) { console.error('usage: node harness/media/fixes.mjs <page.html>'); process.exit(2); }
const name = path.basename(path.dirname(path.resolve(page)));
const out = path.resolve('out');
const files = fs.existsSync(out) ? fs.readdirSync(out).filter((f) => new RegExp(`^${name}\\.critique-(\\d+)\\.md$`).test(f)).sort((a, b) => parseInt(a.split('-').pop(), 10) - parseInt(b.split('-').pop(), 10)) : [];
if (files.length < 2) { console.log(`~ ${files.length} critique(s) of ${name} in out/: the comparison needs two`); process.exit(0); }
const read = (f) => findingsOf(fs.readFileSync(path.join(out, f), 'utf8'));
const [older, newer] = files.slice(-2);
console.log(`${older} -> ${newer}`);
console.log(fixLines(diffCritiques(read(older), read(newer))).join('\n'));
