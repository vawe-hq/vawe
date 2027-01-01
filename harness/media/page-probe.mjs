// What an open page says about itself before any frame is drawn: its motion, text, worlds and camera, and the advice read from them.
import fs from 'node:fs';
import path from 'node:path';
import { textCollisionLines } from '../lib/text-collision.mjs';
import { ideasAdvice } from '../lib/ideas.mjs';
import { recipeEchoLines } from '../lib/recipe-echo.mjs';
import { parseSignature } from '../../core/motion/signature.js';
import { barLint, boxMotion } from '../lib/bar-lint.mjs';
import { boardFindings, boardFilled, spectacleOf, lockedSpectacle, moveRows } from '../lib/board.mjs';
import { sampleBoxTracks, lintTimes } from '../lib/box-track.mjs';
import { parseBriefTables, readBrief, dropGuesses } from '../lib/brief-tables.mjs';
import { cameraOnlySpans } from '../lib/camera-moves.mjs';
import { cameraPlaneLine, sampleCameraPlanes } from '../lib/camera-plane.mjs';
import { canvasFilmAt, DOM_PICTURE_CHECKS, canvasFilmNote } from '../lib/canvas-film.mjs';
import { createChecks } from '../lib/check-runner.mjs';
import { readDecls, rulesWith } from '../lib/design-decls.mjs';
import { directionsLines } from '../lib/directions.mjs';
import { RULES, textProblems, briefLine, layoutTimes, textItems, frameUnitLines, hiddenTextLines } from '../lib/draft-check.mjs';
import { handoffAdvice } from '../lib/handoffs.mjs';
import { probeLayoutLint, namedText } from '../lib/layout-lint.mjs';
import { runMotionCollector, motionLint, unwaived, sightedRecords, lintLines, unseenMotionLines } from '../lib/motion-lint.mjs';
import { pageAuthoring } from '../lib/motion-stamp.mjs';
import { moveDocLines } from '../lib/move-docs.mjs';
import { pixelLint } from '../lib/pixel-motion.mjs';
import { adviceFor, findingsFor } from '../lib/plan-parts.mjs';
import { readRuns } from '../lib/runlog.mjs';
import { unchosenAdvice } from '../lib/signature.mjs';
import { slideshowTells, slideshowLines } from '../lib/slideshow.mjs';
import { beatAdvice } from '../lib/sound-read.mjs';
import { tailMoving } from '../lib/tail-motion.mjs';
import { TASTE_RULES } from '../lib/taste-steps.mjs';
import { contrastLines, unwaivedContrast, contrastItems } from '../lib/text-contrast.mjs';
import { worldRows } from '../lib/timeline.mjs';
import { typingSpans } from '../lib/typing-spans.mjs';
import { isWaived, waiverAdvice, waiverHint, waiverProblems } from '../lib/waivers.mjs';
import { videoMeasures } from './acceptance-run.mjs';
import { sampleText, sampleTextMotion, sampleLayout, sampleContrast, sampleSpec, sampleObjects, reviveObjects, readVideo, videoFindings } from './draft-check.mjs';
import { sampleLens } from './lens-probe.mjs';
import { sampleTail } from './tail-sample.mjs';
import { sampleWorlds } from './world-sample.mjs';
import { readPageMeta } from './page-open.mjs';
import { posixPath } from '../lib/posix-path.mjs';

export const motionRecords = (motion) => sightedRecords(motion) ?? motion.records;

// A page that paints in window.seek with no sampled boxes, or on a canvas, has no records that tell a camera move from an element move.
export const cameraOnlyOf = (motion) => (motion.scripted && !motion.boxes) || motion.boxes?.canvas ? [] : cameraOnlySpans(motionRecords(motion));

export const chosenSignature = (pagePath) => parseSignature(readPageMeta(pagePath, 'signature'));

export function motionFindings(pagePath, motion) {
  const boxes = motion.boxes;
  const records = motionRecords(motion);
  return unwaived(motionLint({ records, scripted: motion.scripted && !boxes }), pageAuthoring(pagePath));
}

export const layoutFindings = (pagePath, probe) => unwaived(probeLayoutLint(probe, namedText(readPageMeta(pagePath, 'message'), readBrief(pagePath))), pageAuthoring(pagePath));

/** The findings of `probe.pixels`, the motion file a draft of the whole film wrote; a code the element boxes already report is left to them. */
function pixelFindings(pagePath, motion, probe, taken) {
  if (!probe.pixels) return [];
  const decls = readDecls(pagePath);
  const shots = probe.worlds ? worldRows(probe.worlds) : null;
  return pixelLint(probe.pixels, { shots, camera: decls.camera, cameraReason: decls.cameraReason, boxes: motion.boxes ?? null }).filter((f) => !taken.has(f.code));
}

