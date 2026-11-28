#!/usr/bin/env node
// `vawe check pitch`: the steps that keep the first idea from being the average one (guides/PITCH.md). Prompts: prompts/pitch/ (VAWE_PITCH_DIR to try a copy).
//   node harness/media/pitch.mjs <page.html> --probe [N]                          N blind fresh sessions (default 4) get the request and no guides; writes films/<name>/defaults.md
//   node harness/media/pitch.mjs --request "<the ask>" --out films/<name> --probe  the same before the film exists (the person path: show the average, then ask)
//   node harness/media/pitch.mjs <page.html> --pick                                one fresh session that wrote none of the concepts picks from the brief's film Ideas row; writes pick.md
//   node harness/media/pitch.mjs --request "<the ask>" --out films/<name> --auto   no person (--runs N blind runs, default 4): fresh sessions stand in (probe, answers, five concepts, pick, card); writes pitch-auto.md and prints the `bin/vawe new` call
// The request is --request, or the brief's "- request:" line. Exit 2 when the claude CLI is missing or an argument is wrong.
// Env: VAWE_PITCH_TIMEOUT (seconds for one session, default 180), VAWE_PITCH_DIR.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { runFreshSession, requireClaude } from '../lib/fresh-session.mjs';
import { probePrompt, parseProbe, defaultsMarkdown, pickPrompt, parsePick, parseLines, parseConcepts, newCommand, averageLine } from '../lib/pitch-probe.mjs';
import { pitchPrompt, mineQuestions } from '../lib/pitch-prompts.mjs';
import { ideaRows } from '../lib/ideas.mjs';
import { MESSAGE_WORDS_MAX } from '../lib/pitch-card.mjs';
import { readBrief } from '../lib/brief-tables.mjs';

const die = (m, code = 1) => { console.error(`vawe check pitch: ${m}`); process.exit(code); };
const arg = (k) => { const i = process.argv.indexOf(k); return i >= 0 ? process.argv[i + 1] : null; };
const has = (k) => process.argv.includes(k);

const first = process.argv[2];
const page = first && !first.startsWith('--') ? first : null;
if (!has('--probe') && !has('--pick') && !has('--auto')) die('usage: node harness/media/pitch.mjs (<page.html> | --request "<the ask>" --out films/<name>) --probe [N] | --pick | --auto [--model name]', 2);
try { requireClaude(); } catch (e) { die(e.message, e.exitCode); }

const dir = page ? path.dirname(path.resolve(page)) : arg('--out') ? path.resolve(arg('--out')) : die('give a page, or --request and --out', 2);
const brief = page ? readBrief(page) ?? '' : '';
const request = arg('--request') ?? /^- request:\s*(.+)$/m.exec(brief)?.[1]?.trim();
const model = arg('--model');
const timeoutS = Number(process.env.VAWE_PITCH_TIMEOUT || 180);
const session = (prompt, cwd) => runFreshSession({ prompt, dirs: [cwd], cwd, timeoutS, timeoutVar: 'VAWE_PITCH_TIMEOUT', model, name: 'pitch' }).text;
const rel = (f) => path.relative(process.cwd(), f);

/** Runs `prompt` in a fresh session in an empty folder; stops the run when the session fails or answers nothing. */
function ask(prompt, what) {
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-pitch-'));
  try {
    const text = session(prompt, empty);
    if (!text.trim()) die(`the ${what} session answered nothing (is the claude CLI signed in and online?)`);
    return text;
  } catch (e) { return die(e.message, e.exitCode ?? 1); } finally { fs.rmSync(empty, { recursive: true, force: true }); }
}

function probe(n) {
  if (!request) die('no request: the brief has no "- request:" line; pass --request "<the ask>"', 2);
  const answers = [];
  for (let i = 0; i < n; i++) {
    const raw = ask(probePrompt(request), `blind run ${i + 1} of ${n}`);
    const answer = parseProbe(raw);
    if (!answer.concept) die(`blind run ${i + 1} of ${n} gave no "concept:" line: ${raw.trim().slice(0, 200)}`);
    answers.push(answer);
  }
  fs.mkdirSync(dir, { recursive: true });
  const out = path.join(dir, 'defaults.md');
  fs.writeFileSync(out, defaultsMarkdown(request, answers));
  return { answers, out };
}

