// The stage gate: may this tool run now? Enforces key lifecycle stages (refs, design, ideas/board, motion, critique, approval)
// unless explicitly waived in brief.md or running unattended (VAWE_UNATTENDED=1).
import fs from 'node:fs';
import path from 'node:path';
import { nextStep, STEP, takenFromCount, TAKEN_FROM_MIN } from '../live/stage-say.mjs';
import { shellNext } from '../lib/next-step.mjs';
import { posixPath } from '../lib/posix-path.mjs';
import { sectionWaived } from '../lib/waivers.mjs';
import { boardFilled } from '../lib/board.mjs';
import { ideasFilled } from '../lib/ideas.mjs';
import { isEditFilm } from '../lib/plan-parts.mjs';
import { loopState } from '../lib/loop-state.mjs';
import { shipProblem } from '../lib/approval.mjs';
import { critiqueProblem } from '../lib/critique-gate.mjs';
import { techniqueProblem } from '../lib/technique.mjs';

const FROM_CRITIQUE = new Set(['critique', 'approve', 'ship', 'judge']);
const ALWAYS = new Set(['vawe_status', 'vawe_read_rules', 'vawe_doctor', 'vawe_studio', 'vawe_write_doc', 'vawe_edit_doc', 'vawe_wait', 'vawe_refs', 'vawe_ui_skills']);

/** The checkout root of a film folder: the folder above `films/`. */
export function rootOf(filmDir) {
  const parts = path.resolve(filmDir).split(path.sep);
  const at = parts.lastIndexOf('films');
  return at > 0 ? parts.slice(0, at).join(path.sep) || path.sep : path.resolve(filmDir, '..', '..');
}

export { sectionWaived as hasWaiver };

/** The reasons a final render may not start (no fresh review, no OK from the person), as the ship hook prints them. */
export const shipProblems = (page, { root, env = process.env } = {}) =>
  [critiqueProblem(page, { root, env }), shipProblem(page, { root, env })].filter(Boolean);

// `next` is a stage from nextStep, a step array, or plain words; `step` is the same next step as data.
const nextOf = (next) => (Array.isArray(next)
  ? { next: shellNext(next), step: next, stage: null }
  : next !== null && typeof next === 'object'
    ? { next: next.next, step: next.step, stage: next.stage ?? null }
    : { next, step: next, stage: null });
const refuse = (reason, next, stage = null) => ({ allow: false, reason, ...nextOf(next), ...(stage ? { stage } : {}) });
const allow = (next = null) => ({ allow: true, reason: null, ...nextOf(next) });
const verdict = (ok, reason, next, stage = null) => (ok ? allow(next) : refuse(reason, next, stage));

const readText = (file) => { try { return fs.readFileSync(file, 'utf8'); } catch { return ''; } };

function checkPagePrereqs({ dir, name, page, hasPage, root, brief, env, step }) {
  if (env.VAWE_UNATTENDED === '1' || !brief || isEditFilm(brief)) return allow(step);
  const taken = takenFromCount(brief);
  if (taken === null) return allow(step);
  const studyWaived = sectionWaived(brief, 'Taken from');
  if (!studyWaived && taken < TAKEN_FROM_MIN) {
    return refuse(`reference study incomplete: Taken from has ${taken} of ${TAKEN_FROM_MIN} named frames (or add "Waived: <reason>" under ## Taken from)`, STEP.study(name), 'study');
  }
  const technique = hasPage && loopState(page, root).draft ? null : techniqueProblem(brief);
  if (technique) {
    return refuse(`technique not decided: ${technique}. Fill "## Technique" in brief.md (guide: taste/craft/technique.md), or add "Waived: <reason>" under ## Technique`, STEP.technique(name), 'technique');
  }
  const designExists = fs.existsSync(path.join(dir, 'DESIGN.md'));
  if (!designExists && !studyWaived && !sectionWaived(brief, 'Design system')) {
    return refuse('DESIGN.md is missing: write DESIGN.md and kit/ before building page.html (or add "Waived: <reason>" under ## Design system)', STEP.design(name), 'design');
  }
  return allow(step);
}