export function barFindings(pagePath, motion, probe) {
  const bar = barLint({ records: motionRecords(motion), boxes: probe.speed, text: probe.whole ? { samples: probe.samples, ctx: probe } : null, spectacle: lockedSpectacle(readBrief(pagePath), spectacleOf(fs.readFileSync(pagePath, 'utf8'))), film: { dur: probe.length, worlds: probe.worlds }, camera: readDecls(pagePath).camera, canvasDriven: Boolean(motion?.boxes?.canvas) });
  const taken = new Set([...bar, ...motionFindings(pagePath, motion)].map((f) => f.code));
  const all = [...bar, ...pixelFindings(pagePath, motion, probe, taken)].sort((a, b) => a.at - b.at);
  return findingsFor(readBrief(pagePath), unwaived(all, pageAuthoring(pagePath)));
}

const barAdvice = (pagePath, motion, probe) => barFindings(pagePath, motion, probe).flatMap((f) => [...lintLines([f]), waiverHint(f.code)]);

function motionAdvice(pagePath, motion) {
  const findings = motionFindings(pagePath, motion);
  if (!findings.length) return [];
  const out = [...lintLines(findings), waiverHint(findings[0].code)];
  if (motion.boxes?.canvas) out.push(`motion lint read element boxes over time; the motion inside ${motion.boxes.canvas} canvas (2D or WebGL) is out of its scope`);
  return out;
}

const seekLayout = (page) => (ms) => page.seek(ms / 1000, { layout: true });
const seekDrawn = (page) => (ms) => page.seek(ms / 1000);

/** The camera-plane line of a whole film (12 seeks), '' for a window (`whole` false). */
const cameraPlanesNote = async (page, dur, whole) => (whole ? cameraPlaneLine(await sampleCameraPlanes(page, lintTimes(dur, 12), seekLayout(page))) : '');

/**
 * The live page's motion records and text samples: what the draft check reads besides the video. `checks` (harness/lib/check-runner.mjs)
 * gates each probe by tier and caches it; the default runs every tier with no cache. `from` is the film second the
 * samples start at, and `whole` is false for a window, where the brief's spec rows (film-long times) are not read.
 */
export async function probePage(page, dur, pagePath, { checks: all = createChecks({ pagePath, mode: 'full', cache: false }), from = 0, whole = true, length = dur } = {}) {
  const window = { from, dur };
  const canvasFilm = await canvasFilmAt(page, lintTimes(dur, 5).map((t) => +(from + t).toFixed(4)), seekLayout(page));
  const checks = canvasFilm ? { ...all, run: (check, fn, settings) => (DOM_PICTURE_CHECKS.has(check) ? null : all.run(check, fn, settings)) } : all;
  const tables = dropGuesses(parseBriefTables(readBrief(pagePath))).set;
  const found = await checks.run('motion', () => runMotionCollector(page), window);
  const boxes = found?.scripted ? await checks.run('box-motion', () => sampleBoxTracks(page, lintTimes(dur), 'visible'), window) : undefined;
  const speed = boxes ? boxMotion(boxes) : await checks.run('speed', async () => boxMotion(await sampleBoxTracks(page, lintTimes(dur).map((t) => +(from + t).toFixed(4)), 'visible')), window);
  const text = await checks.run('text', () => sampleText(page, dur, seekLayout(page), from), window);
  const motionText = await checks.run('text-motion', () => sampleTextMotion(page, dur, seekLayout(page), from), window);
  const worlds = whole ? await checks.run('worlds', () => sampleWorlds(page, dur, seekLayout(page)), window) : null;
  const tail = whole ? await checks.run('tail', () => sampleTail(page, dur, seekLayout(page)), window) : null;
  const contrast = await checks.run('contrast', () => sampleContrast(page, text.samples, seekDrawn(page)), window);
  const layout = await checks.run('layout', () => sampleLayout(page, layoutTimes(text.samples, window), seekLayout(page)), window);
  const lens = whole ? await checks.run('lens', () => sampleLens(page, dur, seekDrawn(page)), window) : null;
  const cameraPlanes = await cameraPlanesNote(page, dur, whole);
  const specKey = { tables, dur };
  const spec = whole ? await checks.run('spec', () => sampleSpec(page, tables, seekLayout(page), dur, { objects: false }), specKey) : null;
  const objects = spec && tables.objects.length ? reviveObjects(await checks.run('objects', () => sampleObjects(page, tables, spec, dur), specKey)) : undefined;
  return { motion: { ...found, ...(boxes ? { boxes } : {}) }, probe: { ...text, length, canvasFilm, cameraPlanes, motionText: motionText?.samples, whole, speed, contrast, layout, worlds, tail, lens, spec: spec && { ...spec, objects: objects ?? null } } };
}

/** The cut-off-beat advice of a page with a music bed; [] for a window, a waiver with its reason, no bed, or a bed that cannot be read (advice must never stop a draft). */
function beatLines(pagePath, worlds, authoring) {
  if (!worlds || isWaived(authoring, 'cut-off-beat')) return [];
  try { return beatAdvice(pagePath, worlds).flatMap((l) => [l, waiverHint('cut-off-beat')]); } catch (e) { return [`cut-off-beat: the music bed was not read: ${e.message}`]; }
}

