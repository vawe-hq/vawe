#!/usr/bin/env node
// `vawe footage add <film> <clip|folder>... [--full]`, `vawe footage log <film>` (harness/media/footage.mjs) and `vawe footage captions <film>` (harness/media/captions.mjs).
import path from 'node:path';
import { parseArgs } from 'node:util';
import { addFootage, filmDirOf, logFootage } from './footage.mjs';
import { writeCaptions } from './captions.mjs';

const [action, film, ...rest] = process.argv.slice(2);
const full = rest.includes('--full') || undefined;
const inputs = rest.filter((a) => a !== '--full');
const die = (m) => { console.error(`error: ${m}`); process.exit(2); };

function captions(dir) {
  const { values } = parseArgs({ args: rest, options: { from: { type: 'string' }, clip: { type: 'string' }, aspect: { type: 'string' }, 'max-chars': { type: 'string' } } });
  const made = writeCaptions(dir, { ...values, maxChars: values['max-chars'] === undefined ? undefined : Number(values['max-chars']) });
  for (const file of made.files) console.log(`wrote ${path.relative(process.cwd(), file)}`);
  console.log(`${made.groups.length} caption groups, ${made.groups[0].start} s to ${made.groups.at(-1).end} s`);
  if (made.overlaps) console.log(`warning: ${made.overlaps} overlapping cue(s): one caption shows at a time, so the earlier one was shortened or the two were joined`);
  if (made.silent.length) console.log(`warning: no transcript for ${made.silent.join(', ')}: no captions for it (bin/vawe footage log ${path.basename(dir)})`);
}

try {
  const dir = filmDirOf(film);
  if (action === 'add') {
    if (!inputs.length) die('give a clip or a folder: vawe footage add <film> <clip|folder>...');
    for (const c of addFootage(dir, inputs, { full })) {
      console.log(`${c.skipped ? 'kept ' : 'wrote'} ${path.relative(process.cwd(), c.file)}: ${c.seconds} s, ${c.fps} fps, ${c.width}x${c.height}, audio ${c.hasAudio ? 'yes' : 'no'}, ${c.pixFmt}`);
    }
  } else if (action === 'log') {
    console.log(`wrote ${path.relative(process.cwd(), logFootage(dir).path)}`);
  } else if (action === 'captions') captions(dir);
  else die(`unknown action "${action}": add, log or captions`);
} catch (e) {
  console.error(`error: ${e.message}${e.fix ? `\nfix: ${e.fix}` : ''}`);
  process.exit(e.exitCode ?? 2);
}
