#!/usr/bin/env node
// A scorecard for comparing two ways of making films, never a gate and never shown to the author: which parts of a great video does a film
// have, counted from facts the plan check already reads. `node harness/dev/anatomy-score.mjs films/<name>/page.html [--json]`
// To compare two prompt folders, make the same film with each (VAWE_PITCH_DIR=<folder> reaches every pitch session, and harness-bench passes
// its environment on), score both, and let the fresh judge and the owner look at the films.
import { readBrief } from '../lib/brief-tables.mjs';
import { pitchCard, CARD_KEYS } from '../lib/pitch-card.mjs';
import { ideaRows } from '../lib/ideas.mjs';
import { readPlan } from '../media/plan-read.mjs';

const PARTS = ['message', 'hook', 'turn', 'peak and end'];

/** { card (lines filled, 0 to 4), peak (message on screen at the spectacle), ending (the last second moves), ideas (rows with a pick that is not the first idea), total (0 to 4 parts, one point each) } of a brief and its plan findings. */
export function scoreFilm(brief, findings) {
  const card = pitchCard(brief);
  const filled = card ? CARD_KEYS.filter((k) => card[k]).length : 0;
  const has = (code) => findings.some((f) => f.code === code);
  const rows = ideaRows(brief).filter((r) => r.chosen !== null);
  const ideas = rows.length > 0 && rows.some((r) => r.chosen !== 0);
  const parts = { card: filled, peak: filled > 0 && !has('card-peak-message'), ending: !has('tail-static'), ideas };
  return { ...parts, total: Number(filled === PARTS.length) + Number(parts.peak) + Number(parts.ending) + Number(ideas) };
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].split('/').slice(-2).join('/'))) {
  const page = process.argv[2];
  if (!page || page.startsWith('--')) { console.error('usage: anatomy-score.mjs <page.html> [--json]'); process.exit(2); }
  const { findings } = await readPlan(page);
  const score = scoreFilm(readBrief(page), findings);
  console.log(process.argv.includes('--json') ? JSON.stringify(score) : `card ${score.card} of 4 lines; message at the peak ${score.peak ? 'yes' : 'no'}; ending moves ${score.ending ? 'yes' : 'no'}; ideas not the first pick ${score.ideas ? 'yes' : 'no'}; ${score.total} of 4`);
}
