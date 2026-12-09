// Runs one render on the engine that --engine picked. argv[2] is the plan built by harness/cli/engine.mjs `renderStep`.
// Exit codes pass through: the vawe-engine binary uses the numbers of harness/lib/exit-codes.mjs.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { EXIT } from '../lib/exit-codes.mjs';
import { decideEngine, engineBin } from '../cli/engine.mjs';
import { readTimeline } from './timeline.mjs';
import { mixAndMux } from './page-audio.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

export function probeEngine(bin, page) {
  const r = spawnSync(bin, ['check', page], { encoding: 'utf8' });
  if (r.error?.code === 'ENOENT') return { missing: true, status: null, output: '' };
  return { missing: false, status: r.status, output: `${r.stdout ?? ''}${r.stderr ?? ''}` };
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

async function main() {
  const plan = JSON.parse(process.argv[2]);
  const bin = engineBin();
  const decision = decideEngine({ mode: plan.mode, blockers: plan.blockers, probe: () => probeEngine(bin, plan.page) });
  if (decision.use === 'refuse') {
    console.error(`vawe: ${decision.line}`);
    process.exit(EXIT.USAGE);
  }
  if (decision.line) console.log(decision.line);
  const run = decision.use === 'native'
    ? spawnSync(bin, plan.native, { stdio: 'inherit' })
    : spawnSync(process.execPath, [path.join(ROOT, plan.chrome.script), ...plan.chrome.args], { stdio: 'inherit' });
  if (decision.use === 'native' && run.status === 0 && plan.sound) {
    try { await addSound(plan.page, plan.out); } catch (e) {
      console.error(`vawe: the engine wrote the picture, but the sound failed: ${e.message}`);
      process.exit(EXIT.ERROR);
    }
  }
  process.exit(run.status ?? EXIT.ERROR);
}

if (import.meta.url === `file://${process.argv[1]}`) main();
