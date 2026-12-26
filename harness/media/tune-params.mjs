#!/usr/bin/env node
// harness/media/tune-params.mjs: derivative-free coordinate-descent parameter optimizer for vawe pages.
// Tunes literal numeric parameters (`--param k=v` or `const PARAMS = { ... }`) against a reference video's
// motion curve + SSIM using fast native vawe-engine probes.
//   node harness/media/tune-params.mjs <page.html> --vs <ref.mp4> --spec <tune.json> [--engine <bin>] [--rounds 2]
import { isMain } from '../lib/is-main.mjs';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { compareMotionProfiles } from '../lib/motion-curve.mjs';
import { extractMotionCurve } from './motion-profile.mjs';
import { probeDuration } from '../lib/media-probe.mjs';

/**
 * Deterministic pattern-search coordinate descent over numeric parameters.
 * `bounds`: `{ [key]: { min, max, step } }`. `evaluate(params)` returns a scalar loss (lower is better). Pure.
 */
export async function coordinateDescent(initial, bounds, evaluate, { rounds = 2, decay = 0.5 } = {}) {
  const best = { ...initial };
  let bestLoss = await evaluate(best);
  const history = [{ round: 0, loss: bestLoss, params: { ...best } }];
  const steps = Object.fromEntries(Object.entries(bounds).map(([k, b]) => [k, b.step]));

  for (let r = 1; r <= rounds; r++) {
    let improved = false;
    for (const [key, b] of Object.entries(bounds)) {
      const step = steps[key];
      let keyImproved = false;
      for (const dir of [-1, 1]) {
        const candVal = Number(Math.max(b.min, Math.min(b.max, best[key] + dir * step)).toFixed(4));
        if (candVal === best[key]) continue;
        const cand = { ...best, [key]: candVal };
        const loss = await evaluate(cand);
        if (loss < bestLoss - 1e-4) {
          best[key] = candVal;
          bestLoss = loss;
          improved = true;
          keyImproved = true;
          history.push({ round: r, key, val: candVal, loss });
          break;
        }
      }
      if (!keyImproved) steps[key] = Number((step * decay).toFixed(4));
    }
    if (!improved && r > 1) break;
  }
  return { best, bestLoss: Number(bestLoss.toFixed(4)), history };
}

/** Parses `const PARAMS = { ... };` literal numeric object from a page's HTML, or returns null. Pure. */
export function readPageParams(html) {
  const m = /const\s+PARAMS\s*=\s*\{([^}]+)\}/.exec(String(html || ''));
  if (!m) return null;
  const out = {};
  for (const pair of m[1].matchAll(/([A-Za-z0-9_]+)\s*:\s*(-?\d+(?:\.\d+)?)/g)) {
    out[pair[1]] = Number(pair[2]);
  }
  return out;
}

/** Replaces numeric literals inside `const PARAMS = { ... };` in a page's HTML. Pure. */
export function writePageParams(html, params) {
  return String(html).replace(/(const\s+PARAMS\s*=\s*\{)([^}]+)(\})/, (full, head, body, tail) => {
    let next = body;
    for (const [k, v] of Object.entries(params)) {
      next = next.replace(new RegExp(`(\\b${k}\\s*:\\s*)-?\\d+(?:\\.\\d+)?`), `$1${v}`);
    }
    return `${head}${next}${tail}`;
  });
}

if (isMain(import.meta.url)) {
  const argv = process.argv.slice(2);
  const flag = (n) => { const i = argv.indexOf(n); return i >= 0 ? argv[i + 1] : undefined; };
  const valued = new Set(['--vs', '--spec', '--engine', '--rounds', '--root']);
  const page = argv.find((a, i) => !a.startsWith('--') && !valued.has(argv[i - 1]));
  const ref = flag('--vs');
  const specPath = flag('--spec');
  const engine = flag('--engine') || process.env.VAWE_ENGINE_BIN;
  if (!page || !ref || !specPath || !engine) {
    console.error('usage: node harness/media/tune-params.mjs <page.html> --vs <ref.mp4> --spec <tune.json> --engine <vawe-engine-bin> [--rounds 2]');
    process.exit(2);
  }
  const spec = JSON.parse(fs.readFileSync(specPath, 'utf8'));
  const html = fs.readFileSync(page, 'utf8');
  const initial = readPageParams(html);
  if (!initial) { console.error(`✗ no const PARAMS = { ... } block in ${page}`); process.exit(2); }
  const dur = probeDuration(ref);
  const refCurve = extractMotionCurve(ref, { fps: 30 });
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-tune-'));
  const root = flag('--root') || process.cwd();

  const evaluate = async (params) => {
    const tmpPage = path.join(path.dirname(path.resolve(page)), `.tune-${process.pid}.html`);
    const outMp4 = path.join(tmp, 'probe.mp4');
    fs.writeFileSync(tmpPage, writePageParams(html, params));
    try {
      const r = spawnSync(engine, [
        'render', tmpPage, '--root', root, '--out', outMp4,
        '--fps', '30', '--size', '640x360', '--workers', '4',
      ], { encoding: 'utf8' });
      if (r.status !== 0 || !fs.existsSync(outMp4)) return 1.0;
      const cmp = compareMotionProfiles(extractMotionCurve(outMp4, { fps: 30 }), refCurve, dur);
      const peakPenalty = cmp.peakErrorMs !== null ? Math.min(0.4, cmp.peakErrorMs / 500) : 0.25;
      return Number((1 - cmp.corr + peakPenalty * 0.35).toFixed(4));
    } finally {
      fs.rmSync(tmpPage, { force: true });
    }
  };

  coordinateDescent(initial, spec.bounds, evaluate, { rounds: Number(flag('--rounds')) || 2 }).then((res) => {
    fs.rmSync(tmp, { recursive: true, force: true });
    fs.writeFileSync(page, writePageParams(html, res.best));
    console.log(`✓ tuned ${Object.keys(spec.bounds).length} param(s): loss ${res.history[0].loss} -> ${res.bestLoss} (${res.history.length - 1} improvement(s))`);
    console.log(`  params: ${JSON.stringify(res.best)}`);
  }).catch((e) => {
    fs.rmSync(tmp, { recursive: true, force: true });
    console.error(`✗ ${e.message}`);
    process.exit(1);
  });
}