/** The slideshow tells a draft shows without a video (entrances, exits, world spans); [] for a window or a waiver naming the code. */
function slideshowAdvice(pagePath, motion, probe, authoring) {
  if (!probe.worlds) return [];
  const { tells } = slideshowTells({ worlds: worldRows(probe.worlds), records: sightedRecords(motion) });
  const live = tells.filter((t) => !isWaived(authoring, 'slideshow', t.at[0]));
  return (live.length ? [...slideshowLines({ score: live.length, of: 10, tells: live }), waiverHint('slideshow')] : []);
}

/** The waiver count line and the "fix first" lines, from the rules the earlier drafts of this film fired. */
const earlierWaiverAdvice = (pagePath, authoring) => waiverAdvice(authoring, readRuns(pagePath).filter((e) => e.cmd === 'dev' && Array.isArray(e.rules_fired)).map((e) => e.rules_fired.map((f) => f.id)), TASTE_RULES);

/** The advice lines read from the probed page alone (text, motion, slideshow, bar and layout lint), waivers applied; no brief line and no video. */
export function probeAdvice(pagePath, { probe, motion }) {
  const authoring = pageAuthoring(pagePath);
  const contrast = contrastLines(unwaivedContrast(probe.contrast, authoring));
  return [...(probe.canvasFilm ? [canvasFilmNote()] : []), ...(probe.cameraPlanes ? [probe.cameraPlanes] : []), ...waiverProblems(authoring), ...earlierWaiverAdvice(pagePath, authoring), ...frameUnitLines(probe.samples, probe), ...hiddenTextLines(probe.hidden), ...textCollisionLines(probe.samples, probe.motionText), ...contrast, ...unseenMotionLines(motion), ...motionAdvice(pagePath, motion), ...slideshowAdvice(pagePath, motion, probe, authoring), ...barAdvice(pagePath, motion, probe), ...lintLines(layoutFindings(pagePath, probe))];
}

/** The draft-check advice that needs the live page but no video: { text, brief, lines }, waivers applied. */
export function pageAdvice(pagePath, { probe, motion }) {
  const authoring = pageAuthoring(pagePath);
  const brief = readBrief(pagePath);
  const dir = posixPath(path.relative(process.cwd(), path.dirname(path.resolve(pagePath))));
  const directions = directionsLines(brief, dir).filter((l) => !(l.startsWith('attractor:') && isWaived(authoring, 'attractor', /^attractor: direction (\w+)/.exec(l)?.[1] ?? null)));
  const textCtx = { ...probe, rules: rulesWith(readDecls(pagePath), RULES) };
  const board = boardFindings(brief, spectacleOf(fs.readFileSync(pagePath, 'utf8')));
  const moveDocs = moveDocLines(brief);
  return {
    text: textProblems(probe.samples, textCtx),
    items: [...contrastItems(unwaivedContrast(probe.contrast, authoring)), ...textItems(probe.samples, textCtx), ...board.map((b) => b.item)],
    brief: authoring._clip || isWaived(authoring, 'no-brief') ? null : briefLine(brief),
    lines: adviceFor(brief, [...probeAdvice(pagePath, { probe, motion }), ...directions, ...recipeEchoLines(brief),
      ...board.map((b) => `board: ${b.text}`), ...(isWaived(authoring, 'transitions') || boardFilled(brief ?? '') !== true ? [] : handoffAdvice(moveRows(brief)).flatMap((l) => [l, waiverHint('transitions')])), ...ideasAdvice(brief, authoring), ...moveDocs,
      ...beatLines(pagePath, probe.worlds, authoring),
      ...(authoring._clip || isWaived(authoring, 'signature-unchosen') ? [] : unchosenAdvice(chosenSignature(pagePath)))]),
  };
}

/** { problems, measures } of the draft video from one read (stills, held worlds, blank runs, tail tiles, smoothness), or null when ffmpeg fails. */
export async function videoChecks(mp4, pagePath, checks, probe = {}, cameraOnly = []) {
  const typing = typingSpans(probe.motionText ?? []);
  const authoring = pageAuthoring(pagePath);
  const shots = dropGuesses(parseBriefTables(readBrief(pagePath))).set.shots;
  const page = { worlds: probe.worlds, tailMoving: tailMoving(probe.tail), canvasFilm: Boolean(probe.canvasFilm), cameraOnly, typing };
  try {
    return await checks.run('video', () => { const read = readVideo(mp4); return { ...videoFindings(read, authoring, page), measures: videoMeasures(read, authoring, shots, page.tailMoving, page.worlds, cameraOnly, typing) }; }, { authoring, shots, page });
  } catch (e) { console.error(`  video not read: ${e.message}`); return null; }
}
