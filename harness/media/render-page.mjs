// Renders one HTML page to one mp4 with the Rust engine, then mixes in the page's own sound.
//
//   node harness/media/render-page.mjs <page.html> [out.mp4] [flags]     (USAGE below lists the flags)
//
// The default is a DRAFT: half size, 30 fps, no motion blur, with the page's <audio> mixed in and advice about the film printed after it.
// --from and --to cut a silent window out of it. --final is what `vawe ship` runs: full size, 60 fps, the whole page, up to 16 blended
// subframes a frame, and a small web copy beside the master.
//
// The canvas is the page's <meta name="aspect"> (else 16:9) or --aspect. The CSS viewport is always the full size of the aspect, so a draft
// lays out exactly as the final does and only its pixels are fewer (page-open.mjs resolveFrame).
import fs from 'node:fs';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { ASPECTS } from '../../core/layout/aspects.js';
import { adviceBlock, errorLine } from '../lib/advice.mjs';
import { pageDigest } from '../lib/approval.mjs';
import { createChecks } from '../lib/check-runner.mjs';
import { drewNothingHint, ensurePageFonts, missingFontsLine } from '../lib/ensure-fonts.mjs';
import { EXIT, ExitError, exitCodeOf, fail } from '../lib/exit-codes.mjs';
import { isMain } from '../lib/is-main.mjs';
import { lengthLines } from '../lib/length-line.mjs';
import { createLiveTracker } from '../lib/live-preview.mjs';
import { motionStampFresh, pageAuthoring, referenceFor } from '../lib/motion-stamp.mjs';
import { writesSidecars } from '../lib/out-target.mjs';
import { pageProblemLines } from '../lib/page-errors.mjs';
import { aspectOverride, pageQuery } from '../lib/page-params.mjs';
import { createPhaseTimer } from '../lib/phase-timer.mjs';
import { motionPath } from '../lib/pixel-motion.mjs';
import { metaPath, writeRenderMeta } from '../lib/render-meta.mjs';
import { takeRenderSlot } from '../lib/render-slots.mjs';
import { REPO_ROOT } from '../lib/repo-server.mjs';
import { devFailedEvent, shipEvent } from '../lib/run-events.mjs';
import { appendRun, filmKeyOf, readRuns } from '../lib/runlog.mjs';
import { silentProblem } from '../lib/silent-film.mjs';
import { failedShipLine, finalFailedLine, lastFailedShip } from '../lib/ship-status.mjs';
import { voiceOf, worldRows } from '../lib/timeline.mjs';
import { treeSignature } from '../lib/tree-signature.mjs';
import { noteVerb } from '../lib/verb-log.mjs';
import { isWaived, waiverHint } from '../lib/waivers.mjs';
import { WORK } from '../lib/workspace.mjs';
import { printDraft } from './draft-report.mjs';
import { encodeWebCopy, runEngineRender } from './engine-encode.mjs';
import { frameProblems, oneFlatColour, parseBlankRanges, probeStats } from './frame-problems.mjs';
import { defaultOut, proresOut, webOut } from './out-paths.mjs';
import { measureMixLevel, mixAndMux, readPageAudio } from './page-audio.mjs';
import { DurationError, lockPageLength, resolveLength, statedLength } from './page-duration.mjs';
import { initScript, openPage, pageParams, readPageMeta, resolveFrame } from './page-open.mjs';
import { probePage } from './page-probe.mjs';
import { readPageVideos } from './page-video.mjs';
import { posixPath } from '../lib/posix-path.mjs';

const FINAL_BLUR = 16;

/** Problems of the page itself, one line each: the CLI prints every one as `error: <line>`. */
export class InvariantError extends ExitError {
  constructor(problems, exitCode = EXIT.CONTRACT) { super(exitCode, problems.join('\n')); this.problems = problems; }
}

/** What the pixels of a render depend on: the bytes of the page folder and core/, and the render settings. A touch or a checkout keeps the key. */
export function renderKey({ pagePath, frame, frames, fps, from, blur, final = false, query = pageQuery() }) {
  const files = [path.dirname(path.resolve(pagePath)), path.join(REPO_ROOT, 'core')];
  return createHash('sha1').update(JSON.stringify([treeSignature(files, { content: true }), path.resolve(pagePath), frame, frames, fps, from, blur, final, query])).digest('hex').slice(0, 16);
}

