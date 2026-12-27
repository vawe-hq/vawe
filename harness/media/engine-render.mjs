// Runs one render on the engine that --engine picked. argv[2] is the plan built by harness/cli/engine.mjs `renderStep`.
// Exit codes pass through: the vawe-engine binary uses the numbers of harness/lib/exit-codes.mjs.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { EXIT } from '../lib/exit-codes.mjs';
import { decideEngine, engineBin, engineKnowsMotion } from '../cli/engine.mjs';
import { readTimeline } from './timeline.mjs';
import { mixAndMux } from './page-audio.mjs';
import { lockPageLength, resolveLength } from './page-duration.mjs';
import { dataScript } from '../lib/page-params.mjs';
import { WORK } from '../lib/workspace.mjs';
import { writeLiveState } from '../lib/live-preview.mjs';
import { filmKeyOf } from '../lib/runlog.mjs';
import { pixelLint } from '../lib/pixel-motion.mjs';
import { readDecls } from '../lib/design-decls.mjs';
import { pageAuthoring } from '../lib/motion-stamp.mjs';
import { unwaived, lintLines } from '../lib/motion-lint.mjs';
import { adviceBlock } from '../lib/advice.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

export function probeEngine(bin, page) {
  const r = spawnSync(bin, ['check', page, '--root', ROOT], { encoding: 'utf8' });
  if (r.error?.code === 'ENOENT') return { missing: true, status: null, output: '' };
  const failure = r.error?.message ?? (r.signal ? `killed by ${r.signal}` : undefined);
  return { missing: false, status: r.status, output: `${r.stdout ?? ''}${r.stderr ?? ''}`, failure };
}

// The engine writes a silent mp4; the sound is the Chrome pipeline's own: the page's <audio> tags read with their timing, mixed, loudnorm, muxed.
export async function addSound(page, out) {
  const { specs, loudness, duration } = await readTimeline(page);
  if (!specs.length) return false;
  const muxed = `${out}.mux-${process.pid}${path.extname(out) || '.mp4'}`;
  try { await mixAndMux({ specs, duration, video: out, out: muxed, loudness }); } catch (e) { fs.rmSync(muxed, { force: true }); throw e; }
  fs.renameSync(muxed, out);
  return true;
}

// The engine reads no VAWE_DATA: a copy of the page next to it carries the data script, so relative assets still resolve.
export function withData(page, run) {
  const script = dataScript();
  if (!script) return run(page);
  const copy = path.join(path.dirname(path.resolve(page)), `.vawe-data-${process.pid}-${path.basename(page)}`);
  fs.writeFileSync(copy, `<script>${script}</script>\n${fs.readFileSync(page, 'utf8')}`);
  try { return run(copy); } finally { fs.rmSync(copy, { force: true }); }
}

// dev --small is x264 preset fast at CRF 24, which the engine CLI has no flag for: its draft is encoded again.
export async function shrink(out) {
  const { x264Args } = await import('./render-page.mjs');
  const small = `${out}.small-${process.pid}${path.extname(out) || '.mp4'}`;
  const r = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', out, ...x264Args(false, true), small], { stdio: 'inherit' });
  if (r.status !== 0) { fs.rmSync(small, { force: true }); throw new Error('ffmpeg could not encode the small copy'); }
  fs.renameSync(small, out);
}

async function finish(plan, out) {
  try {
    if (plan.small) await shrink(out);
    if (plan.sound) await addSound(plan.page, out);
    return null;
  } catch (e) { return e.message; }
}

/** The pixel-motion advice of the motion file a render just wrote; [] when there is none. Advice must never stop a render. */
export function pixelAdvice(page, file, since) {
  try {
    if (!file || !fs.existsSync(file) || fs.statSync(file).mtimeMs < since) return [];
    const decls = readDecls(page);
    return lintLines(unwaived(pixelLint(JSON.parse(fs.readFileSync(file, 'utf8')), { camera: decls.camera, cameraReason: decls.cameraReason }), pageAuthoring(page)));
  } catch (e) { return [`pixel motion was not read: ${e.message}`]; }
}

async function renderNative(plan, bin) {
  const film = filmKeyOf(plan.page);
  const startedAt = Date.now();
  const baseLive = { state: 'capturing', engine: 'native', pid: process.pid, film, page: plan.page, startedAt };
  writeLiveState(film, WORK, { ...baseLive, pct: 0 });
  try {
    if (plan.lockLength) console.log(lockPageLength(plan.page, await resolveLength(plan.page)));
    const knowsMotion = plan.runs.some((r) => r.motion) && engineKnowsMotion(bin);
    for (const { native, out, motion } of plan.runs) {
      const motionArgs = knowsMotion && motion ? ['--motion', motion] : [];
      const run = withData(plan.page, (page) => spawnSync(bin, [...native.map((a) => (a === plan.page ? page : a)), ...motionArgs, '--root', ROOT], { stdio: 'inherit' }));
      if (run.status !== 0) {
        writeLiveState(film, WORK, { ...baseLive, state: 'error', reason: `vawe-engine exited ${run.status ?? 'error'}`, finishedAt: Date.now() });
        return run.status ?? EXIT.ERROR;
      }
      const failed = await finish(plan, out);
      if (failed) {
        writeLiveState(film, WORK, { ...baseLive, state: 'error', reason: failed, finishedAt: Date.now() });
        console.error(`vawe: the engine wrote the picture, but the ${plan.small ? 'small copy or ' : ''}sound failed: ${failed}`);
        return EXIT.ERROR;
      }
      const advice = motionArgs.length ? pixelAdvice(plan.page, motion, startedAt) : [];
      if (advice.length) console.log(adviceBlock(advice).join('\n'));
    }
    writeLiveState(film, WORK, { ...baseLive, state: 'done', pct: 100, outPath: plan.runs.at(-1)?.out ?? null, finishedAt: Date.now() });
    return 0;
  } catch (e) {
    writeLiveState(film, WORK, { ...baseLive, state: 'error', reason: e.message, finishedAt: Date.now() });
    throw e;
  }
}

async function main() {
  const plan = JSON.parse(process.argv[2]);
  const bin = engineBin();
  const decision = decideEngine({ mode: plan.mode, blockers: plan.blockers, probe: () => probeEngine(bin, plan.page) });
  if (decision.use === 'refuse') {
    console.error(`error: ${decision.line}`);
    process.exit(EXIT.USAGE);
  }
  if (decision.line) console.log(decision.line);
  if (decision.use === 'native') {
    const code = await renderNative(plan, bin);
    if (plan.mode !== 'auto' || code !== EXIT.CONTRACT) process.exit(code);
    console.log('engine auto: using chrome, the native render refused the page');
  }
  process.exit(spawnSync(process.execPath, [path.join(ROOT, plan.chrome.script), ...plan.chrome.args], { stdio: 'inherit' }).status ?? EXIT.ERROR);
}

if (import.meta.url === `file://${process.argv[1]}`) main();
