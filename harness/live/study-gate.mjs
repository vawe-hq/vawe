#!/usr/bin/env node
// harness/live/study-gate.mjs: unskippable pre-dev gate for reference recreations.
// When `<filmDir>/study/study.md` exists and still has `[fill]` rows in its Transition Ledger,
// refuses to render so no agent can skip studying the reference transitions.
//   node harness/live/study-gate.mjs <page.html>
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { checkStudyLedger } from '../lib/study-plan.mjs';
import { posixPath } from '../lib/posix-path.mjs';
import { WORK } from '../lib/workspace.mjs';

export function checkStudyGate(pagePath, root = WORK) {
  if (!pagePath) return { ok: true };
  const filmDir = path.dirname(path.resolve(pagePath));
  const studyMd = path.join(filmDir, 'study', 'study.md');
  if (!fs.existsSync(studyMd)) return { ok: true };
  const check = checkStudyLedger(fs.readFileSync(studyMd, 'utf8'));
  if (check.ok) return { ok: true, studyMd, ...check };
  const rel = posixPath(path.relative(root, studyMd));
  const parts = [];
  if (check.transitions?.unfilled) parts.push(`Transition Ledger ${check.transitions.unfilled}/${check.transitions.total}`);
  if (check.shots?.unfilled) parts.push(`Per-Shot Craft ${check.shots.unfilled}/${check.shots.total}`);
  return {
    ok: false,
    studyMd,
    ...check,
    message: `study gate: ${check.unfilled}/${check.total} row(s) in ${rel} still say [fill] (${parts.join(', ')}). Read the overview, seam, and shots-hero sheets in ${path.dirname(rel)}/, fill every row, then re-run vawe dev.`,
  };
}

export function run(args = []) {
  const page = args.find((a) => !a.startsWith('--'));
  const res = checkStudyGate(page);
  if (!res.ok) {
    console.error(`✗ ${res.message}`);
    return 2;
  }
  return 0;
}

if (isMain(import.meta.url)) process.exit(run(process.argv.slice(2)));
