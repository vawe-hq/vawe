// How a page is set up before it opens: the canvas it renders at, its params and the script that runs before its own.
import fs from 'node:fs';
import { aspectDims } from '../../core/layout/aspects.js';
import { installPageLayer } from '../../core/engine/page-layer.js';
import { metaOf } from '../lib/page-meta.mjs';
import { PARAMS_ENV, aspectOverride, aspectProblem, dataScript } from '../lib/page-params.mjs';
import { EnginePage } from '../lib/engine-page.mjs';
import { EXIT, ExitError } from '../lib/exit-codes.mjs';
import { missingFontsLine } from '../lib/ensure-fonts.mjs';
import { REPO_ROOT } from '../lib/repo-server.mjs';

export function readPageMeta(pagePath, name) {
  return metaOf(fs.readFileSync(pagePath, 'utf8'), name);
}

/**
 * The canvas a page renders at: the `aspect` option, else --aspect (VAWE_ASPECT), else the page's <meta name="aspect">, else 16:9. width and
 * height are the CSS viewport, always the full size of the aspect, so px values lay out the same in a draft and a final; scale is output pixels
 * per CSS pixel (0.5 draft, 1 final, or w/h over the full side). outWidth and outHeight are even, because libx264 with yuv420p refuses an odd side.
 */
export function resolveFrame(pagePath, { aspect, w, h, final = false, fps = final ? 60 : 30 } = {}) {
  const name = aspect || aspectOverride() || readPageMeta(pagePath, 'aspect') || '16:9';
  const problem = aspectProblem(name);
  if (problem) throw new ExitError(EXIT.CONTRACT, `${pagePath}: unknown aspect ${problem}`);
  const [fw, fh] = aspectDims(name);
  const scale = w ? w / fw : h ? h / fh : final ? 1 : 0.5;
  const outW = w || Math.round(fw * scale), outH = h || Math.round(fh * scale);
  const even = (n) => Math.max(2, 2 * Math.round(n / 2));
  return { aspect: name, width: Math.round(outW / scale), height: Math.round(outH / scale), scale, outWidth: even(outW), outHeight: even(outH), renderFps: fps };
}

/** The --param flags of this run as key=value strings. */
export const pageParams = (env = process.env) => [...new URLSearchParams(env[PARAMS_ENV] ?? '')].map(([k, v]) => `${k}=${v}`);

/** The script that runs before the page's own: the --data value, a layer of the page (core/engine/page-layer.js) and what the tool adds. */
export function initScript(frame, extra = '') {
  const layer = frame.layer ? `(${installPageLayer})(${JSON.stringify(frame.layer)});` : '';
  return `${dataScript()}${layer}${extra}`;
}

/** A page the engine refuses, with its path and the command that fetches a missing face; any other error as it is. */
function brokenPage(pagePath, e) {
  if (!(e instanceof ExitError) || e.exitCode !== EXIT.CONTRACT) return e;
  const fonts = missingFontsLine(REPO_ROOT, pagePath);
  return new ExitError(EXIT.CONTRACT, `${pagePath}: ${e.message}${fonts && `; ${fonts}`}`);
}

/** { page, close } for `pagePath` at `frame` with the length the page reads as vawe.duration; without one it reads 0. */
export async function openAt(pagePath, frame, { duration, init = '' } = {}) {
  const page = await EnginePage.open(pagePath, {
    width: frame.outWidth, height: frame.outHeight, aspect: frame.aspect, scale: frame.scale, params: pageParams(), duration, fps: frame.renderFps, init: initScript(frame, init), root: REPO_ROOT,
  }).catch((e) => { throw brokenPage(pagePath, e); });
  return { page, close: () => page.close() };
}
