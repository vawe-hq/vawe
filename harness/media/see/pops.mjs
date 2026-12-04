// The pops check of `vawe frame --cuts`: elements that appear, vanish or jump between two consecutive frames outside a cut and a waiver, read from the
// page's own seek at every frame of the draft, confirmed against the picture of the draft, then one onion image per row (the pop frame strong, the frame before it faint).
import path from 'node:path';
import { sampleBoxTracks } from '../../lib/box-track.mjs';
import { confirmPops, findPops, groupPops, popLine, POP_FIX } from '../../lib/pops.mjs';
import { isWaived } from '../../lib/waivers.mjs';
import { pageAuthoring } from '../../lib/motion-stamp.mjs';
import { motionDeltaSeries } from '../shot-detect.mjs';
import { openPage, resolveFrame } from '../render-page.mjs';
import { makeOnion } from './onion.mjs';

const MAX_ONIONS = 8;
const MAX_LISTED = 20;

/** The DOM pops of a page over `dur` seconds at `fps`, outside `cuts` and the page's own "pops" waivers: { pops, capped } (capped: the page has more elements than the sampler reads). */
export async function readPops(pagePath, { dur, fps, cuts }) {
  const { page, url, close } = await openPage(pagePath, resolveFrame(pagePath, {}), { final: false });
  try {
    await page.goto(url, { waitUntil: 'load' });
    const times = Array.from({ length: Math.round(dur * fps) }, (_, i) => +(i / fps).toFixed(4));
    const boxes = await sampleBoxTracks(page, times, 'visible');
    const authoring = pageAuthoring(pagePath);
    return { pops: findPops(boxes, { cuts, fps }).filter((p) => !isWaived(authoring, 'pops', +p.t.toFixed(3))), capped: boxes.capped };
  } finally { await close(); }
}

/** Prints the pops of `found.page` as warnings with the fix and writes an onion PNG per row into `outRoot`. Never throws: a page that cannot be read prints one note. */
export async function printPops(found, { dur, fps, cuts, outRoot }) {
  let read;
  try { read = await readPops(found.page, { dur, fps, cuts }); } catch (e) { console.log(`\nnote: pops not checked (${String(e.message).split('\n')[0]})`); return; }
  const confirmed = !found.draftMissing;
  const tag = confirmed ? '' : ' (unconfirmed: no draft)';
  const rows = groupPops(confirmed ? confirmPops(read.pops, motionDeltaSeries(found.video), fps) : read.pops);
  if (read.capped) console.log('\npops: checked the first 300 elements only');
  if (!rows.length) { console.log(`\npops: none${tag} (no element appears, vanishes or jumps in one frame outside a cut)`); return; }
  console.log(`\nwarning: ${rows.length} pop row${rows.length === 1 ? '' : 's'}, elements that appear, vanish or jump between two frames with no transition${tag}`);
  rows.slice(0, MAX_LISTED).forEach((p, n) => {
    console.log(`  ${popLine(p, fps)}`);
    if (n >= MAX_ONIONS || p.t < 1 / fps) return;
    try { console.log(`    onion: ${makeOnion(found, { at: p.t - 0.5 / fps, span: 1 / fps, n: 2, out: path.join(outRoot, `pop-${p.t.toFixed(2)}.png`) }).out}`); } catch (e) { console.log(`    onion not written (${String(e.message).split('\n')[0]})`); }
  });
  if (rows.length > MAX_LISTED) console.log(`  and ${rows.length - MAX_LISTED} more`);
  console.log(`  fix: ${POP_FIX}`);
}
