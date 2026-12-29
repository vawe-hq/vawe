// The one way a tool opens a page: resolveFrame gives the canvas, openPage the page in the Rust engine, loaded and settled.
import { autoDuration } from './page-duration.mjs';
import { openAt } from './page-frame.mjs';

export { initScript, pageParams, readPageMeta, resolveFrame } from './page-frame.mjs';

/** { page, close } for `pagePath` at `frame` (resolveFrame). An auto page reads its found length as vawe.duration. */
export async function openPage(pagePath, frame, { init = '' } = {}) {
  return openAt(pagePath, frame, { duration: frame.duration ?? await autoDuration(pagePath, frame), init });
}
