#!/usr/bin/env node
// harness/media/auto-polish.mjs: autonomous parity -> windowed tune -> focused worst-shot report loop.
// Never stops at Pass 1 when worst-shot SSIM or motion parity is below the target floor; caps rounds cleanly.
//   node harness/media/auto-polish.mjs <page.html> --vs <ref.mp4> --engine <bin> [--min-worst-ssim 0.55] [--min-motion 0.45] [--max-rounds 2]
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { readPageParams } from './tune-params.mjs';

/** Parses worst SSIM timestamps (`2.00s (0.49)`) and scores from `vawe-engine parity` stdout. Pure. */
export function parseParityOutput(stdout) {
  const txt = String(stdout || '');
  const comp = /:\s*([\d.]+)\/100/.exec(txt);
  const ssim = /Stills SSIM:\s*([\d.]+)/.exec(txt);
  const motion = /Motion Parity:\s*corr\s*([\d.]+)/.exec(txt);
  const worstLine = /Stills SSIM:[^\n]*worst:\s*([^\n]+)/.exec(txt)?.[1] ?? '';
  const worstTimes = [...worstLine.matchAll(/([\d.]+)s\s*\(([\d.]+)\)/g)].map((m) => ({ t: Number(m[1]), ssim: Number(m[2]) }));
  return {
    composite: comp ? Number(comp[1]) : null,
    ssimMean: ssim ? Number(ssim[1]) : null,
    motionCorr: motion ? Number(motion[1]) : null,
    worstTimes,
  };
}

/** Picks `PARAMS` keys whose numeric value falls within `padS` seconds of a failing timestamp `t`. Pure. */
export function paramsNearTimestamp(params, t, padS = 1.1) {
  if (!params) return [];
  return Object.entries(params)
    .filter(([k, v]) => /^t[A-Za-z0-9]/.test(k) && Math.abs(v - t) <= padS)
    .map(([k, v]) => ({ key: k, val: v }));
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2);
  const flag = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const valued = new Set(['--vs', '--engine', '--min-worst-ssim', '--min-motion', '--max-rounds', '--root']);
  const page = argv.find((a, i) => !a.startsWith('--') && !valued.has(argv[i - 1]));
  const ref = flag('--vs');
  const engine = flag('--engine') || process.env.VAWE_ENGINE_BIN;
  if (!page || !ref || !engine) {
    console.error('usage: node harness/media/auto-polish.mjs <page.html> --vs <ref.mp4> --engine <bin> [--min-worst-ssim 0.55] [--min-motion 0.45] [--max-rounds 2]');
    process.exit(2);
  }
  const minWorst = flag('--min-worst-ssim') ?? '0.55';
  const minMotion = flag('--min-motion') ?? '0.45';
  const maxRounds = Number(flag('--max-rounds') ?? 2);
  const root = flag('--root') || process.cwd();

  const runParity = () => spawnSync(engine, [
    'parity', page, '--vs', ref, '--root', root,
    '--min-worst-ssim', String(minWorst), '--min-motion', String(minMotion),
  ], { encoding: 'utf8' });

  let res = runParity();
  process.stdout.write(res.stdout || '');
  if (res.status === 0) {
    console.log('✓ auto-polish: already clears both SSIM and motion gates.');
    process.exit(0);
  }

  for (let round = 1; round <= maxRounds; round++) {
    const parsed = parseParityOutput(res.stdout);
    const params = readPageParams(fs.readFileSync(page, 'utf8'));
    const tuned = new Set();
    for (const w of parsed.worstTimes) {
      const near = paramsNearTimestamp(params, w.t, 1.2).filter((p) => !tuned.has(p.key));
      if (!near.length) continue;
      for (const p of near) tuned.add(p.key);
      const from = Math.max(0, w.t - 1.0).toFixed(2);
      const to = (w.t + 1.0).toFixed(2);
      const pFlags = near.flatMap((p) => ['--param', `${p.key}=${Math.max(0, p.val - 0.35).toFixed(2)}:${(p.val + 0.35).toFixed(2)}:0.1`]);
      console.log(`→ round ${round}: auto-tuning ${near.map((p) => p.key).join(', ')} around ${w.t.toFixed(2)}s (${from}..${to}s)...`);
      const tr = spawnSync(engine, ['tune', page, '--vs', ref, '--root', root, '--from', from, '--to', to, ...pFlags, '--rounds', '1'], { encoding: 'utf8' });
      process.stdout.write(tr.stdout || '');
    }
    res = runParity();
    process.stdout.write(res.stdout || '');
    if (res.status === 0) {
      console.log(`✓ auto-polish: cleared all gates in round ${round}!`);
      process.exit(0);
    }
  }

  const finalParsed = parseParityOutput(res.stdout);
  const worstAt = finalParsed.worstTimes.map((w) => w.t).join(',');
  const filmName = path.basename(path.dirname(path.resolve(page)));
  const outPng = path.join('out', `${filmName}-worst.png`);
  console.log(`✗ auto-polish: still below gate after ${maxRounds} round(s).`);
  if (worstAt) {
    console.log(`  next: inspect only the worst timestamps (${worstAt}s): bin/vawe frame out/${filmName}-final.mp4 --vs ${ref} --at ${worstAt} --out ${outPng}`);
  }
  process.exit(3);
}
