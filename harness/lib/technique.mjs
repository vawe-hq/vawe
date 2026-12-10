// The "Technique" section of a brief.md (written by harness/cli/new.mjs): per world or look, what the look needs, the candidate rendering
// techniques, the pick, a reason per need and what the others miss. The agent decides it alone (no OK from the person); the stage gate refuses a page
// until it is recorded, and the judge reads it.
// Pure: brief and page text in, data and lines out. Guide: taste/craft/technique.md.
import { sectionOf, filledRows } from './board.mjs';
import { cellsOf } from './brief-tables.mjs';
import { sectionWaived } from './waivers.mjs';

export const TECHNIQUE_GUIDE = 'taste/craft/technique.md';
export const CANDIDATES_MIN = 2;

// The menu: a candidate counts when its text names one of these.
export const MENU = {
  'css-svg': /\b(css|svg|html)\b/i,
  'canvas-2d': /\bcanvas\b/i,
  shaders: /\b(shaders?|webgpu|webgl2?|glsl|wgsl|gpu)\b/i,
  three: /\bthree(?:\.js)?\b|\b3d scene\b/i,
  media: /\b(video|image|footage|photo)s?\b/i,
};

// What a page's code shows of each menu technique, for the judge: a pick the code never uses is a finding.
const PAGE_SIGNS = {
  'css-svg': /<svg\b|@keyframes|\.animate\(/i,
  'canvas-2d': /getContext\(\s*['"]2d['"]/,
  shaders: /getContext\(\s*['"](?:webgl2?|webgpu)['"]|navigator\.gpu|shaderField|core\/surfaces\/(?:lens|shader-field)/,
  three: /from\s+['"][^'"]*three[^'"]*['"]|core\/three\//,
  media: /<video\b|<img\b|url\(\s*['"]?[^)'"]+\.(?:png|jpe?g|webp|mp4|webm)/i,
};

const menuOf = (text) => Object.keys(MENU).filter((k) => MENU[k].test(text));
const list = (cell, sep) => String(cell ?? '').split(sep).map((s) => s.trim()).filter(Boolean);
const words = (text) => String(text).toLowerCase().match(/[a-z0-9]{3,}/g) ?? [];

/** The rows past the header: { look, needs, candidates, chosen, why, missed }. Columns are read by position, as the template writes them. */
export function techniqueRows(brief) {
  const section = sectionOf(brief, 'Technique');
  if (section === undefined) return [];
  return filledRows(section).slice(1).map((line) => {
    const [look, needs, candidates, chosen, why, missed] = cellsOf(line);
    return { look, needs: list(needs, /[,;]/), candidates: list(candidates, /;|\bvs\.?\s/), chosen: chosen ?? '', why: why ?? '', missed: missed ?? '' };
  });
}

/** True when the "why" cell holds a `need: reason` part whose label shares a word with the need. */
const reasoned = (need, why) => {
  const asked = new Set(words(need));
  return list(why, ';').some((part) => {
    const at = part.indexOf(':');
    return at > 0 && part.slice(at + 1).trim().length > 0 && words(part.slice(0, at)).some((w) => asked.has(w));
  });
};

function rowProblem(r) {
  const at = `row "${r.look}"`;
  if ([r.needs.join(), r.candidates.join(), r.chosen, r.why, r.missed].some((c) => !c || c.startsWith('['))) return `${at} still has an empty or [placeholder] cell`;
  const named = r.candidates.filter((c) => menuOf(c).length);
  if (named.length < CANDIDATES_MIN) return `${at} names ${named.length} candidate technique(s) from the menu; name ${CANDIDATES_MIN} or more, separated by ";"`;
  if (!menuOf(r.chosen).length) return `${at} picks "${r.chosen}", which names no technique from the menu`;
  const bare = r.needs.find((need) => !reasoned(need, r.why));
  if (bare) return `${at} gives no reason for the need "${bare}" (write "${bare}: <how the pick gives it>" in why)`;
  return null;
}

/** Why the brief's technique is not decided, or null when it is (or the section is waived). */
export function techniqueProblem(brief) {
  if (sectionWaived(brief, 'Technique')) return null;
  if (sectionOf(brief, 'Technique') === undefined) return 'brief.md has no "## Technique" section';
  const rows = techniqueRows(brief);
  if (!rows.length) return 'the Technique table has no filled row';
  return rows.map(rowProblem).find(Boolean) ?? null;
}

/** The menu techniques a page's code shows. */
export const pageTechniques = (html) => Object.keys(PAGE_SIGNS).filter((k) => PAGE_SIGNS[k].test(String(html ?? '')));

/** The lines the judge and the critic read: each look's pick, the needs it was picked for, and what the page code shows. [] without a decided row. */
export function techniqueLines(brief, html = null) {
  const rows = techniqueRows(brief).filter((r) => !rowProblem(r));
  if (!rows.length) return [];
  const used = html === null ? null : pageTechniques(html);
  const lines = rows.map((r) => {
    const missing = used ? menuOf(r.chosen).filter((k) => !used.includes(k)) : [];
    return `- ${r.look}: picked ${r.chosen} for ${r.needs.join(', ')}; rejected: ${r.missed}${missing.length ? `. The page code shows no ${missing.join(', ')}` : ''}`;
  });
  return [
    `Technique decided in the brief (${TECHNIQUE_GUIDE}). Check each frame against it: name a finding where a need the pick was chosen for does not show (light that never burns to a white core, grain that does not change per frame, flat shading on a lit 3D form), or where the frame shows the limit of a rejected technique.`,
    ...lines,
    ...(used ? [`- the page code shows: ${used.join(', ') || 'none of the menu'}`] : []),
  ];
}
