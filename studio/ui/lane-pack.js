export const COMPACT_PX = 46;
export const COMPACT_MIN_PX = 10;
const GAP_PX = 2;

/** Greedy interval packing: each item is { left, width } in px; returns { rows, placed } where placed[i] is the row of item i (-1 when it overflows maxRows). Pure. */
export function packLane(items, maxRows = 3) {
  const order = items.map((_, i) => i).sort((a, b) => items[a].left - items[b].left || items[b].width - items[a].width || a - b);
  const ends = [];
  const placed = new Array(items.length).fill(-1);
  for (const i of order) {
    const { left, width } = items[i];
    let row = ends.findIndex((end) => left >= end + GAP_PX);
    if (row < 0 && ends.length < maxRows) { row = ends.length; ends.push(0); }
    if (row < 0) continue;
    ends[row] = left + width;
    placed[i] = row;
  }
  return { rows: Math.max(1, ends.length), placed };
}

/** Clips narrower than COMPACT_PX draw as a bare marker with no label. */
export const isCompact = (widthPx) => widthPx < COMPACT_PX;
