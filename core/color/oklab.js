// core/color/oklab.js: sRGB to OKLab, the space where a straight blend keeps its lightness and has no grey middle.
// Matrices: Björn Ottosson, "A perceptual color space for image processing" (https://bottosson.github.io/posts/oklab/).
import { srgbToLinear } from './linear.js';
import { asColor } from './parse.js';

/** toOklab(c): a colour to [L, a, b], L from 0 to 1. */
export function toOklab(c) {
  const { r, g, b } = asColor(c);
  const [R, G, B] = [r, g, b].map(srgbToLinear);
  const l = Math.cbrt(0.4122214708 * R + 0.5363325363 * G + 0.0514459929 * B);
  const m = Math.cbrt(0.2119034982 * R + 0.6806995451 * G + 0.1073969566 * B);
  const s = Math.cbrt(0.0883024619 * R + 0.2817188376 * G + 0.6299787005 * B);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}