function checkDraftPrereqs({ hasPage, name, rel, brief, env, step }) {
  if (!hasPage) return refuse('no page.html yet: write the page, then render', step, step.stage);
  if (env.VAWE_UNATTENDED === '1' || !brief || isEditFilm(brief)) return allow(step);
  if (ideasFilled(brief) === false && !sectionWaived(brief, 'Ideas')) {
    return refuse('Ideas ledger is empty: fill Ideas (or add "Waived: <reason>" under ## Ideas) before rendering a draft', STEP.ideas(name, rel), 'ideas');
  }
  if (boardFilled(brief) === false && !sectionWaived(brief, 'Board')) {
    return refuse('Board is empty: fill Board (or add "Waived: <reason>" under ## Board) before rendering a draft', STEP.board(name, rel), 'board');
  }
  return allow(step);
}

// Each rule gets { dir, name, rel, page, hasPage, brief, stage, step, mode, root, env } and answers { allow, reason, next }.
const RULES = {
  vawe_write_page: checkPagePrereqs,
  vawe_edit_page: checkPagePrereqs,
  vawe_frame: ({ hasPage, step, mode, page, root }) => {
    if (!hasPage) return refuse('no page.html yet: frames come after the page is written', step, step.stage);
    const needsDraft = mode === 'cuts' || mode === 'moment';
    return verdict(!needsDraft || loopState(page, root).draft, 'no draft yet: cuts and moments are read from a draft', step, step.stage);
  },
  vawe_render_draft: checkDraftPrereqs,
  vawe_look: ({ hasPage, page, root, step }) => verdict(hasPage && loopState(page, root).draft, 'no draft to look at', step, step.stage),
  vawe_critique: ({ hasPage, stage, step }) => verdict(hasPage && FROM_CRITIQUE.has(stage), `the motion pass is not done: ${step.why}`, step, step.stage),
  vawe_ship: ({ hasPage, page, root, env, step }) => {
    if (!hasPage) return refuse('no page.html to ship', step, step.stage);
    const problems = shipProblems(page, { root, env });
    return verdict(!problems.length, problems.join('; '), step, step.stage);
  },
};

/** The stage of the film for the gate: a filled board that only waits for the person's OK on the plan counts as 'plan'. */
function gateStage(step, dir) {
  const filled = step.stage === 'board' && boardFilled(readText(path.join(dir, 'brief.md')));
  return filled ? 'plan' : step.stage;
}

/**
 * { allow, reason, next, step, stage } for a tool of the plan's tool contract on the film in filmDir. next is the one next step of the film.
 * opts.mode is the vawe_frame mode (world, board, cuts, moment, directions); opts.root the checkout root; opts.env for VAWE_UNATTENDED.
 */
export function stageGate(filmDir, tool, { mode = null, root = rootOf(filmDir), env = process.env } = {}) {
  const dir = path.resolve(filmDir);
  const page = path.join(dir, 'page.html');
  if (tool === 'vawe_new_film') return verdict(!fs.existsSync(dir), `${posixPath(path.relative(root, dir))} exists`, 'pick another name, or work on the film that exists');
  if (!fs.existsSync(dir)) return refuse(`no film folder ${posixPath(path.relative(root, dir))}`, 'vawe_new_film', 'brief');
  const step = nextStep(page, root);
  if (ALWAYS.has(tool)) return allow(step);
  const rule = RULES[tool];
  if (!rule) return refuse(`unknown tool ${tool}`, step, step.stage);
  const brief = readText(path.join(dir, 'brief.md'));
  return rule({ dir, name: path.basename(dir), rel: posixPath(path.relative(root, page)), page, hasPage: fs.existsSync(page), brief, stage: gateStage(step, dir), step, mode, root, env });
}
