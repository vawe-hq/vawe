// harness/lib/look-gap.mjs: how far the look of a remix is from its reference at the same second. Pure: rgb24 grids in, Lab distances out.
import { rgbToLab, deltaE } from './ref-measure/colour.mjs';

export const GRID = [16, 9];
export const LOOK_CODE = 'look-gap';
// Measured on one remix at 12 seconds: the version a person rejected had 6 seconds from 15.7 to 53.3, the matched one stayed at 13.7 or less.
export const LOOK_GAP_MAX = 15;

function cellsOf(rgb) {
  const cells = [];
  for (let i = 0; i + 2 < rgb.length; i += 3) {
    const lab = [0, 0, 0];
    rgbToLab(rgb[i], rgb[i + 1], rgb[i + 2], lab);
    cells.push(lab);
  }
  return cells;
}

/** The mean Lab distance of two rgb24 frames of GRID size. */
export function lookGap(ref, ours) {
  const want = GRID[0] * GRID[1] * 3;
  if (ref.length !== want || ours.length !== want) throw new Error(`look gap needs two ${GRID.join('x')} rgb24 frames, got ${ref.length} and ${ours.length} bytes`);
  const a = cellsOf(ref), b = cellsOf(ours);
  return b.reduce((sum, cell, i) => sum + deltaE(cell, a[i]), 0) / b.length;
}

/** { off, lines } for rows of { id, at, gap }; a gap of null is a second the reference does not have. `waived(at)` leaves a second out of `off`. */
export function lookReport(rows, waived = () => false) {
  const measured = rows.filter((r) => r.gap != null);
  const off = measured.filter((r) => r.gap > LOOK_GAP_MAX && !waived(r.at)).sort((a, b) => b.gap - a.gap);
  const past = rows.length - measured.length;
  return {
    off,
    lines: [
      `look: ${measured.length - off.length} of ${measured.length} shots match the light and colour of the reference (gap up to ${LOOK_GAP_MAX})`,
      ...off.map((r) => `  ${r.id} at ${r.at} s: gap ${r.gap.toFixed(1)}`),
      ...(past ? [`  ${past} shots are after the end of the reference: not compared`] : []),
    ],
  };
}