/** The brief.md next to a page states the length and aspect the film was asked for: a line when the page drifted from an answered one. */
export function briefProblems(pagePath) {
  const briefPath = path.join(path.dirname(path.resolve(pagePath)), 'brief.md');
  if (!fs.existsSync(briefPath)) return [];
  const brief = fs.readFileSync(briefPath, 'utf8');
  const answered = (key) => brief.match(new RegExp(`^- ${key}:\\s*([^\\n]*)$`, 'im'))?.[1];
  const line = (key) => { const v = answered(key); return v && !v.includes('[unanswered') ? v : null; };
  const wantLength = Number(line('length')?.match(/^([\d.]+)\s*s\b/)?.[1]);
  const wantAspect = line('aspect')?.match(/^\d+:\d+/)?.[0];
  const haveLength = statedLength(fs.readFileSync(pagePath, 'utf8')) ?? 0;
  const haveAspect = readPageMeta(pagePath, 'aspect') || '16:9';
  const lengthDrift = wantLength > 0 && haveLength !== 'auto' && haveLength !== wantLength;
  const aspectDrift = wantAspect && haveAspect !== wantAspect;
  if (!lengthDrift && !aspectDrift) return [];
  return [`brief: ${wantLength > 0 ? wantLength : haveLength} s ${wantAspect || haveAspect}; page: ${haveLength} s ${haveAspect}`];
}

/** A page whose folder declares a reference (`reference.json`) renders a final only after its motion match passed for the page as it is now, or with a waiver in the page. */
export function assertFinalReady(pagePath) {
  const ref = referenceFor(pagePath);
  if (!ref || motionStampFresh(pagePath)) return;
  const code = 'unverified-final';
  if (isWaived(pageAuthoring(pagePath), code)) return;
  throw new ExitError(EXIT.REFUSED, `${pagePath}: FINAL render refused, no passing required-motion-match for this page's current `
    + `content. Run: vawe critique ${pagePath} --ref ${ref}\n`
    + `Waivable only in the page: ${waiverHint(code)}`);
}

/** Why this whole film is silent when nobody asked for that, or null. A final of such a film is refused. */
function silenceOf({ pagePath, frame, whole, final }, sound, { audio }) {
  if (audio === false || frame.layer || !whole) return null;
  const briefPath = path.join(path.dirname(path.resolve(pagePath)), 'brief.md');
  const brief = fs.existsSync(briefPath) ? fs.readFileSync(briefPath, 'utf8') : null;
  const problem = silentProblem({ specs: sound?.specs, authoring: pageAuthoring(pagePath), brief });
  if (final && problem) throw new ExitError(EXIT.REFUSED, `${pagePath}: ${problem}`);
  return problem;
}

async function assertProblems(page) {
  const times = await page.evaluate(() => (window.__vaweAsserts || []).map((a) => a.t));
  const problems = [];
  for (const [i, t] of times.entries()) {
    await page.seek(t);
    const problem = await page.evaluate(async (k) => {
      const a = window.__vaweAsserts[k];
      try { return (await a.fn()) ? null : `assert at ${a.t} s failed: ${a.message}`; } catch (e) { return `assert at ${a.t} s threw (${e.message}): ${a.message}`; }
    }, i);
    if (problem) problems.push(problem);
  }
  return problems;
}

/** { sound, problems }: the page's <audio> as mix specs, null for a page with no <audio> or <video>. */
async function readSound(page, pagePath, duration) {
  if (!(await page.evaluate(() => document.querySelector('audio, video') !== null))) return { sound: null, problems: [] };
  try { return { sound: await readPageAudio(page, { pagePath, duration }), problems: [] }; } catch (e) { return { sound: null, problems: String(e.message).split('\n') }; }
}

async function readClips(page, pagePath) {
  const { clips, warnings, problems } = await readPageVideos(page, pagePath);
  if (warnings.length) console.error(adviceBlock(warnings).join('\n'));
  if (problems.length) throw new InvariantError(problems.map((p) => `${pagePath}: ${p}`));
  return clips;
}