function pick(concepts, defaults) {
  const text = ask(pickPrompt(concepts.map((c, i) => `${i + 1}. ${c.name}: ${c.text}`).join('\n'), defaults), 'picker');
  const got = parsePick(text);
  if (!got.pick || got.pick > concepts.length) die(`the picker gave no valid number: ${text.trim().slice(0, 200)}`);
  return got;
}

const countOf = () => { const next = process.argv[process.argv.indexOf('--probe') + 1]; return /^\d+$/.test(next ?? '') ? Number(next) : 4; };

if (has('--probe')) {
  const { out } = probe(countOf());
  console.log(`wrote ${rel(out)} from ${countOf()} blind runs; show the person its "Do not do" lines (what is wrong with this film?), and copy them into the brief's Constraints section`);
}

if (has('--pick')) {
  const film = ideaRows(brief).find((r) => r.at === 'film');
  if (!film) die('the brief has no film row in "Ideas": write the concepts first (guides/PITCH.md)', 2);
  const defaultsFile = path.join(dir, 'defaults.md');
  const defaults = fs.existsSync(defaultsFile) ? fs.readFileSync(defaultsFile, 'utf8') : 'none were measured; avoid the most obvious film for this subject';
  const got = pick(film.ideas, defaults);
  const out = path.join(dir, 'pick.md');
  fs.writeFileSync(out, `# Concept pick\n\nPICK: ${got.pick}\nbecause ${got.because}\n\nA fresh session that wrote none of the concepts chose this. Write ${got.pick} in the film row's chosen cell, or say in "why" what you know that it did not.\n`);
  console.log(`concept ${got.pick} picked: ${got.because}\nwrote ${rel(out)}`);
}

if (has('--auto')) {
  if (!request) die('--auto needs --request "<the ask>"', 2);
  const name = path.basename(dir);
  const { answers, out } = probe(Number(arg('--runs') ?? 4));
  const defaults = fs.readFileSync(out, 'utf8');
  const questions = mineQuestions(averageLine(answers));
  const said = parseLines(ask(pitchPrompt('stand-in', { request: JSON.stringify(request), questions: questions.map(([k, q]) => `- ${k}: ${q}`).join('\n') }), 'stand-in'), questions.map(([k]) => k));
  if (!Object.keys(said).length) die('the stand-in session answered none of the questions');
  const words = Object.entries(said).map(([k, v]) => `- ${k}: ${v}`).join('\n');
  const concepts = parseConcepts(ask(pitchPrompt('offer', { request: JSON.stringify(request), words, defaults }), 'offer')).map((c) => ({ name: c.device, text: c.text }));
  if (concepts.length < 3) die(`the offer session wrote ${concepts.length} concepts, not five`);
  const got = pick(concepts, defaults);
  const chosen = concepts[got.pick - 1];
  const cardPrompt = pitchPrompt('card', { concept: `${chosen.name}: ${chosen.text}`, words });
  const readCard = (prompt) => parseLines(ask(prompt, 'card'), ['message', 'hook', 'turn', 'peak']);
  let card = readCard(cardPrompt);
  if (!card.message) die('the card session gave no "message:" line');
  const count = card.message.split(/\s+/).length;
  if (count > MESSAGE_WORDS_MAX) card = readCard(`${cardPrompt}\nYour first message was ${count} words: "${card.message}". Write the same card again with a message of ${MESSAGE_WORDS_MAX} words or fewer.`);
  if (!card.message) die('the card session gave no "message:" line');
  const file = path.join(dir, 'pitch-auto.md');
  fs.writeFileSync(file, `# Pitch, no person (stand-in sessions)\n\nThese answers come from a session, not from a person. Replace them with the person's own words when you can.\n\n## In your words (stand-in)\n\n${words}\n\n## Concepts\n\n${concepts.map((c, i) => `${i + 1}. ${c.name}: ${c.text}`).join('\n')}\n\n## Pick\n\n${got.pick}: because ${got.because}\n\n## Card\n\n${Object.entries(card).map(([k, v]) => `- ${k}: ${v}`).join('\n')}\n`);
  console.log(`wrote ${rel(file)}\nnext: ${newCommand(name, request, card, said)}`);
}
