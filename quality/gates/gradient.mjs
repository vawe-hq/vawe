#!/usr/bin/env node
// `vawe check gradient <tries.json>`: is this gradient looked for and chosen, or the first one that came?
// Reads the tries file of skills/vawe-gradients/SKILL.md: what was seen, the tries of each round, the pick. A miss prints the next step.
import fs from 'node:fs';
import path from 'node:path';
import { gradientShader } from '../../core/surfaces/gradient-field.js';
import { GRADIENT_LOOKS } from '../../core/surfaces/gradient-looks.js';
import { likeness, weakPoints, TOO_ALIKE } from '../../core/surfaces/gradient-review.js';
import { WORK } from '../../harness/lib/workspace.mjs';
import { isMain } from '../../harness/lib/is-main.mjs';

export const MIN_SEEN = 3, MIN_FIRST_TRIES = 6, MIN_LIGHT_WORDS = 8;
const words = (text) => String(text ?? '').trim().split(/\s+/).filter(Boolean).length;
const said = (text) => words(text) > 0;

function seenMisses(seen) {
  const out = [];
  const sources = new Set(seen.map((s) => s.source).filter(said));
  if (sources.size < MIN_SEEN) out.push(`seen: ${sources.size} of ${MIN_SEEN} sources. Look at real light (a photo, a film frame, a material), open each picture, and write { what, source, light }`);
  for (const s of seen) if (words(s.light) < MIN_LIGHT_WORDS) out.push(`seen "${s.what ?? '?'}": say in ${MIN_LIGHT_WORDS} words or more what the light does: where it is strongest, how the edge falls, how the hue turns`);
  return out;
}

function brokenTries(tries) {
  return tries.flatMap((t) => {
    if (!said(t.name) || !t.field) return [`a try needs a name and a field: ${JSON.stringify(t).slice(0, 80)}`];
    try { gradientShader(t.field); return []; } catch (e) { return [`${t.name}: ${e.message}`]; }
  });
}

function nearest(field, others) {
  return others.map((o) => ({ name: o.name, ...likeness(field, o.field) })).sort((a, b) => b.score - a.score)[0];
}

/** Two tries of round 1 must be different ideas. A later round changes one try on purpose, so only its pick is compared, with older work. */
function copyMisses(first, older, pick) {
  const out = [];
  first.forEach((t, i) => {
    const near = nearest(t.field, first.slice(0, i).concat(older));
    if (near?.score >= TOO_ALIKE) out.push(`${t.name} is ${near.name} again (${Math.round(near.score * 100)} of 100 alike): change where the light is, how it is made and its colours, not one of them`);
  });
  const near = pick && nearest(pick.field, older);
  if (near?.score >= TOO_ALIKE && !first.includes(pick)) out.push(`the pick ${pick.name} is ${near.name} again (${Math.round(near.score * 100)} of 100 alike)`);
  return out;
}

function roundMisses(tries, pick) {
  const later = tries.filter((t) => (t.round ?? 1) > 1), names = new Set(tries.map((t) => t.name)), out = [];
  for (const t of later) if (!names.has(t.from) || !said(t.change)) out.push(`${t.name}: a later round needs "from" (the try it starts from) and "change" (what the picture was missing)`);
  if (!later.length) out.push('round 2: look at the sheet, say what the best two are missing, and make two more of each with "round": 2, "from" and "change"');
  else if (!pick) out.push('pick: write { "name", "why" }, with a why that names what the picture shows');
  else if ((pick.round ?? 1) < 2) out.push(`the pick ${pick.name} is from round 1: improve it once, then choose`);
  return out;
}

/** checkTries(file, older) -> { misses, notes }. older: [{ name, field }], the ready looks and the gradients of earlier films. */
export function checkTries({ job, seen = [], tries = [], pick } = {}, older = []) {
  const broken = brokenTries(tries);
  if (broken.length) return { misses: broken, notes: [] };
  const first = tries.filter((t) => (t.round ?? 1) === 1);
  const chosen = tries.find((t) => t.name === pick?.name);
  const misses = [
    ...(said(job) ? [] : ['job: one line on what this light is for, where the words sit and the strongest second']),
    ...seenMisses(seen),
    ...(first.length < MIN_FIRST_TRIES ? [`round 1 has ${first.length} of ${MIN_FIRST_TRIES} tries: each one a different idea from what you saw`] : []),
    ...tries.filter((t) => !said(t.idea)).map((t) => `${t.name}: no "idea" line that says which thing you saw it comes from`),
    ...copyMisses(first, older, chosen),
    ...(first.length >= MIN_FIRST_TRIES ? roundMisses(tries, chosen) : []),
    ...(chosen && !said(pick.why) ? ['pick: no "why"'] : []),
  ];
  return { misses, notes: tries.flatMap((t) => weakPoints(t.field).map((line) => `${t.name}: ${line}`)) };
}

/** The ready looks, and the pick of every other tries file in films/ and templates/. */
export function olderGradients(root, except) {
  const files = ['films', 'templates', 'films/examples'].flatMap((dir) => {
    const at = path.join(root, dir);
    return fs.existsSync(at) ? fs.readdirSync(at).map((name) => path.join(at, name, 'gradient.json')) : [];
  }).filter((file) => fs.existsSync(file) && path.resolve(file) !== path.resolve(except));
  const picked = files.flatMap((file) => {
    const { tries = [], pick } = JSON.parse(fs.readFileSync(file, 'utf8'));
    const chosen = tries.find((t) => t.name === pick?.name);
    return chosen ? [{ name: `${path.basename(path.dirname(file))}/${chosen.name}`, field: chosen.field }] : [];
  });
  return [...Object.entries(GRADIENT_LOOKS).map(([name, field]) => ({ name, field })), ...picked];
}

function readTries(file) {
  if (!file || !fs.existsSync(file)) { console.error(`error: ${file ?? 'no file'}: give the tries file, for example films/<name>/gradient.json (skills/vawe-gradients/SKILL.md)`); process.exit(2); }
  try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch (e) { console.error(`error: ${file}: not valid JSON (${e.message})`); process.exit(2); }
}

if (isMain(import.meta.url)) {
  const file = process.argv[2];
  const { misses, notes } = checkTries(readTries(file), olderGradients(WORK, file));
  for (const line of notes) console.log(`  look again: ${line}`);
  for (const line of misses) console.log(`  ✗ ${line}`);
  process.exit(misses.length ? 1 : 0);
}