/** What the open page gives before its frames are drawn: { clips, sound, probe, motion }. Throws InvariantError on a broken page. */
async function readPage(job, { checks, phases }) {
  const { pagePath, frame, length, dur, from, whole } = job;
  const { page, close } = await phases.time('load', () => openPage(pagePath, frame));
  try {
    const { clips, sound } = await phases.time('load', async () => {
      const found = await readClips(page, pagePath);
      // A layer has no sound, and the worlds it hides would leave every data-on="world:<id>" cue unresolved.
      const read = frame.layer ? { sound: null, problems: [] } : await readSound(page, pagePath, length.seconds);
      const problems = [...await pageProblemLines(page, pagePath), ...read.problems, ...await assertProblems(page)];
      if (problems.length) throw new InvariantError([...problems, missingFontsLine(REPO_ROOT, pagePath)].filter(Boolean));
      return { clips: found, sound: read.sound };
    });
    const { motion = null, probe = null } = checks ? await probePage(page, dur, pagePath, { checks, from, whole, length: length.seconds }) : {};
    return { clips, sound, motion, probe };
  } finally { await close(); }
}

function engineArgs(job, { video, workDir, opts }) {
  const { pagePath, frame, length, dur, from, whole, fps, blur, final } = job;
  const init = path.join(workDir, 'init.js');
  fs.writeFileSync(init, initScript(frame));
  return [path.resolve(pagePath), '--out', video, '--root', REPO_ROOT, '--init', init, '--size', `${frame.outWidth}x${frame.outHeight}`, '--aspect', frame.aspect,
    '--fps', String(fps), '--blur', String(blur), '--from', String(from), '--to', String(+(from + dur).toFixed(4)), '--duration', String(length.seconds),
    ...pageParams().flatMap((p) => ['--param', p]),
    frame.layer ? '--alpha' : final ? '--final' : opts.small ? '--small' : '--draft',
    ...(opts.master === 'prores' ? ['--prores'] : []),
    ...(opts.checks && whole ? ['--motion', path.resolve(motionPath(defaultOut(pagePath, { final: false })))] : []),
    ...(opts.workers ? ['--workers', String(opts.workers)] : []),
    ...(opts.profile ? ['--timings'] : [])];
}

/** The advice about flat frames of a rendered video. A missing frame is a broken file and throws. */
function checkFrames(video, { pagePath, frame, frames, fps, from, whole }) {
  const stats = probeStats(video);
  const oneColour = !frame.layer && whole && Boolean(oneFlatColour(stats));
  const lines = frameProblems(stats.map((s) => s.flat), {
    frames, fps, from, declared: parseBlankRanges(fs.readFileSync(pagePath, 'utf8')), oneColour, hint: oneColour ? drewNothingHint(REPO_ROOT, pagePath) : '',
  });
  const broken = lines.filter((l) => !l.includes(' blank;'));
  if (broken.length) throw new InvariantError(broken);
  return lines;
}

/** Puts a finished video at `out`, with the page's sound when there is one. The mix lands in the work folder first, so `out` is never half a file. */
async function place(video, out, { sound, dur }) {
  if (!sound) return fs.renameSync(video, out);
  const mixed = `${video}.mixed${path.extname(out)}`;
  await mixAndMux({ specs: sound.specs, duration: dur, video, out: mixed, loudness: sound.loudness });
  fs.renameSync(mixed, out);
}

function sidecar(job, { digest, sound, mixed, clips, probe }) {
  const { frame, fps, final, length, from, dur } = job;
  return {
    pageDigest: digest, renderKey: renderKey(job), final, fps, width: frame.outWidth, height: frame.outHeight, duration: length.seconds, from, to: +(from + dur).toFixed(4),
    worlds: probe?.worlds ? worldRows(probe.worlds).map(({ id, start, end }) => ({ id, start, end })) : [],
    clips, audio: { mixed, loudness: sound?.loudness ?? null, cues: (sound?.specs ?? []).map((s) => ({ voice: voiceOf(s), role: s.role, at: s.at, gain: s.gain })) },
    createdAt: new Date().toISOString(),
  };
}

/** The settings of one render, checked: the canvas, the length and the frames it takes. */
async function planRender(pagePath, opts) {
  const { fps = 30, blur = 1, durArg = null, from = 0, final = false, layer = null } = opts;
  if (!fs.existsSync(pagePath)) throw new ExitError(EXIT.IO, `no such file: ${pagePath}`);
  if (layer && !final) throw new ExitError(EXIT.USAGE, 'a layer render is a final: pass final: true');
  if (opts.audio && from > 0) throw new ExitError(EXIT.USAGE, '--audio needs a render from 0: the mix has no offset');
  const canvas = resolveFrame(pagePath, { ...opts, fps });
  const length = await resolveLength(pagePath, canvas).catch((e) => { throw e instanceof DurationError ? new ExitError(EXIT.CONTRACT, e.message) : e; });
  const dur = durArg ?? Math.max(0, length.seconds - from);
  if (!(dur > 0)) throw new ExitError(EXIT.CONTRACT, `${pagePath}: no duration (add <meta name="duration" content="<seconds>"> or pass --dur/--to)`);
  const frames = Math.round(dur * fps);
  if (!(frames > 0)) throw new ExitError(EXIT.CONTRACT, `${pagePath}: ${dur}s at ${fps}fps rounds to 0 frames`);
  const frame = { ...canvas, duration: length.seconds, ...(layer ? { layer } : {}) };
  return { pagePath, frame, length, dur, from, whole: from === 0 && durArg == null, frames, fps, blur, final };
}

