// A film whose picture is a canvas (the lens, a three.js scene) shows its DOM only as a texture or not at all,
// so the DOM passes that read text and worlds off it cannot describe the frames and cost one canvas paint per seek.

/**
 * Runs in the page: true when a visible canvas covers at least this share of the frame and is the picture. A canvas with visible
 * text painted above it is a ground behind the DOM copy, so it does not hide the DOM from the checks.
 */
export const canvasCoversFrame = (share) => {
  const textAbove = (canvas) => [...document.querySelectorAll('body *')].some((el) => {
    if (el === canvas || canvas.contains(el) || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) return false;
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    if (r.width === 0 || r.height === 0 || cs.visibility === 'hidden' || Number(cs.opacity) === 0) return false;
    const stack = document.elementsFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return stack.includes(el) && stack.includes(canvas) && stack.indexOf(el) < stack.indexOf(canvas);
  });
  return [...document.querySelectorAll('canvas')].some((c) => {
    const r = c.getBoundingClientRect();
    const w = Math.min(r.right, innerWidth) - Math.max(r.left, 0);
    const h = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
    return getComputedStyle(c).visibility !== 'hidden' && Math.max(0, w) * Math.max(0, h) >= share * innerWidth * innerHeight && !textAbove(c);
  });
};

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
