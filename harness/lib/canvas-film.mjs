// A film whose picture is a canvas (the lens, a three.js scene) shows its DOM only as a texture or not at all,
// so the DOM passes that read text and worlds off it cannot describe the frames and cost one canvas paint per seek.

/**
 * Runs in the page: true when a visible canvas covers at least `share` of the frame and is the picture. A canvas with copy painted above
 * it is a ground behind the DOM text (a canvas under aria-hidden or data-chrome is always a ground), so it does not hide the DOM from the checks. Copy counts when it is visible, not aria-hidden or
 * data-chrome, and covers at least `textShare` of the frame (a small HUD label is not copy). Paint order is read with pointer-events
 * forced on for the pair, since elementsFromPoint skips pointer-events: none; text in a shadow root is compared through its host.
 */
export const canvasCoversFrame = (share, textShare = 0.002) => {
  const frameArea = innerWidth * innerHeight;
  const hostOf = (el) => { let e = el; while (e.getRootNode() instanceof ShadowRoot) e = e.getRootNode().host; return e; };
  const everyElement = (root) => [...root.querySelectorAll('*')].flatMap((el) => (el.shadowRoot ? [el, ...everyElement(el.shadowRoot)] : [el]));
  const isCopy = (el) => {
    if (![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) || el.closest('[aria-hidden="true"], [data-chrome]')) return false;
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    return r.width * r.height >= textShare * frameArea && cs.visibility !== 'hidden' && Number(cs.opacity) > 0;
  };
  const above = (el, canvas) => {
    const kept = [el, canvas].map((e) => e.style.getPropertyValue('pointer-events') + '|' + e.style.getPropertyPriority('pointer-events'));
    for (const e of [el, canvas]) e.style.setProperty('pointer-events', 'auto', 'important');
    try {
      const r = el.getBoundingClientRect();
      const stack = document.elementsFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      const [i, j] = [stack.indexOf(hostOf(el)), stack.indexOf(canvas)];
      return i >= 0 && j >= 0 && i < j;
    } finally {
      [el, canvas].forEach((e, k) => { const [v, p] = kept[k].split('|'); if (v) e.style.setProperty('pointer-events', v, p); else e.style.removeProperty('pointer-events'); });
    }
  };
  const textAbove = (canvas) => everyElement(document.body).some((el) => el !== canvas && !canvas.contains(el) && isCopy(el) && above(el, canvas));
  return [...document.querySelectorAll('canvas')].some((c) => {
    if (c.closest('[aria-hidden="true"], [data-chrome]')) return false;
    const r = c.getBoundingClientRect();
    const w = Math.min(r.right, innerWidth) - Math.max(r.left, 0);
    const h = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
    return getComputedStyle(c).visibility !== 'hidden' && Math.max(0, w) * Math.max(0, h) >= share * frameArea && !textAbove(c);
  });
};

/** True when the page is a canvas film at every one of `seconds`: copy that fades in over a ground canvas is seen at the seeks where it shows. */
export async function canvasFilmAt(page, seconds, seek) {
  if (!(await page.evaluate(() => document.querySelector('canvas') !== null))) return false;
  for (const t of seconds) {
    await seek(t * 1000);
    if (!(await page.evaluate(canvasCoversFrame, CANVAS_SHARE))) return false;
  }
  return true;
}

export const CANVAS_SHARE = 0.6;

// The probes whose seeks read the DOM as if it were the picture.
export const DOM_PICTURE_CHECKS = new Set(['text-motion', 'worlds', 'spec']);

/** One line for the dev notes: which probes did not run and why. */
export const canvasFilmNote = () => `checks skipped: ${[...DOM_PICTURE_CHECKS].join(', ')} (a canvas covers the frame, so the DOM text and worlds are not the picture)`;

/**
 * Runs in the page: the { x, y, w, h } (fractions of the frame) of each canvas the page marks as texture the way the DOM rules do:
 * under aria-hidden or data-chrome, with a data-texture reason of `reasonMin` characters or more. Text painted there is not copy to read.
 */
export const textureCanvases = (reasonMin) => [...document.querySelectorAll('canvas')]
  .filter((c) => (c.closest('[aria-hidden="true"]') || c.closest('[data-chrome]')) && (c.closest('[data-texture]')?.getAttribute('data-texture') || '').trim().length >= reasonMin)
  .map((c) => { const r = c.getBoundingClientRect(); return { x: r.left / innerWidth, y: r.top / innerHeight, w: r.width / innerWidth, h: r.height / innerHeight }; });
