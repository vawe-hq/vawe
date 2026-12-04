// The pops check of `vawe frame --cuts`: elements that appear, vanish or jump between two consecutive frames outside a cut, read from the page's
// own seek at every frame of the draft (no screenshots), then one onion image per pop (the pop frame strong, the frame before it faint).
import path from 'node:path';
import { sampleBoxTracks } from '../../lib/box-track.mjs';
import { findPops, popLine, POP_FIX } from '../../lib/pops.mjs';
import { openPage, resolveFrame } from '../render-page.mjs';
import { makeOnion } from './onion.mjs';

const MAX_ONIONS = 8;
const MAX_LISTED = 20;

/** The pops of a page over `dur` seconds at `fps`, outside `cuts`. */
export async function readPops(pagePath, { dur, fps, cuts }) {
  const { page, url, close } = await openPage(pagePath, resolveFrame(pagePath, {}), { final: false });
  try {
    await page.goto(url, { waitUntil: 'load' });
    const frames = Math.round(dur * fps);
    const times = Array.from({ length: frames }, (_, i) => +(i / fps).toFixed(4));
    return findPops(await sampleBoxTracks(page, times, 'visible'), { cuts, fps });
  } finally { await close(); }
}

/** Prints the pops of `found.page` as warnings with the fix and writes an onion PNG per pop into `outRoot`. Never throws: a page that cannot be read prints one note. */
export async function printPops(found, { dur, fps, cuts, outRoot }) {
  let pops;
  try { pops = await readPops(found.page, { dur, fps, cuts }); } catch (e) { console.log(`\nnote: pops not checked (${String(e.message).split('\n')[0]})`); return; }
  if (!pops.length) { console.log('\npops: none (no element appears, vanishes or jumps in one frame outside a cut)'); return; }
  console.log(`\nwarning: ${pops.length} pop${pops.length === 1 ? '' : 's'}, an element that appears, vanishes or jumps between two frames with no transition`);
  pops.slice(0, MAX_LISTED).forEach((p, n) => {
    console.log(`  ${popLine(p, fps)}`);
    if (n >= MAX_ONIONS || p.t < 1 / fps) return;
    try { console.log(`    onion: ${makeOnion(found, { at: p.t - 0.5 / fps, span: 1 / fps, n: 2, out: path.join(outRoot, `pop-${p.t.toFixed(2)}.png`) }).out}`); } catch (e) { console.log(`    onion not written (${String(e.message).split('\n')[0]})`); }
  });
  if (pops.length > MAX_LISTED) console.log(`  and ${pops.length - MAX_LISTED} more`);
  console.log(`  fix: ${POP_FIX}`);
}
