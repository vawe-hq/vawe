// What a draft prints and writes about itself: the red rows, the advice, out/<film>.dev.md, the key-frame sheet line and its log event.
import fs from 'node:fs';
import path from 'node:path';
import { balanceLines } from '../lib/cue-balance.mjs';
import { contrastLines } from '../lib/text-contrast.mjs';
import { textCollisionLines } from '../lib/text-collision.mjs';
import { lensLines } from '../lib/lens-advice.mjs';
import { redLine, summaryLine, fullTable } from '../lib/acceptance.mjs';
import { overshootPct, timedArrivals } from '../lib/bar-lint.mjs';
import { bedLine } from '../lib/bed-motion.mjs';
import { boardVerify } from '../lib/board-verify.mjs';
import { planItem } from '../lib/board.mjs';
import { readBrief } from '../lib/brief-tables.mjs';
import { cameraSpans } from '../lib/camera-moves.mjs';
import { timeLine } from '../lib/check-runner.mjs';
import { soundLine, soundSummary, mergeProblems, NOTE_LINES, draftAdvice, draftCheckLines } from '../lib/draft-check.mjs';
import { measureDraftShape, overshootLine, rangeLines } from '../lib/draft-range.mjs';
import { groundHueLines, GROUND_HUE } from '../lib/ground-hue.mjs';
import { measureMotion } from '../lib/motion-lint.mjs';
import { pageAuthoring } from '../lib/motion-stamp.mjs';
import { peakLine } from '../lib/peak-limit.mjs';
import { firedFor } from '../lib/plan-parts.mjs';
import { namedRef, refsDir, refGround } from '../lib/refs.mjs';
import { devEvent } from '../lib/run-events.mjs';
import { appendRun } from '../lib/runlog.mjs';
import { signatureLine } from '../lib/signature.mjs';
import { draftTasteLines, firedRules, firedLines } from '../lib/taste-steps.mjs';
import { typingSpans } from '../lib/typing-spans.mjs';
import { isWaived, waiverHint } from '../lib/waivers.mjs';
import { draftAcceptance } from './acceptance-run.mjs';
import { writeDraftSheet, draftSheetPath } from './draft-sheet.mjs';
import { motionPath, readPixelMotion } from '../lib/pixel-motion.mjs';
import { defaultOut } from './out-paths.mjs';
import { motionRecords, cameraOnlyOf, chosenSignature, motionFindings, layoutFindings, barFindings, pageAdvice, videoChecks } from './page-probe.mjs';
import { posixPath } from '../lib/posix-path.mjs';

const isPlanStep = (line) => line.startsWith('board: ') && !line.startsWith('board: read prompts/moves/');

/** Where the page differs from its Board. A canvas film has no element whose camera can be measured. */
function planLines(pagePath, { probe, motion, sfx }) {
  const unmeasured = (motion.scripted && !motion.boxes) || motion.boxes?.canvas;
  const records = motionRecords(motion);
  return boardVerify(readBrief(pagePath), {
    cameraSpans: unmeasured ? null : cameraSpans(records), arrivals: timedArrivals(records, probe.speed?.arrivals ?? []), cues: sfx, dur: probe.length,
  });
}

/** The lines about the mix: its loudness, its peak, and the beds and effects that stand out. */
function soundLines(level) {
  const cues = level?.cues ?? [], beds = level?.beds ?? [];
  const sfx = cues.filter((c) => c.role === 'sfx');
  return {
    sfx, sound: soundLine(level?.I ?? null, undefined, level), peak: peakLine(level?.TP ?? null, level?.cues),
    balance: [...beds.map(bedLine), ...balanceLines(sfx)].filter(Boolean),
  };
}

function signatureOf(pagePath, motion) {
  const chosen = chosenSignature(pagePath), measured = measureMotion(motionRecords(motion));
  return { chosen, measured, line: pageAuthoring(pagePath)._clip ? '' : signatureLine(chosen, measured) };
}

/**
 * What a draft says about itself: { red, notes, rows, was, sync }. `red` is what the terminal shows (the red acceptance
 * rows, then the advice that no row covers); `notes` is every line, for out/<film>.dev.md. A window has no acceptance
 * table and no video checks: its text and motion advice is all red.
 */
async function draftReport(mp4, pagePath, { probe, level, motion, advice: blanks, whole, checks }) {
  const page = pageAdvice(pagePath, { probe, motion });
  const cameraOnly = cameraOnlyOf(motion);
  const video = { problems: [], items: [], measures: null, ...(whole && await videoChecks(mp4, pagePath, checks, probe, cameraOnly)) };
  const problems = mergeProblems(video.problems, page.text);
  const { sfx, sound, peak, balance } = soundLines(level);
  const plan = planLines(pagePath, { probe, motion, sfx });
  checks.put('fix-first', [...video.items, ...page.items, ...plan.filter(isPlanStep).map((l) => planItem(l.slice('board: '.length)))]);
  const hard = [...problems, sound, peak].filter(Boolean);
  const advice = [...blanks, ...draftAdvice(problems, sound, page.brief), ...(peak ? [peak] : []), ...balance, ...plan, ...page.lines];
  const { rows, was = null, sync = null } = whole ? await checks.time('acceptance', async () => draftAcceptance({ mp4, pagePath, probe, level, findings: motionFindings(pagePath, motion), video: video.measures, mode: checks.mode, cameraOnly, typing: typingSpans(probe.motionText ?? []) })) : { rows: null };
  const inRows = new Set(whole ? [...hard, ...textCollisionLines(probe.samples, probe.motionText), ...contrastLines(probe.contrast)] : []);
  const loose = advice.filter((l) => !inRows.has(l) && !NOTE_LINES.test(l)).map((l) => `advice: ${l}`);
  const table = rows ?? [];
  const fired = firedFor(readBrief(pagePath), firedRules([...motionFindings(pagePath, motion), ...layoutFindings(pagePath, probe), ...barFindings(pagePath, motion, probe)], hard, table));
  const signature = signatureOf(pagePath, motion);
  const red = [...table.filter((r) => r.status === 'advice').map(redLine), ...loose, ...firedLines(fired)];
  return { red, signature, fired, rows, was, sync, notes: { advice, taste: draftTasteLines(hard), signature: signature.line, fired: firedLines(fired, fired.length), rows: table } };
}

