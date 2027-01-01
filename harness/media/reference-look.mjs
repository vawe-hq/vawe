// harness/media/reference-look.mjs: compares the frames of a storyboard with the reference that the film's folder declares (reference.json).
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { GRID, LOOK_CODE, lookGap, lookReport } from '../lib/look-gap.mjs';
import { referenceFor, pageAuthoring } from '../lib/motion-stamp.mjs';
import { isWaived, waiverHint } from '../lib/waivers.mjs';
import { posixPath } from '../lib/posix-path.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function gridOf(file, at) {
  const r = spawnSync('ffmpeg', ['-v', 'error', ...(at === undefined ? [] : ['-ss', String(at)]), '-i', file, '-frames:v', '1',
    '-vf', `scale=${GRID.join(':')}:flags=area`, '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-']);
  if (r.status !== 0) throw new Error(`cannot read ${file}: ${String(r.stderr).trim()}`);
  return r.stdout;
}

/** null when the film declares no reference, else { ok, lines }. `shots` is [{ id, at, file }]. */
export function referenceLook(pagePath, shots) {
  const declared = referenceFor(pagePath);
  if (!declared) return null;
  const ref = path.resolve(ROOT, declared);
  if (!fs.existsSync(ref)) return { ok: false, lines: [`look: not compared, the reference is missing: ${ref}`, `fix: put the file back, or correct "ref" in ${path.join(path.dirname(pagePath), 'reference.json')}`] };
  const rows = shots.map(({ id, at, file }) => {
    const theirs = gridOf(ref, at);
    return { id, at, gap: theirs.length ? lookGap(theirs, gridOf(file)) : null };
  });
  const authoring = pageAuthoring(pagePath);
  const { off, lines } = lookReport(rows, (at) => isWaived(authoring, LOOK_CODE, at));
  if (!off.length) return { ok: true, lines };
  return {
    ok: false,
    lines: [...lines,
      'A remix keeps the look of its reference and changes only the content. Do not show this board yet.',
      `fix: bin/vawe frame ${posixPath(path.relative(process.cwd(), pagePath))} --vs ${ref} --at ${off.map((r) => r.at).join(',')}, then match the ground, light, colours, glow and blur`,
      `if the person asked for another look: ${waiverHint(LOOK_CODE)}`],
  };
}
