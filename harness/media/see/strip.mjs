// `vawe frame`: the frames through one moment of a film, as ONE grid, with the motion numbers of that window.
// The frames come from runShot (--shot), the one extractor; this file picks the windows and reads the energy.
import path from 'node:path';
import { computeEnergy, die, HOLD_FLOOR, probeVideo } from './core.mjs';
import { runShot } from './compare.mjs';
import { cutHolds, energyLines, holdLine, holdsSummary, motionLines, motionRead, spreadIndexes, stripFpsProblem, stripWindow, transitionLine, windowNote } from './strip-math.mjs';
import { parseFpsArg, resolveStripRate } from './pacing.mjs';
import { resolveInput } from './input.mjs';
import { numbered, outTarget } from '../../lib/out-target.mjs';
import { printPops } from './pops.mjs';

/** The seconds of the cuts of a page or mp4, for `vawe frame --vs --at cuts`. */
export async function cutSeconds(input) {
  const { cuts } = await resolveInput(input);
  return (await cuts()).map((c) => +c.at.toFixed(2));
}

function stripOne(video, outRoot, energy, { at, span, fps, file }, dur) {
  const { from, to } = stripWindow(at, span, dur);
  const { gridPaths } = runShot(video, outRoot, from, to, fps, { energy, quiet: true, file });
  return { from, to, note: windowNote(at, span, { from, to }, dur), gridPaths, read: motionRead(energy, from, to, HOLD_FLOOR) };
}

function printStrip(title, r, rate, { compact, energy }) {
  console.log(`\n${title}`);
  for (const p of r.gridPaths) console.log(`  ${p}`);
  if (r.note) console.log(`  ${r.note}`);
  console.log(`  window ${r.from.toFixed(2)}-${r.to.toFixed(2)} s, ${rate.fps} fps (${rate.reason}), frames every ${(1 / rate.fps).toFixed(3)} s, left to right, top to bottom`);
  for (const l of energyLines(energy, r.from, r.to, { compact })) console.log(`  ${l}`);
  for (const l of motionLines(r.read, HOLD_FLOOR)) console.log(`  ${l}`);
}

/** Runs `vawe frame`: one grid at `opts.at`, or one per cut with `opts.cuts`. Prints the absolute path of each grid and the motion numbers. */
export async function runStrip(input, opts) {
  const found = await resolveInput(input);
  if (found.draftMissing) die(`no draft of ${input} yet: run bin/vawe dev ${found.page} first (it writes ${found.video}), then repeat`);
  if (found.draftOld) console.log(`note: ${found.video} is older than ${found.page}; run bin/vawe dev ${found.page} for the current page`);
  const { dur, fps: sourceFps } = probeVideo(found.video);
  const fpsSpec = parseFpsArg(opts.fps);
  if (fpsSpec.error) die(fpsSpec.error);
  const fpsProblem = fpsSpec.mode === 'fixed' ? stripFpsProblem(fpsSpec.fps, sourceFps) : null;
  if (fpsProblem) die(fpsProblem);
  const energy = computeEnergy(found.video);
  const target = outTarget(opts.out);
  const outRoot = target?.dir ?? path.resolve(path.join('out', 'strip', found.name));
  const spanArg = opts.spanExplicit ? opts.span : undefined;
  if (!opts.cuts) {
    const rate = resolveStripRate({ fpsArg: fpsSpec, spanArg, energy, at: opts.at, dur, sourceFps, floor: HOLD_FLOOR });
    printStrip(`strip of ${found.video} at ${opts.at.toFixed(2)} s`, stripOne(found.video, outRoot, energy, { at: opts.at, span: rate.span, fps: rate.fps, file: target?.file }, dur), rate, { compact: false, energy });
    return;
  }
  const cuts = await found.holdCuts();
  const kept = spreadIndexes(cuts.length, opts.limit);
  const keptNote = kept.length < cuts.length ? `; ${kept.length} kept, spread over the film (--limit ${opts.limit})` : '';
  const spanLabel = spanArg != null ? `${spanArg} s` : 'pacing-matched';
  console.log(`${cuts.length} cut${cuts.length === 1 ? '' : 's'} in ${found.video}, one strip each (${spanLabel} centred on the cut)${keptNote}`);
  const holds = cutHolds(energy, cuts, HOLD_FLOOR);
  for (const [n, i] of kept.entries()) {
    const c = cuts[i];
    const cutSpan = c.end > c.start ? c.end - c.start : null;
    const rate = resolveStripRate({ fpsArg: fpsSpec, spanArg, energy, at: c.at, dur, cutSpan, sourceFps, floor: HOLD_FLOOR });
    printStrip(`${i + 1}. ${c.from} to ${c.to}, cut at ${c.at.toFixed(2)} s`, stripOne(found.video, outRoot, energy, { at: c.at, span: rate.span, fps: rate.fps, file: target?.file && numbered(target.file, n + 1, kept.length) }, dur), rate, { compact: true, energy });
    console.log(`  ${holdLine(holds[i])}`);
    const change = transitionLine(c);
    if (change) console.log(`  ${change}`);
  }
  console.log(`\n${holdsSummary(holds).join('\n')}`);
  if (found.page) await printPops(found, { dur, fps: sourceFps, cuts, outRoot });
}
