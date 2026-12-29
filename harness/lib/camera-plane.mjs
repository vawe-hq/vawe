// A CSS 3D plane that crosses the camera plane (part of it in front of the camera, part of it behind): its projection divides by
// zero at the camera, and the renderer can drop the whole 3D layer, so the page draws only its ground and the checks blame a 404.

/**
 * Runs in the page, at the current seek: [{ label, reach, perspective }] for each element in a preserve-3d chain under a `perspective`
 * container that has corners both in front of and behind the camera (z below and at or above the perspective distance). `reach` is its
 * highest corner z in px. Reads translate, rotate (about z), scale and transform; a parent that is not the offsetParent is skipped.
 */
export const planesCrossingCamera = () => {
  const lengths = (s) => String(s).trim().split(/\s+/).map(parseFloat);
  const local = (el) => {
    const cs = getComputedStyle(el);
    const [ox, oy, oz = 0] = lengths(cs.transformOrigin);
    const m = new DOMMatrix().translate(el.offsetLeft, el.offsetTop).translate(ox, oy, oz);
    if (cs.translate !== 'none') { const [x = 0, y = 0, z = 0] = lengths(cs.translate); m.translateSelf(x, y, z); }
    if (cs.rotate !== 'none') m.rotateSelf(0, 0, parseFloat(cs.rotate) || 0);
    if (cs.scale !== 'none') { const [x = 1, y = x, z = 1] = lengths(cs.scale); m.scaleSelf(x, y, z); }
    if (cs.transform !== 'none') m.multiplySelf(new DOMMatrix(cs.transform));
    return m.translateSelf(-ox, -oy, -oz);
  };
  const out = [];
  for (const root of document.querySelectorAll('*')) {
    const d = parseFloat(getComputedStyle(root).perspective);
    if (!(d > 0)) continue;
    const walk = (parent, matrix) => {
      for (const el of parent.children) {
        const cs = getComputedStyle(el);
        if (el.offsetParent !== parent) continue;
        const m = matrix.multiply(local(el));
        const zs = [[0, 0], [el.offsetWidth, 0], [0, el.offsetHeight], [el.offsetWidth, el.offsetHeight]].map(([x, y]) => m.transformPoint(new DOMPoint(x, y, 0)).z);
        if (el.offsetWidth && el.offsetHeight && cs.visibility !== 'hidden' && Number(cs.opacity) > 0 && Math.min(...zs) < d && Math.max(...zs) >= d) {
          const cls = typeof el.className === 'string' && el.className.trim() ? `.${el.className.trim().split(/\s+/)[0]}` : '';
          out.push({ label: `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : cls}`, reach: Math.round(Math.max(...zs)), perspective: Math.round(d) });
        }
        if (cs.transformStyle === 'preserve-3d') walk(el, m);
      }
    };
    walk(root, new DOMMatrix());
  }
  return out;
};

/** One line naming the elements `found` (planesCrossingCamera rows, any number of seeks) and the two fixes; '' when none. Pure. */
export function cameraPlaneLine(found) {
  const worst = new Map();
  for (const f of found) if (!worst.has(f.label) || f.reach > worst.get(f.label).reach) worst.set(f.label, f);
  const rows = [...worst.values()].sort((a, b) => b.reach - a.reach);
  if (!rows.length) return '';
  const top = rows[0];
  const names = rows.slice(0, 3).map((r) => `${r.label} (reaches ${r.reach} px, ${r.reach - r.perspective} px past the camera at perspective ${r.perspective} px)`).join(', ');
  return `a 3D plane crosses the camera plane: ${names}. The renderer can drop the whole 3D layer then, so the scene may not be drawn. Raise \`perspective\` above ${top.reach} px or shorten the plane's depth so its far edge stays under ${top.perspective} px`;
}

/** Samples the page's camera-plane crossings at each of `seconds` (`seek` is a layout-only seek, async) and returns the rows; no seek when the page has no perspective. */
export async function sampleCameraPlanes(page, seconds, seek) {
  const hasPerspective = await page.evaluate(() => [...document.querySelectorAll('*')].some((el) => getComputedStyle(el).perspective !== 'none'));
  if (!hasPerspective) return [];
  const found = [];
  for (const t of seconds) {
    await seek(t * 1000);
    found.push(...await page.evaluate(planesCrossingCamera));
  }
  return found;
}