function startTracker({ pagePath, fps, from, dur, frames }) {
  const tracker = createLiveTracker({ film: filmKeyOf(pagePath), page: path.relative(WORK, path.resolve(pagePath)).split(path.sep).join('/'), root: WORK, fps, from, dur, totalFrames: frames });
  tracker.start();
  return tracker;
}

function progressPrinter(on, total) {
  if (!on) return { show() {}, clear() {} };
  return { show: (done) => process.stdout.write(`\r  rendering ${done}/${total} frame(s)...`), clear: () => process.stdout.write(`\r${' '.repeat(48)}\r`) };
}

/** Draws every frame into `video`. Resolves with what the engine printed; a failure carries `progress` (0 to 1). */
async function drawFrames(job, { video, workDir, opts, tracker }) {
  const printer = progressPrinter(opts.progress, job.frames);
  let done = 0;
  const onFrames = (n) => { done = n; printer.show(n); tracker?.onFrames(n); };
  try { return await runEngineRender(engineArgs(job, { video, workDir, opts }), { onFrames }); } catch (e) { throw Object.assign(e, { progress: done / job.frames }); } finally { printer.clear(); }
}

/**
 * Renders `pagePath` to `outPath`. opts: aspect, w, h (output pixels), fps (30), final (false), blur (1, the most subframes blended into a
 * frame), from (0), durArg (seconds from `from`, default to the end), audio (default: a whole render has sound, a window has none), small,
 * master ('prores' writes a second master), workers, progress, profile, checks (createChecks: probe the page and advise), sidecars (true),
 * onMaster(result) before the web copy, and layer ({ css, noText } of page-layer.js layerCss: a final .mov with alpha and no sound).
 * Resolves with { length, frames, dur, renderMs, audio, advice, phases, shape, probe, motion, level, profile, web, prores }.
 */
export async function renderPage(pagePath, outPath, opts = {}) {
  const job = await planRender(pagePath, opts);
  const digest = pageDigest(pagePath);
  const phases = createPhaseTimer();
  const startS = process.uptime();
  const slot = await phases.time('slot', () => takeRenderSlot({ kind: process.env.VAWE_RENDER_KIND || (job.final ? 'final' : 'draft'), who: filmKeyOf(pagePath) }));
  noteVerb({ slotWaitS: phases.seconds('slot') });
  fs.rmSync(metaPath(outPath), { force: true });
  const workDir = fs.mkdtempSync(`${path.resolve(outPath)}.work-`);
  const clean = () => fs.rmSync(workDir, { recursive: true, force: true });
  process.once('exit', clean);
  const tracker = opts.sidecars === false || opts.layer ? null : startTracker(job);
  try {
    const result = await renderInto(job, { outPath, workDir, opts, phases, startS, tracker, digest });
    tracker?.done(outPath);
    return result;
  } catch (e) {
    tracker?.fail(e.message);
    throw e;
  } finally {
    process.off('exit', clean);
    clean();
    slot.release();
  }
}

