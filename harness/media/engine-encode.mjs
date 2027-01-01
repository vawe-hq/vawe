// Turns a page into a video file: runs `vawe-engine render`, and makes the small web copy of a finished master.
import { spawn, spawnSync } from 'node:child_process';
import { createInterface } from 'node:readline';
import { engineFailure } from '../lib/engine-page.mjs';
import { engineBin } from '../lib/engine-locate.mjs';
import { isWarning } from '../lib/page-errors.mjs';
import { EXIT, ExitError } from '../lib/exit-codes.mjs';

export const COLOUR_TAGS = ['-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv'];
const WEB_ARGS = ['-c:v', 'libsvtav1', '-pix_fmt', 'yuv420p10le', '-crf', '30', '-preset', '8', '-svtav1-params', 'lp=2', '-movflags', '+faststart', ...COLOUR_TAGS];

const PROGRESS = /^progress (\d+) (\d+)$/;

/** Runs `vawe-engine render <args>` and resolves with what it printed. `onFrames(done, total)` follows the frames; an engine error rejects with its own words. */
export function runEngineRender(args, { onFrames = () => {}, bin = engineBin() } = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(bin, ['render', ...args, '--progress'], { stdio: ['ignore', 'pipe', 'pipe'] });
    const stop = () => child.kill();
    process.once('exit', stop);
    let stdout = '', stderr = '';
    child.stdout.setEncoding('utf8').on('data', (text) => { stdout += text; });
    createInterface({ input: child.stderr }).on('line', (line) => {
      const step = PROGRESS.exec(line);
      if (step) onFrames(Number(step[1]), Number(step[2]));
      else stderr += `${line}\n`;
    });
    child.on('error', (e) => reject(new ExitError(EXIT.ENGINE, `cannot start vawe-engine: ${e.message}`)));
    child.on('close', (code, signal) => {
      process.off('exit', stop);
      if (code !== 0) return reject(engineFailure({ code, signal, stderr }));
      stderr.split('\n').filter(isWarning).forEach((line) => console.error(line));
      resolve(stdout.trim());
    });
  });
}

// The AV1 encoder smooths the dither of the master away: a dark ramp has a 43 px flat band without this second noise, 27 px with it.
const WEB_FILTER = 'noise=alls=3:allf=t:all_seed=8,format=yuv420p10le';

/** The web copy of `master` at `out`: AV1 10-bit, no sound. */
export function encodeWebCopy(master, out) {
  const r = spawnSync('ffmpeg', ['-y', '-v', 'error', '-i', master, '-an', '-vf', WEB_FILTER, ...WEB_ARGS, out], { encoding: 'utf8' });
  if (r.status !== 0) throw new ExitError(EXIT.IO, `the web copy failed, the master ${master} is complete: ${(r.error?.message ?? r.stderr).trim()}`);
}
