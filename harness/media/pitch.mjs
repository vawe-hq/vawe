#!/usr/bin/env node
// `vawe check pitch <page.html>`: the two steps that keep the first idea from being the average one.
//   node harness/media/pitch.mjs <page.html> --probe [N] [--model name]   N blind fresh sessions (default 4) get the request and no guides; writes films/<name>/defaults.md
//   node harness/media/pitch.mjs <page.html> --pick [--model name]        one fresh session that wrote none of the concepts picks from the brief's film Ideas row; writes films/<name>/pick.md
// The request is the brief's "- request:" line, or --request "<the ask>". Exit 2 when the claude CLI is missing.
// Env: VAWE_PITCH_TIMEOUT (seconds for one session, default 180).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { runFreshSession, requireClaude } from '../lib/fresh-session.mjs';
import { probePrompt, parseProbe, defaultsMarkdown, pickPrompt, parsePick } from '../lib/pitch-probe.mjs';
import { ideaRows } from '../lib/ideas.mjs';
import { readBrief } from '../lib/brief-tables.mjs';

const die = (m, code = 1) => { console.error(`vawe check pitch: ${m}`); process.exit(code); };
const arg = (k) => { const i = process.argv.indexOf(k); return i >= 0 ? process.argv[i + 1] : null; };
const has = (k) => process.argv.includes(k);

const page = process.argv[2];
if (!page || page.startsWith('--') || !(has('--probe') || has('--pick'))) die('usage: node harness/media/pitch.mjs <page.html> --probe [N] | --pick [--request "<the ask>"] [--model name]', 2);
try { requireClaude(); } catch (e) { die(e.message, e.exitCode); }

const dir = path.dirname(path.resolve(page));
const brief = readBrief(page) ?? '';
const request = arg('--request') ?? /^- request:\s*(.+)$/m.exec(brief)?.[1]?.trim();
const model = arg('--model');
const timeoutS = Number(process.env.VAWE_PITCH_TIMEOUT || 180);
const session = (prompt, cwd) => runFreshSession({ prompt, dirs: [cwd], cwd, timeoutS, timeoutVar: 'VAWE_PITCH_TIMEOUT', model, name: 'pitch' }).text;

if (has('--probe')) {
  if (!request) die('no request: the brief has no "- request:" line; pass --request "<the ask>"', 2);
  const next = process.argv[process.argv.indexOf('--probe') + 1];
  const n = /^\d+$/.test(next ?? '') ? Number(next) : 4;
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pitch-'));
  const answers = [];
  try {
    for (let i = 0; i < n; i++) {
      let raw;
      try { raw = session(probePrompt(request), empty); } catch (e) { die(e.message, e.exitCode ?? 1); }
      const answer = parseProbe(raw);
      if (!answer.concept) die(`run ${i + 1} of ${n} gave no "concept:" line (is the claude CLI signed in and online?): ${raw.trim().slice(0, 200) || 'empty answer'}`);
      answers.push(answer);
    }
  } finally { fs.rmSync(empty, { recursive: true, force: true }); }
  const out = path.join(dir, 'defaults.md');
  fs.writeFileSync(out, defaultsMarkdown(request, answers));
  console.log(`wrote ${path.relative(process.cwd(), out)} from ${n} blind runs; copy its "Do not do" lines into the brief's Constraints section, and use how often a device repeated as its typicality in the Ideas table`);
}

if (has('--pick')) {
  const film = ideaRows(brief).find((r) => r.at === 'film');
  if (!film) die('the brief has no film row in "Ideas": write the concepts first (guides/PITCH.md)', 2);
  const concepts = film.ideas.map((x, i) => `${i + 1}. ${x.name}: ${x.text}`).join('\n');
  const defaultsFile = path.join(dir, 'defaults.md');
  const defaults = fs.existsSync(defaultsFile) ? fs.readFileSync(defaultsFile, 'utf8') : 'none were measured; avoid the most obvious film for this subject';
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pick-'));
  let text;
  try { text = session(pickPrompt(concepts, defaults), cwd); } catch (e) { die(e.message, e.exitCode ?? 1); } finally { fs.rmSync(cwd, { recursive: true, force: true }); }
  const { pick, because } = parsePick(text);
  if (!pick || pick > film.ideas.length) die(`the picker gave no valid number: ${text.trim().slice(0, 200)}`);
  const out = path.join(dir, 'pick.md');
  fs.writeFileSync(out, `# Concept pick\n\nPICK: ${pick}\nbecause ${because}\n\nA fresh session that wrote none of the concepts chose this. Write ${pick} in the film row's chosen cell, or say in "why" what you know that it did not.\n`);
  console.log(`concept ${pick} picked: ${because}\nwrote ${path.relative(process.cwd(), out)}`);
}