async function renderInto(job, { outPath, workDir, opts, phases, startS, tracker, digest }) {
  const { pagePath, frame, length, dur, whole, frames, fps, final } = job;
  const { clips, sound, probe, motion } = await readPage(job, { checks: opts.checks, phases });
  if (opts.audio && !sound) throw new ExitError(EXIT.USAGE, `${pagePath}: --audio given but the page has no <audio> element`);
  const silence = silenceOf(job, sound, opts);
  const video = path.join(workDir, frame.layer ? 'film.mov' : 'film.mp4');
  const said = await phases.time('render', () => drawFrames(job, { video, workDir, opts, tracker }));
  const advice = await phases.time('verify', async () => checkFrames(video, job));

  const mix = { sound: !frame.layer && (opts.audio ?? whole) ? sound : null, dur };
  const placed = (from, out) => phases.time('audio', () => place(from, out, mix)).catch((e) => { throw Object.assign(e, { stage: 'audio mux', progress: 1 }); });
  await placed(video, outPath);
  const mixed = Boolean(mix.sound);
  const seconds = Object.fromEntries(['slot', 'load', 'render', 'verify', 'audio'].map((name) => [name, phases.seconds(name)]));
  const result = {
    length, frames, dur, renderMs: seconds.render * 1000, audio: mixed, silence, advice, probe, motion, profile: said.split('\n'),
    phases: { start: startS, ...seconds }, shape: { frames, fps, width: frame.outWidth, height: frame.outHeight, durS: dur },
  };
  if (opts.sidecars !== false) writeRenderMeta(outPath, sidecar(job, { digest, sound, mixed, clips, probe }));
  opts.onMaster?.(result);

  const web = final && !frame.layer ? webOut(outPath) : null;
  if (web) {
    const copy = path.join(workDir, 'web.mp4');
    encodeWebCopy(outPath, copy);
    await placed(copy, web);
  }
  const prores = opts.master === 'prores' && !frame.layer ? proresOut(outPath) : null;
  if (prores) await placed(proresOut(video), prores);
  const asWritten = opts.checks && whole && !mixed && sound && sound.loudness === null;
  const level = asWritten ? await opts.checks.run('sound', () => measureMixLevel({ specs: sound.specs, duration: dur })) : null;
  return { ...result, level, web, prores };
}

const USAGE = 'usage: node harness/media/render-page.mjs <page.html> [out.mp4] [--aspect W:H|all] [--fps N] [--from s] [--dur s | --to s] [--blur N] '
  + '[--w px] [--h px] [--workers N] [--final] [--master prores] [--silent | --audio] [--small] [--profile] [--fast | --full] [--taste] [--lock-length] [--next cmd]';
const VALUE_FLAGS = new Set(['--aspect', '--fps', '--from', '--dur', '--to', '--blur', '--w', '--h', '--workers', '--master', '--next']);

/** Refuses the flag pairs that contradict each other. */
function checkArgs({ pagePath, outArg, final, master, aspect, hasMaster }) {
  if (!pagePath) throw new ExitError(EXIT.USAGE, USAGE);
  if (hasMaster && master !== 'prores') throw new ExitError(EXIT.USAGE, `unknown --master ${master}; valid: prores`);
  if (master && !final) throw new ExitError(EXIT.USAGE, '--master needs --final (a draft has no master)');
  if (aspect === 'all' && outArg) throw new ExitError(EXIT.USAGE, '--aspect all writes one file per aspect: leave out the output path');
}

function readArgs(argv) {
  const has = (name) => argv.includes(name);
  const flag = (name) => (has(name) ? argv[argv.indexOf(name) + 1] : undefined);
  const number = (name) => (flag(name) === undefined ? undefined : Number(flag(name)));
  const [pagePath, outArg] = argv.filter((a, i) => !a.startsWith('--') && !VALUE_FLAGS.has(argv[i - 1]));
  const final = has('--final'), master = flag('--master'), aspect = flag('--aspect');
  checkArgs({ pagePath, outArg, final, master, aspect, hasMaster: has('--master') });
  const from = final ? 0 : number('--from') ?? 0;
  const to = number('--to');
  return {
    pagePath, outArg, final, aspect, byJob: has('--job'), taste: has('--taste'), next: flag('--next'), lockLength: has('--lock-length'),
    tier: has('--full') ? 'full' : has('--fast') ? 'fast' : 'draft',
    render: {
      final, master, from, durArg: final ? null : to !== undefined ? to - from : number('--dur') ?? null,
      fps: number('--fps') ?? (final ? 60 : 30), blur: number('--blur') ?? (final ? FINAL_BLUR : 1),
      w: number('--w'), h: number('--h'), workers: number('--workers'),
      audio: has('--silent') ? false : has('--audio') ? true : undefined, small: has('--small'), profile: has('--profile'),
      progress: has('--progress') || (final && Boolean(process.stdout.isTTY)),
    },
  };
}

const firstProblem = (e) => String((e.problems ?? [e.message])[0]).split('\n')[0];