function writeDevNotes(mp4, { timing, advice, taste, signature, fired, rows }) {
  const file = path.resolve('out', `${nameOfFilm(mp4)}.dev.md`);
  const body = [`# ${nameOfFilm(mp4)} draft`, '', timing, '', '## Draft check', '', ...draftCheckLines(advice), '', '## Signature', '', signature, '', '## Rules behind the red rows', '', ...(fired.length ? fired : ['none']), '', '## Acceptance', '', ...(rows.length ? fullTable(rows) : ['not measured in this draft']), '', '## Taste', '', ...taste, ''];
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, body.join('\n'));
  return posixPath(path.relative(process.cwd(), file));
}

const nameOfFilm = (mp4) => path.basename(mp4, '.mp4').replace(/-draft.*$/, '');

/** The ground-hue advice of a draft: [] when the ground turns, the page waives it or the brief names no reference with a spec to point at. */
function groundHueAdvice(pagePath, shape) {
  if (isWaived(pageAuthoring(pagePath), GROUND_HUE, shape.perShot.find((p) => p.start)?.t0 ?? 0)) return [];
  const named = namedRef({ dir: refsDir(), briefText: readBrief(pagePath) ?? '' });
  const ground = named && refGround(refsDir(), named.id);
  const lines = groundHueLines(shape.perShot, shape.seconds, ground ? { id: named.id, ground } : null);
  return lines.length ? [...lines, waiverHint(GROUND_HUE)] : [];
}

/** The reference-range lines of a whole draft; only the overshoot line when the page has under two worlds; [] when the measure fails (advice must never stop a draft). */
async function rangeBlock(mp4, pagePath, r, fps, checks) {
  try {
    return await checks.time('range', async () => {
      const shape = measureDraftShape(mp4, r.probe?.worlds, fps);
      const overshoot = overshootPct(motionRecords(r.motion), r.probe?.speed?.arrivals);
      return shape ? [...rangeLines({ ...shape.values, overshoot_pct: overshoot }), ...groundHueAdvice(pagePath, shape)] : overshootLine(overshoot);
    });
  } catch (e) { console.error(`  no reference range: ${e.message}`); return []; }
}

export async function printDraft(mp4, pagePath, r, { checks, taste, next, opts, from }) {
  let look = '';
  if (opts.sidecars === false) look = `  only ${mp4} was written: a draft at a path outside out/ gets no key-frame sheet and no .meta.json`;
  else try { await checks.time('sheet', async () => { const { out, frames, fastest } = writeDraftSheet({ video: mp4, out: draftSheetPath(mp4), fps: opts.fps, from }); look = `  look: ${out} (frames at ${frames.join(', ')} s; fastest motion at ${fastest} s)`; }); } catch (e) { console.error(`  no key-frame sheet: ${e.message}`); }
  const whole = from === 0 && opts.durArg == null;
  const pixels = whole ? readPixelMotion(motionPath(defaultOut(pagePath, { final: false })), pagePath) : null;
  const report = await draftReport(mp4, pagePath, { ...r, probe: { ...r.probe, pixels }, whole, checks });
  const range = whole ? await rangeBlock(mp4, pagePath, r, opts.fps, checks) : [];
  checks.save();
  const timing = timeLine({ renderMs: r.renderMs, checks: checks.seconds() });
  const notes = writeDevNotes(mp4, { timing, ...report.notes });
  const checkSeconds = checks.seconds().reduce((a, [, s]) => a + s, 0).toFixed(1);
  appendRun(pagePath, devEvent({ file: path.resolve(mp4), tier: checks.mode, wallS: process.uptime(), phases: r.phases, shape: r.shape, checks: checks.seconds(), cache: checks.cache(), rows: report.rows, signature: report.signature.chosen, measured: report.signature.measured, fired: report.fired, worlds: r.probe?.worlds }));
  const head = report.rows ? summaryLine(report.rows, report.was) : `checks on this window: ${report.red.length} red`;
  console.log([timing, look, ...lensLines(r.probe?.lens, r.probe?.worlds), report.signature.line, soundSummary(r.level), ...report.red, ...range, ...(taste ? ['', ...report.notes.taste] : []), report.sync, `${head} · checks ${checkSeconds} s · details ${notes}${next ? ` · next: ${next}` : ''}`].filter((l) => l !== null && l !== '').join('\n'));
}
