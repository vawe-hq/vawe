// The files a render writes under out/, named from the page, its params and its aspect.
import path from 'node:path';
import { aspectSlug, paramsFilm } from '../lib/page-params.mjs';

// A final writes the master (x264), next to it a small web copy (AV1 10-bit) and, with --master prores, a ProRes 422 HQ master.
export const proresOut = (outPath) => outPath.replace(/(\.mp4)?$/, '.prores.mov');
export const webOut = (outPath) => outPath.replace(/(\.mp4)?$/, '.web.mp4');

export function defaultOut(pagePath, { aspect, suffixAspect, final, from = 0, to = null }) {
  const abs = path.resolve(pagePath);
  const base = path.basename(abs, '.html');
  const name = base === 'page' ? path.basename(path.dirname(abs)) : base;
  const range = !final && (from > 0 || to != null) ? `-${from}-${to ?? 'end'}` : '';
  return path.join('out', `${paramsFilm(name)}${suffixAspect ? `-${aspectSlug(aspect)}` : ''}${final ? '' : '-draft'}${range}.mp4`);
}