// The ship job reads the failed line back from this render's log and logs the ship event itself (--job).
function reportFailure(args, e) {
  const { pagePath, final, byJob } = args;
  const known = e instanceof ExitError;
  for (const p of e.problems ?? [known ? e.message : e.stack]) console.error(errorLine(p));
  if (!final) { appendRun(pagePath, devFailedEvent({ reason: firstProblem(e), wallS: process.uptime() })); return; }
  const page = posixPath(path.relative(process.cwd(), path.resolve(pagePath)));
  const failure = { pct: Math.floor(100 * (e.progress ?? 0)), reason: `${e.stage ? `${e.stage}: ` : ''}${firstProblem(e)}`, page };
  console.error(finalFailedLine(failure.pct, failure.reason));
  if (!byJob) appendRun(pagePath, shipEvent({ verdict: 'failed', renderS: process.uptime(), failure }));
}

const megabytes = (file) => `${(fs.statSync(file).size / 1e6).toFixed(1)} MB`;

const masterLine = (outPath, { blur, from }, r) => `✓ ${outPath}: ${r.frames} frame(s) at ${r.shape.fps}fps, ${r.shape.width}x${r.shape.height}, `
  + `${from}s-${(from + r.dur).toFixed(2)}s${blur > 1 ? `, blur up to ${blur}` : ''}${r.audio ? ', audio mixed' : ''}, rendered in ${(r.renderMs / 1000).toFixed(1)} s`;

async function renderAspect(aspect, args) {
  const { pagePath, outArg, final } = args;
  const { from, durArg } = args.render;
  const outPath = outArg || defaultOut(pagePath, { aspect, suffixAspect: args.aspect === 'all', final, from, to: durArg != null ? from + durArg : null });
  const opts = {
    ...args.render, aspect,
    checks: final ? undefined : createChecks({ pagePath, mode: args.tier }),
    sidecars: final || writesSidecars(outPath),
    onMaster: final ? (r) => console.log(masterLine(outPath, args.render, r)) : undefined,
  };
  fs.mkdirSync(path.dirname(path.resolve(outPath)), { recursive: true });
  const r = await renderPage(pagePath, outPath, opts);
  if (!final) console.log([...lengthLines(r.length, pagePath), masterLine(outPath, opts, r)].join('\n'));
  if (args.lockLength) console.log(lockPageLength(pagePath, r.length));
  if (r.web) console.log(`  web copy: ${r.web} (${megabytes(r.web)}; master ${megabytes(outPath)})`);
  if (r.prores) console.log(`  ProRes master: ${r.prores} (${megabytes(r.prores)})`);
  if (!final && r.silence) console.error(adviceBlock([r.silence]).join('\n'));
  if (!final) await printDraft(outPath, pagePath, r, { checks: opts.checks, taste: args.taste, next: args.next, opts, from });
  else {
    if (!args.byJob) appendRun(pagePath, shipEvent({ verdict: null, renderS: r.renderMs / 1000 }));
    if (r.advice.length) console.log(adviceBlock(r.advice).join('\n'));
  }
  if (opts.profile) console.log(r.profile.join('\n'));
}

function beforeRender({ pagePath, final }) {
  if (!fs.existsSync(pagePath)) throw new ExitError(EXIT.IO, `no such file: ${pagePath}`);
  ensurePageFonts(pagePath);
  const drift = briefProblems(pagePath);
  if (drift.length) console.error(adviceBlock(drift.map((p) => `${p}; the render uses the page: update the brief's length and aspect lines to match`)).join('\n'));
  if (final) return assertFinalReady(pagePath);
  const failedShip = lastFailedShip(readRuns(pagePath));
  if (failedShip) console.error(failedShipLine(filmKeyOf(pagePath), failedShip));
}

async function main() {
  const args = readArgs(process.argv.slice(2));
  beforeRender(args);
  for (const signal of ['SIGTERM', 'SIGINT']) {
    process.once(signal, () => {
      if (!args.final) appendRun(args.pagePath, devFailedEvent({ reason: `killed by ${signal}`, wallS: process.uptime() }));
      process.exit(130);
    });
  }
  const aspects = args.aspect === 'all' ? Object.keys(ASPECTS) : [args.aspect || aspectOverride() || readPageMeta(args.pagePath, 'aspect') || '16:9'];
  try {
    for (const aspect of aspects) await renderAspect(aspect, args);
  } catch (e) {
    reportFailure(args, e);
    process.exit(exitCodeOf(e));
  }
}

if (isMain(import.meta.url)) main().catch((e) => fail(exitCodeOf(e), errorLine(e instanceof ExitError ? e.message : e.stack)));
