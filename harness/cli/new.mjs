// `vawe new <name>`: writes films/<name>/page.html (the starter of the film type, harness/cli/starters/), films/<name>/directions.html
// (three key frames side by side) and films/<name>/brief.md. brief.md takes the template's question
// bank with every default filled in and marked unanswered, then the measured-brief sections in the order of
// prompts/ANATOMY.md (harness/lib/measured-brief.mjs), a Taken from table (the references' frames, filled before
// any design file), a Technique table (how each look is rendered, decided before the design), the Design system and States budget sections, a Directions section (three slots from three families,
// a picked line) after Task, and the template's own tagged sections: a section named like a skeleton section
// puts its text above that one's fields (so a table ends its section), the others follow as headings.
import fs from 'node:fs';
import path from 'node:path';
import { UsageError } from './parse.mjs';
import { ensureFonts } from '../lib/ensure-fonts.mjs';
import { pickTemplate, beatSheetLength, readRouting, ROUTING, pickRecipe, readRecipes, RECIPES, STARTERS, starterWorlds, starterSpectacle, starterType } from './route.mjs';
import { tasteLines } from '../lib/taste-steps.mjs';
import { isAspect, aspectProblem } from '../lib/page-params.mjs';
import { FAMILIES, FIELDS, brandAdvice } from '../lib/directions.mjs';
import { adviceBlock } from '../lib/advice.mjs';
import { STEP } from '../live/stage-say.mjs';
import { say } from '../lib/next-step.mjs';
import { posixPath } from '../lib/posix-path.mjs';
import { nextLine } from '../lib/verb-log.mjs';
import { measuredSections, DEFAULT_LENGTH, GUESS, GIVEN_KEYS, answeredDetails, unansweredDetails, questionCalls, PLACEHOLDER, STARTER_LINE } from '../lib/measured-brief.mjs';
import { dialRanges, signatureSection } from '../lib/signature.mjs';
import { recentFromDisk, varietyFor, namesBrandKit } from '../lib/variety.mjs';
import { DIALS } from '../../core/motion/signature.js';
import { starterBeats, readNeed } from '../lib/worlds.mjs';
import { fontsLine } from '../lib/asset-lists.mjs';
import { SEEDS, pickSeed, seedLine } from '../lib/palette-seeds.mjs';
import { EDIT_TEMPLATE } from '../lib/plan-parts.mjs';
import { drawConstraints } from '../lib/constraints.mjs';
import { namedRef, refsDir } from '../lib/refs.mjs';
import { readStudy } from '../lib/ref-study.mjs';

const STARTER_TEMPLATE = `<!doctype html>
<html data-aspect="{{aspect}}">
<head>
<meta charset="utf-8">
<meta name="duration" content="{{length}}">
<meta name="aspect" content="{{aspect}}">
<meta name="message" content="one thing to remember">
<meta name="signature" content="{{signature}}">
<title>{{title}}</title>
<style>
  @font-face { font-family: "{{family}}"; src: url("assets/{{font}}") format("woff2"); }
  :root { --ground: {{ground}}; --ink: {{ink}}; --key: {{key}}; {{beats}} }
  html, body { margin: 0; height: 100%; overflow: hidden; }
  .world { position: absolute; inset: 0; isolation: isolate; display: grid; align-content: end; gap: calc(var(--vh) * 0.03);
           padding: 0 calc(var(--vw) * 0.07) calc(var(--vh) * 0.12); font-family: "{{family}}", sans-serif; }
{{groundCss}}
  h1, .line, .facts { margin: 0; padding: 0; list-style: none; letter-spacing: -0.03em; font-size: calc(var(--vh) * 0.09); }
  h1 { font-size: calc(var(--vh) * 0.14); line-height: 1; }
  [data-aspect="9:16"] h1 { font-size: calc(var(--vw) * 0.13); }
  .thread { position: absolute; left: 0; top: 0; width: calc(var(--vh) * 0.07); aspect-ratio: 1; border-radius: 18%; background: color-mix(in srgb, var(--ground), white 60%); }
</style>
<script type="module">
import { enter, keys, leave, stagger, EASE } from '../../core/motion/presets.js';
const beat = (n) => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--beat-' + n));
const end = window.vawe?.duration ?? parseFloat(document.querySelector('meta[name="duration"]').content);
const worlds = [...document.querySelectorAll('[data-world]')];
const show = (el, visibility, at, fill) => el.animate([{ visibility: visibility === 'visible' ? 'hidden' : 'visible' }, { visibility }], { delay: at * 1000, duration: 1, fill });
const move = (els, from, to, keyframes, easing = EASE.glide) => els.forEach((el, k) => el.animate(keyframes(k), { delay: from * 1000, duration: (to - from) * 1000, easing, fill: 'both' }));
worlds.forEach((world, i) => {
  const last = i + 1 === worlds.length;
  const from = i ? beat(i + 1) - 0.03 : 0;
  const to = last ? end : beat(i + 2);
  if (i) show(world, 'visible', from, 'both');
  if (!last) show(world, 'hidden', to, 'forwards');
  const blobs = world.querySelectorAll('.ground i');
  move(blobs, from, to, (k) => [{ translate: '0 0' }, { translate: 'calc(var(--vw) * ' + (0.2 - k * 0.1) + ') calc(var(--vh) * -0.15)' }]);
  if (!world.querySelector('.facts, h1')) move(blobs, from, to, () => [{ scale: 0.7 }, { scale: 1.25 }], EASE.land);
  move(world.querySelectorAll('h1, .line, .facts'), from, to, () => [{ translate: '0 0' }, { translate: '0 -0.4em' }]);
  const text = world.querySelectorAll('h1, .line, li');
  stagger(text, { at: from, blur: 10, ...(i % 2 ? { from: '0.6em 0' } : { from: '0 0.5em' }) });
  if (!i) text.forEach((el) => leave(el, { end: to }));
});
const place = (k) => 'calc(var(--vw) * ' + (0.8 - (k % 3) * 0.1) + ') calc(var(--vh) * ' + (0.2 + (k % 2) * 0.15) + ')';
const carry = worlds.slice(1).flatMap((_, k) => [[beat(k + 2) - 0.23, place(k), 'fling'], [beat(k + 2) + 0.27, place(k + 1), 'hang']]);
enter(document.querySelector('.thread'), { at: 0.3, from: '0 0', scale: 0.4, ease: 'land' });
keys(document.querySelector('.thread'), 'translate', [[0, place(0)], ...carry, [end, place(worlds.length - 1)]]);
</script>
</head>
<body>
{{worlds}}
<div class="thread"></div>
</body>
</html>
`;

// Three key frames side by side, one per family, before any motion. Each column is a small working
// still the agent rewrites into its own direction; the judge reads them left to right as A, B, C.
const DIRECTIONS_TEMPLATE = `<!doctype html>
<html data-aspect="16:9">
<head>
<meta charset="utf-8">
<meta name="duration" content="1">
<title>{{title}}: three directions</title>
<style>
  :root { --sheet: #e4e1da; --label: #14161a; }
  html, body { margin: 0; height: 100%; background: var(--sheet); overflow: hidden; }
  body { box-sizing: border-box; display: grid; align-items: start; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 2vw;
         padding: 7vh 3vw; align-content: center; font: 400 1.9vh/1.35 ui-monospace, Menlo, monospace; color: var(--label); }
  figure { margin: 0; display: grid; grid-template-rows: auto 1fr; align-content: start; gap: 1.6vh; min-width: 0; }
  .frame { aspect-ratio: {{ratio}}; position: relative; overflow: hidden; }  /* 30vw wide */
  figcaption b { display: block; font-size: 1.15em; }

  /* A, type-led: the words are the picture */
  .a .frame { background: #efe9dc; color: #16151a; }
  .a h1 { position: absolute; left: 7%; bottom: 9%; margin: 0; max-width: 88%;
          font: 900 3.9vw/0.88 "Iowan Old Style", "Palatino", Georgia, serif; letter-spacing: -0.03em; }
  .a h1 em { color: #d8432b; font-style: italic; }

  /* B, object-led: one real thing, lit from one side */
  .b .frame { background: #25211d; }
  .b .card { position: absolute; left: 30%; top: 16%; width: 46%; height: 64%; background: #f3efe6; border-radius: 0.3vw;
             transform: rotate(-7deg); box-shadow: -0.9vw 1.2vw 1.8vw rgb(0 0 0 / 0.55); }
  .b .card::before { content: ""; position: absolute; left: 9%; top: 8%; width: 36%; height: 8%; background: #2f7d5b; }
  .b .card p { position: absolute; left: 9%; right: 9%; bottom: 8%; margin: 0; color: #25211d; font: 600 1.95vw/1.05 ui-monospace, Menlo, monospace; }

  /* C, graphic-led: colour fields in a rhythm */
  .c .frame { background: #f2c14e; }
  .c .bars { position: absolute; inset: 0; display: grid; grid-template-columns: 5fr 1fr 8fr 1fr 3fr; gap: 7%; padding: 0 0 0 6%; }
  .c .bars i { background: #2336c8; }
  .c .bars i:nth-child(2n) { background: #16151a; }
  .c h1 { position: absolute; right: 6%; top: 8%; margin: 0; color: #16151a; background: #f2c14e; padding: 0 0.6vw;
          font: 800 2.4vw/1 "Avenir Next Condensed", "Arial Narrow", sans-serif; text-transform: uppercase; }
</style>
</head>
<body>
<figure class="a"><div class="frame"><h1>{{title}} <em>now.</em></h1></div>
  <figcaption><b>A, type-led</b>serif set huge, one word in vermilion; move: the words fold in line by line</figcaption></figure>
<figure class="b"><div class="frame"><div class="card"><p>{{title}}</p></div></div>
  <figcaption><b>B, object-led</b>the real thing on a dark table (swap in a capture); move: it slides in and turns flat</figcaption></figure>
<figure class="c"><div class="frame"><div class="bars"><i></i><i></i><i></i><i></i><i></i></div><h1>{{title}}</h1></div>
  <figcaption><b>C, graphic-led</b>ultramarine and black bars on yellow; move: the bars wipe across on the beat</figcaption></figure>
</body>
</html>
`;

export function directionsPage({ aspect = '16:9', title = 'Say the one thing' }) {
  return DIRECTIONS_TEMPLATE.replaceAll('{{ratio}}', aspect.replace(':', ' / '))
    .replaceAll('{{title}}', title.replace(/&/g, '&amp;').replace(/</g, '&lt;'));
}

function slotText(id, family) {
  const f = FAMILIES[family];
  return [`### ${id}`, '', `- family: ${f.label} (${f.hint})`, ...FIELDS.slice(1).map((k) => `- ${k}:`)].join('\n');
}

function directionsText(name) {
  return `## Directions

Three directions from three families before any motion; the first idea is the one every agent has.
Each slot: one sentence; the key frame (what is on screen at the one big moment); the palette (hex);
the typeface; the one signature move (a verb: fold, pour, slice, stamp); the thread (the one thing that
carries through the film); the risk (how it fails); from (a real frame path or ref id it is drawn from). No two slots share a hue family, a typeface or a move, and at most one is
carried by a circle, orb, sun, ring or glow. Budget: 2 colours, 1 typeface, 1 signature move, 1 sound.
Story and structure: the spine is taste/craft/story.md (hook, build, proof, payoff, CTA); what carries across each cut is taste/craft/film-structure.md; reject the median first.

films/${name}/directions.html holds one working still per family: rewrite each into its slot's key frame.
Show the three to the person as one board: bin/vawe frame films/${name}/page.html --directions. The person picks one, and later types /vawe-approve.
bin/vawe dev scores the three with the stills judge by itself, once per change of directions.html or their brief lines.

${slotText('A', 'type')}

${slotText('B', 'object')}

${slotText('C', 'graphic')}

- picked: [A, B or C], because [one reason]`;
}

// Variable faces fetched by generators/media/fonts.mjs, none a house default. The film name picks one,
// so eight starters do not open on one face.
export const STARTER_FACES = [
  ['Archivo.woff2', 'Archivo'], ['HankenGrotesk.woff2', 'Hanken Grotesk'], ['Unbounded.woff2', 'Unbounded'], ['Manrope.woff2', 'Manrope'],
];

export function starterFace(name = '') {
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const [font, family] = STARTER_FACES[h % STARTER_FACES.length];
  return { font, family };
}

const beatVars = (beats) => beats.map((b, i) => `--beat-${i + 1}: ${b.start}s;`).join(' ');

const GROUND = '<div class="ground" aria-hidden="true"><i></i><i></i><i></i></div>';

function worldsHtml(beats, title) {
  const rest = beats.slice(1).map((b, k) => `<section class="world" data-world="s${k + 2}">
  ${GROUND}${b.wordless ? '' : `\n  <ul class="facts"><li>fact ${k + 2}</li><li>its proof</li></ul>`}
</section>`);
  return [`<main class="world" data-world="s1">
  ${GROUND}
  <h1>${title}</h1>
  <p class="line">${STARTER_LINE}</p>
</main>`, ...rest].join('\n');
}

const STARTERS_DIR = path.join(import.meta.dirname, 'starters');
const readStarterFile = (name) => fs.readFileSync(path.join(STARTERS_DIR, name), 'utf8');

const fill = (template, values) => template.replace(/\{\{(\w+)\}\}/g, (_, key) => {
  if (!(key in values)) throw new Error(`starter: no value for {{${key}}}`);
  return values[key];
});

/** The worlds of a film type's starter: [{ id, start, end, wordless }], the starts being the STARTERS fractions of the length. */
export function typeBeats(type, length, need = 0) {
  let start = 0;
  return starterWorlds(type, length, need).map(({ id, share }) => {
    const beat = { id, start: +start.toFixed(2), end: +(start + share * length).toFixed(2), wordless: false };
    start += share * length;
    return beat;
  });
}

const keepWorlds = (html, ids) => html.replace(/<(main|section)\b[^>]*data-world="(s\d+)"[\s\S]*?<\/\1>\n/g, (world, _tag, id) => (ids.includes(id) ? world : ''));

/** The starter for a film type listed in STARTERS, else the general one. */
export function starterPage({ length = DEFAULT_LENGTH, aspect = '16:9', title = 'Say the one thing', face = starterFace(), type, message = '' }) {
  const own = type && STARTERS[type];
  const safe = title.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  const need = readNeed([title, STARTER_LINE]);
  const beats = own ? typeBeats(type, length, need) : starterBeats(length, [title, STARTER_LINE]);
  const template = own ? keepWorlds(readStarterFile(`${own.file}.html`), beats.map((b) => b.id)) : STARTER_TEMPLATE;
  const page = fill(template, {
    length, aspect, title: safe, font: face.font, family: face.family, ground: PLACEHOLDER.ground, ink: PLACEHOLDER.ink, key: PLACEHOLDER.key,
    signature: DIALS.map((d) => `${d}=`).join('; '), beats: beatVars(beats), groundCss: readStarterFile('ground.css').trimEnd(),
    worlds: own ? beats.map((b) => `<div class="world" data-world="${b.id}">${GROUND}</div>`).join('\n') : worldsHtml(beats, safe),
    spectacle: own ? +starterSpectacle(type, length, need).toFixed(2) : '', wordFit: +(0.64 / (0.52 * title.length)).toFixed(3),
  });
  return message ? page.replace('<meta name="message" content="one thing to remember">', `<meta name="message" content="${message.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;')}">`) : page;
}

export const STARTER = starterPage({});

const EDIT_TITLE_S = 1.5;
const EDIT_CLIP_S = 3;

/** `new --footage`: copies the person's clips into films/<name>/footage/ and writes footage.md (harness/media/footage.mjs); returns { clips, log }. */
export async function gatherFootage(root, name, inputs) {
  const dir = path.join(root, 'films', name);
  if (fs.existsSync(path.join(dir, 'page.html'))) throw new UsageError(`${path.relative(root, dir)}/page.html already exists`);
  const missing = inputs.filter((i) => !fs.existsSync(i));
  if (missing.length) throw new UsageError(`--footage: no such clip or folder: ${missing.join(', ')}`);
  let media;
  try {
    media = await import('../media/footage.mjs');
  } catch (error) {
    if (error.code !== 'ERR_MODULE_NOT_FOUND' || !error.message.includes('media/footage.mjs')) throw error;
    throw new UsageError('--footage needs harness/media/footage.mjs (the footage verbs), which this checkout does not have: update vawe, or start the film without --footage');
  }
  const clips = await media.addFootage(dir, inputs.map((i) => path.resolve(i)));
  if (!clips.length) throw new UsageError(`--footage: no video clips in ${inputs.join(', ')}`);
  const { path: log } = await media.logFootage(dir);
  return { clips, log: posixPath(path.relative(root, log)) };
}

/** The edit film's worlds: s1 the title card, then one world per clip, each as long as the clip or its share of `length`: { beats, clips: [{ slug, seconds, hasAudio, id, start, end }], length }. */
export function editPlan(clips, length) {
  const share = length === undefined ? EDIT_CLIP_S : (length - EDIT_TITLE_S) / clips.length;
  let start = EDIT_TITLE_S;
  const placed = clips.map((clip, k) => {
    const span = +Math.min(clip.seconds, share).toFixed(2);
    const placedClip = { ...clip, id: `s${k + 2}`, start: +start.toFixed(2), end: +(start + span).toFixed(2) };
    start += span;
    return placedClip;
  });
  const beats = [{ id: 's1', start: 0, end: EDIT_TITLE_S, wordless: false }, ...placed.map(({ id, start: from, end }) => ({ id, start: from, end, wordless: false }))];
  return { beats, clips: placed, length: length ?? +start.toFixed(2) };
}

function editWorlds(plan, title) {
  const clip = (c, k) => `<section class="world" data-world="${c.id}" data-cut="${k === 1 ? 'fade' : 'hard'}">
  ${GROUND}
  <video src="footage/${c.slug}.mp4" data-at="${c.start}" data-trim="0" data-trim-end="${+(c.end - c.start).toFixed(2)}" data-rate="1"${c.hasAudio ? '' : ' muted'}></video>${k === 0 ? '\n  <p class="lower">what this clip shows</p>' : ''}
</section>`;
  return [`<main class="world title" data-world="s1">
  ${GROUND}
  <h1>${title}</h1>
  <p class="line">${STARTER_LINE}</p>
</main>`, ...plan.clips.map(clip)].join('\n');
}

/** The starter page of an edit film from its plan (editPlan). */
export function editStarterPage({ plan, aspect = '16:9', title = 'Say the one thing', face = starterFace() }) {
  const safe = title.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  return fill(readStarterFile('edit.html'), {
    length: plan.length, aspect, title: safe, font: face.font, family: face.family, ground: PLACEHOLDER.ground, ink: PLACEHOLDER.ink, key: PLACEHOLDER.key,
    signature: DIALS.map((d) => `${d}=`).join('; '), beats: beatVars(plan.beats), groundCss: readStarterFile('ground.css').trimEnd(),
    worlds: editWorlds(plan, safe), spectacle: plan.clips.at(-1)?.start ?? 0,
  });
}

export const UNANSWERED = '[unanswered: default taken]';

const QUESTION = /^\*\*(.+?)\*\*:\s+(.+?)\s+Default:\s+(.+?)\s+Why:\s+(.+)$/;

// A question bank is the template's `## Questions` list: `N. **key**: question Default: value Why: reason`,
// one item per line or wrapped onto indented lines. Returns [] when the template has no bank.
export function parseQuestions(markdown) {
  const section = markdown.split(/^## /m).find((s) => s.startsWith('Questions'));
  if (!section) return [];
  const items = [];
  for (const line of section.split('\n').slice(1)) {
    const start = line.match(/^\d+\.\s+(.*)$/);
    if (start) items.push(start[1]);
    else if (/^\s+\S/.test(line) && items.length) items[items.length - 1] += ' ' + line.trim();
  }
  return items.map((item) => {
    const m = item.match(QUESTION);
    if (!m) throw new UsageError(`question is not "**key**: question Default: value Why: reason": ${item}`);
    return { key: m[1], question: m[2], default: m[3].replace(/\.$/, ''), why: m[4] };
  });
}

// The template's tagged sections in file order (<direction> ... </direction>), the inputs tag excluded.
export function parseSections(markdown) {
  const sections = [];
  for (const m of markdown.matchAll(/^<([a-z]+)>\n([\s\S]*?)^<\/\1>/gm)) {
    if (m[1] !== 'inputs') sections.push({ name: m[1], body: m[2].trim() });
  }
  return sections;
}

// Answers given as flags go in as answered lines, never as a default with the unanswered marker.
function inputLines(questions, answers) {
  const given = { ...answers };
  const format = questions.find((q) => /length|platform/i.test(q.key));
  if (format && (answers.length || answers.aspect)) given[format.key.toLowerCase()] = [answers.aspect, answers.length].filter(Boolean).join(', ');
  const lines = questions.map((q) => (given[q.key.toLowerCase()] ? `- ${q.key}: ${given[q.key.toLowerCase()]}` : `- ${q.key}: ${q.default} ${UNANSWERED}`));
  const known = new Set(questions.map((q) => q.key.toLowerCase()));
  const extra = Object.entries(answers).filter(([k]) => !known.has(k)).map(([k, v]) => `- ${k}: ${v}`);
  return [...extra, ...lines];
}

const recipeLine = (recipe) => `chain to start from: ${RECIPES}, "## ${recipe.heading}" (${recipe.why}); copy it, then change two moves`;

const takenFromText = () => `## Taken from

Phase 2, before any design file. Study the references (\`bin/vawe refs list\`, then \`bin/vawe refs frames <id>\`, then Read each \`~/.vawe/refs/frames/<id>/<shot>.png\` at full size), then name 4 to 6 frames, not all. One row each: the exact path, and what you take (ground or light, type, colour, layout, motion). Fill it before DESIGN.md and page.html; \`bin/vawe\` says "Taken from not filled" until it holds a frame path.

| frame (exact path) | what you take |
|---|---|
| [path/to/frame.png] | [ground or light, type, colour, layout or motion] |

Then study how the references MOVE, since stills do not show it: run \`bin/vawe frame <ref-id> --cuts\` on 2 reference films, Read the strips, and name 3 moves you take (the ref id, the cut second, the move from prompts/moves).

| move taken | ref id | cut s |
|---|---|---|
| [move name] | [ref id] | [s] |`;

const techniqueText = () => `## Technique

Phase 2, last part: after the Taken from study, before DESIGN.md and the states. Decide how each look is rendered before you build it: this is your own check, not a question for the person, and it needs no OK. Read taste/craft/technique.md: it maps each property a look needs to the techniques that can make it, and their limits. One row per world or look. Name what the look needs (additive light, tonemapped white cores, bloom, grain, lit 3D, crisp vector type, footage, UI), 2 or more candidates from the menu (CSS/SVG, Canvas 2D, GPU shaders with an HDR post chain, three.js 3D, video or image layers, a mix), separated by ";". The why cell gives one "need: reason" per need. \`bin/vawe\` refuses the page until this is filled or "Waived: <reason>" sits under this heading.

| world or look | the look needs | candidates (2 or more) | chosen | why it fits each need | what the others miss |
|---|---|---|---|---|---|
| [s1] | [additive light, grain] | [Canvas 2D; GPU shaders with HDR post] | [GPU shaders with HDR post] | [additive light: ...; grain: ...] | [Canvas 2D: no tonemap, so overlapping glows never burn white] |`;

const FONT_LOCK = path.join(import.meta.dirname, '../media/fonts.lock.json');

/** The free faces and the palette seed for a film: the same seed each time for a name. */
const designStarter = (name) => ({
  fonts: fontsLine(JSON.parse(fs.readFileSync(FONT_LOCK, 'utf8')).faces),
  seed: seedLine(pickSeed(SEEDS, { from: name })),
});

const systemText = (name, { fonts, seed }) => `## Design system and kit

Phase 3. Start films/${name}/DESIGN.md with the direction, before any skill, type or colour:
- \`Concept: <one sentence>\`. Put a rival's name in it: if it is still true, it is not a concept yet.
- \`Rules out: <the looks this concept refuses>\`.
- \`## References\`: 3 frames, each with its path and the one thing it teaches.
Fill the frame with the real thing first (the product's own screen, a photo, footage, a real render) and let the type name it. A card on a dark glow is the look of no decision. Look at each state at 320 px wide, and show the states to the person before any motion.

Then write the palette as roles, the type, the ground and light devices, the text treatment. Write films/${name}/kit/: the ground layers, and every moving part as its own element (words, marks, bars, cards, icons, the wordmark).
Free faces (copy the file from assets/fonts/ to films/${name}/assets/, then @font-face with src: url("assets/<file>")): ${fonts}.
Palette seed for ${name}: ${seed}. It anchors the primary; keep its hue within 10 degrees, and compose bg, ink and one accent around it in OKLCH roles.
Type is chosen from taste/craft/typography.md and colour from taste/craft/color.md. Start from a PROVEN combo in prompts/skill-combos.md and record \`Combo: <name>\` in DESIGN.md. Skill ladder: apply one skill per rung, in this order, fetched with \`command npx -y ui-skills get <slug>\`. DESIGN.md records each rung as \`Skill <rung>: <slug>: what it decided\`, or \`Skipped <rung>: <reason>\`; \`bin/vawe\` advises on a missing rung.
1. builder: build the product UI and the kit parts as a real, beautiful interface (leonxlnx/soft-skill or emilkowalski/emil-design-eng). Real-looking data; never placeholder bars.
2. type: scale, weight, tracking (jakubkrehel/better-typography or pbakaus/typeset).
3. colour: roles and one accent (pbakaus/colorize or jakubkrehel/better-colors).
4. depth: shadows, light, blur layers (mengto/beautiful-shadows or mengto/progressive-blur).
5. frame: compose the video frame with vawe's own rules: one line and one hero (the product UI, a device or a photo of the real thing) with only the details the eye needs, a ground that is never flat, an eye path. The frame rejects web-page patterns (nav, CTA button, pill, eyebrow, section padding); rung 1 still builds the UI parts. The kit format and an example: skills/vawe-page/SKILL.md, films/examples/colour-sting/kit/.
Product UI inside the film (app screens, cards, panels) is a designed interface placed under the density budget. For an invented product the UI is invented but designed; only chrome with no function is a pitfall.`;

const statesText = () => `## States

Phase 4: one static key frame per world, built from the kit, before any motion. Budget: the reference frames show a median of 1 text line, 1 word and 2 objects. A state shows one line and one hero (the product UI, a device or a photo of the real thing) with only the details the eye needs; layout: taste/craft/layout.md. Its ground is never flat: one light, grain or depth device per film, named from a Taken from frame.`;

const constraintsText = (request, said = {}) => `## Constraints

Phase 1, before the concepts. Two limits, drawn from the request so the same ask always gets the same two: they push the film off the shape every attempt lands on. Keep both, or drop one and write the reason below it.

${drawConstraints(request).map((c) => `- ${c.text}`).join('\n')}

Do not do: run \`bin/vawe check pitch films/<name>/page.html --probe\` (about 4 fresh sessions, 1 to 3 min). It writes films/<name>/defaults.md with what blind runs repeat for this request. Copy its "Do not do" lines here, and use how often a device repeated as its typicality in Ideas. After the five concepts are written, \`bin/vawe check pitch films/<name>/page.html --pick\` has a session that wrote none of them choose.

- ${said.never ? `the person says never: ${said.never}` : '[the "Do not do" lines from defaults.md]'}`;

const MESSAGE_WORDS = 6;
const cardFrom = (details = {}) => ({
  message: details.message && details.message.trim().split(/\s+/).length <= MESSAGE_WORDS ? details.message.trim() : '',
  hook: details.hook ?? '', turn: details.turn ?? '', peak: details.peak ?? '',
});

const pitchCardText = (card) => `## Pitch card

Phase 1, before the concepts: four plain sentences, in the person's words when they gave them. The film must show each one. A line is not a slogan: it is what the viewer sees and remembers.

- message: ${card.message || '[the one thing to remember, 6 words or fewer; it is also <meta name="message">]'}
- hook: ${card.hook || '[the question the first frame raises, answered at the end]'}
- turn: ${card.turn || '[everyone expects X, until Y; or once, every day, until one day, because of that, until finally]'}
- peak and end: ${card.peak || '[the one intense second, with the message on screen, and what the last second holds]'}`;

const wordsText = (said = {}) => `## In your words

The person's own words, verbatim, never paraphrased. The fresh critic checks the film against these lines: does it do what the person said they wanted?

- never: ${said.never || '[what is wrong with the average film, in their words]'}
- the moment: ${said.moment || '[the moment that made them care]'}
- people get wrong: ${said.wrong || '[what people get wrong about it]'}
- only mine: ${said.mine || '[a word, object or place only they would use]'}
- a film I love: ${said.film || '[the film, and the exact thing in it]'}
- the feeling: ${said.feeling || '[what the viewer feels at the end]'}`;

const ideasText = () => `## Ideas

Phase 5, first part: after the states and before the Board. One row per beat (the world id) and per cut (\`s1 to s2\`), plus one for the film (\`film\`) and one for the hero motion moment. Write the plain meaning, then 4 ideas from 4 different devices (metaphor, transformation, show the invisible, scale shift, personification, literalise, part for whole, reversal, collision, literal), each as \`device: the idea, typicality\` with typicality 0 to 1 (how likely a model with no guidance writes it first). For the \`film\` row, write the product's one verb as the meaning (it merges, it unlocks, it finds): the film acts that verb before it shows any UI. Take every idea from the subject's own world. Chosen is the idea number. Pick one that is not the most typical, and write "because ..." in why. Build the pick: the frames must show it.

| at | meaning | idea 1 (device: idea, typicality) | idea 2 | idea 3 | idea 4 | chosen (1 to 4) | why |
|---|---|---|---|---|---|---|---|
| [s1] | [what the beat says, one sentence] | [device: idea, 0.0] | [device: idea, 0.0] | [device: idea, 0.0] | [device: idea, 0.0] | [n] | [because ...] |`;

const boardText = (card = {}) => `## Board

Phase 5, after the states and before any motion. The board is a plan for time: rhythm, spectacle, transitions, sound. It is not a list of frames. Name each move from prompts/moves (\`prompts/moves/README.md\`), never "fade" by default. Replace every bracket.

Story turn: ${card.turn ? `${card.turn}. ` : ''}setup [s], turn [s], payoff [s]. The turn contradicts what the setup made the viewer expect (a reversal, a reveal, a scale jump); a film with no turn is a list.

Rhythm: cut lengths and holds are NOT all equal. One cut breathes longer than the rest, and holds vary.

| beat | in s | hold s | cut out s (length) |
|---|---|---|---|
| [s1] | [0] | [s] | [s] |

Spectacle: the one big moment at [second]${card.peak ? `, the card says: ${card.peak}` : ''} (also \`<meta name="spectacle">\`). Quiet before it: [1 to 2 s of fewer, slower moves, what stays]. Release after: [what drifts, what stops arriving]. Build it from recipe 15 in prompts/moves/RECIPES.md.

| cut | move (prompts/moves) | what carries the eye | what leaves first | overlap s | camera (push, drift, whip, none) | depth | overshoots (none; a spring only on a thing with mass) | handoff (family: object) |
|---|---|---|---|---|---|---|---|---|
| [s1 to s2] | [move] | [object] | [object] | [0.2] | [kind] | [layers] | [which arrivals] | [family: the one thing that carries over] |

Pick each cut by the feeling it must give (taste/craft/selection.md). Plan its handoff with the skill \`vawe-transitions\` (skills/vawe-transitions/SKILL.md): the family is one of the twelve in taste/craft/transitions.md, the object is the one thing that carries over, and "deliberate cut: <reason>" is a family. Fill the ledger from the handoff column.

| family | cuts |
|---|---|
| [family] | [s1 to s2] |

Sound is part of every film, subtle: small effects on actions, only on the cuts and actions that earn one, plus one for the spectacle. A real recorded effect first: the kit (\`bin/vawe sound --index "<words>"\`), then the free sources in harness/sfx.md. At least one, because \`bin/vawe ship\` refuses a silent film; a synth voice from \`bin/vawe sound\` only when you choose one. No synth bed, pad or chord. A music track only from a file the user gives. Why and how: taste/craft/sound.md.

Gain: leave the column empty to take the voice's default (\`bin/vawe sound\` lists it). Write a number only to move one cue on purpose: \`data-gain\` is absolute dB and replaces the default.

| at s | voice | gain dB | for |
|---|---|---|---|
| [s] | [voice] | | [a cut or the spectacle] |`;

const cutListText = (name, plan) => `## Cut list

Phase 5, the plan for the person's clips: films/${name}/footage.md has each clip's length, shots, loudness and transcript. One row per world: \`in\` and \`out\` are source seconds, \`rate\` is speed. Cut on an action or a word end; hold a clip 1.2 s or more.

| world | clip | in | out | rate | why |
|---|---|---|---|---|---|
${plan.clips.map((c) => `| ${c.id} | ${c.slug} | 0 | ${+(c.end - c.start).toFixed(2)} | 1 | [why this clip, why here] |`).join('\n')}

message: [the one thing the cut makes the viewer remember]`;

const motionText = () => `## Motion pass

Phase 7, after the first draft. Done when \`bin/vawe dev\` shows overshoot-share, live-hold, constant-camera and seam-variety clean or waived with a reason, and you have Read \`bin/vawe frame films/<name>/page.html --cuts\` for every cut. For the spectacle second also run \`bin/vawe frame <page> --moment <s> --onion\` and \`--velocity\`. Check each cut against taste/craft/motion-craft.md; one row per cut, ok, fix or n/a per principle. \`bin/vawe ship\` warns while this table holds a placeholder.

| cut | anticipation (hero) | follow-through, overlap | spacing eased | arcs | secondary action | exits faster | hold alive | camera still | what read flat | what I fixed (or why it stays) |
|---|---|---|---|---|---|---|---|---|---|---|
| [s1 to s2] | [ok] | [ok] | [ok] | [ok] | [ok] | [ok] | [ok] | [ok] | [the strip showed] | [the change, or the reason it stays] |`;

const SKELETON = [['task', 'Task'], ['constraints'], ['card'], ['words'], ['taken'], ['cut'], ['directions'], ['signature'], ['look', 'Look'], ['technique'], ['system'], ['states'], ['ideas'], ['board'], ['motion'], ['swap', 'Keep and swap'], ['spec', 'Spec'], ['acceptance', 'Acceptance'], ['gates', 'Gates'], ['pitfalls', 'Pitfalls'], ['deliver', 'Deliver']];

const heading = (text) => `${text[0].toUpperCase()}${text.slice(1)}`;

function briefText(name, templateRel, questions, sections, answers, measured, recipe = null, variety = {}, edit = null, card = cardFrom(), said = {}) {
  const lines = inputLines(questions, answers);
  const inputs = questions.length || lines.length
    ? lines.join('\n')
    : '- the template has no question bank: write the promise, the moments and the platform';
  const own = Object.fromEntries(sections.map((s) => [s.name, s.body.replaceAll('<name>', name)]));
  const fixed = { taken: takenFromText(), ...(!edit && { technique: techniqueText() }), constraints: constraintsText(answers.request, said), card: pitchCardText(card), words: wordsText(said), ...(edit && { cut: cutListText(name, edit) }), directions: directionsText(name), signature: signatureSection(undefined, variety), system: systemText(name, designStarter(name)), states: statesText(), ideas: ideasText(), board: boardText(card), motion: motionText() };
  const skeleton = SKELETON.filter(([key]) => fixed[key] || measured.sections[key]).map(([key, title]) => (
    fixed[key] ?? `## ${title}\n\n${own[key] ? `${own[key]}\n\n` : ''}${measured.sections[key]}`));
  const rest = sections.filter((s) => !SKELETON.some(([key]) => key === s.name))
    .map((s) => `## ${heading(s.name)}\n\n${own[s.name]}`);
  const tail = `## First draft\n\n${recipe ? `${recipeLine(recipe)}.\n\n` : ''}Taste: taste/build/DIGEST.md (the full card is for the judge). Moves to copy: prompts/moves/README.md. Sound: the Board's sound rows, subtle (rule sound-swell).\n\nbin/vawe dev films/${name}/page.html\n`;
  const head = `# ${name}: brief\n\nTemplate: ${templateRel}. Shape: prompts/ANATOMY.md. Replace each ${UNANSWERED} with the answer, or keep the default. Replace each ${GUESS} with a measured value or your own choice.\n\n## Inputs\n\n${inputs}`;
  return [head, ...skeleton, ...rest, tail].join('\n\n');
}

function readAnswers({ length, aspect }) {
  if (length !== undefined && !(length > 0)) throw new UsageError(`--length must be a number of seconds above 0, got ${length}`);
  if (aspect !== undefined && aspectProblem(aspect)) throw new UsageError(`--aspect ${aspectProblem(aspect)}`);
}

const DETAIL_LINE = /^\s*(?:[-*]\s+|\d+\.\s+)?([a-z]+)\s*:\s*(.+?)\s*$/;

function checkKey(key, where) {
  if (!GIVEN_KEYS.includes(key)) throw new UsageError(`${where}: "${key}" is not a detail; valid: ${GIVEN_KEYS.join(' ')}`);
}

/** The details from an --answers file (markdown or `key: value` lines) and repeated --detail key=value. */
export function readDetails({ answers, detail = [] }) {
  const details = {};
  if (answers) {
    for (const line of fs.readFileSync(answers, 'utf8').split('\n')) {
      const m = line.match(DETAIL_LINE);
      if (m && GIVEN_KEYS.includes(m[1])) details[m[1]] = m[2];
    }
  }
  for (const item of [detail].flat()) {
    const [key, ...value] = item.split('=');
    checkKey(key, '--detail');
    if (!value.length || !value.join('=').trim()) throw new UsageError(`--detail needs key=value, got "${item}"`);
    details[key] = value.join('=').trim();
  }
  return details;
}

// A length in seconds and an aspect written in the format answer, else in the request; flags win over both.
function formatFrom(text = '') {
  const s = text.match(/(\d+(?:\.\d+)?)\s*(?:s|sec|secs|seconds?)\b/);
  const a = text.match(/\b(\d+:\d+)\b/);
  return { length: s ? Number(s[1]) : undefined, aspect: a && isAspect(a[1]) ? a[1] : undefined };
}

/** The seconds the template's Length (or Platform) question names as its default, or undefined. */
export function templateLength(questions) {
  return formatFrom(questions.find((q) => /length|platform/i.test(q.key))?.default).length;
}

function askedFormat(details, request) {
  const [format, ask] = [formatFrom(details.format), formatFrom(request)];
  return { length: format.length ?? ask.length, aspect: format.aspect ?? ask.aspect };
}

const answerCommand = (name, request, from) => `bin/vawe new ${name} --request ${JSON.stringify(request ?? '<the ask>')}${from ? ` --from ${from}` : ''}`;

/** The open details as AskUserQuestion calls; writes nothing. */
export function questionsJson(name, { request, from, details = {}, length, aspect }) {
  const format = askedFormat(details, request);
  const answered = answeredDetails({ request, given: details, length: length ?? format.length, aspect: aspect ?? format.aspect });
  return { calls: questionCalls(unansweredDetails(answered), request), answer_with: `${answerCommand(name, request, from)} --answers <file>` };
}

export function askLines(name, request, from, open) {
  const lines = ['agents: with AskUserQuestion, run --questions-json; without it, write the answers file shown below', '', `vawe new: ${open.length} facts needed before a good brief`, '',
    'Nothing is written yet. Answer these, most film-changing first. Skip an optional one to take a guess.', ''];
  open.forEach((d, i) => {
    lines.push(`${i + 1}. ${d.key}${d.required ? '' : ' (optional)'}: ${d.question}`, `   why: ${d.why}`, `   example: ${d.example}`);
  });
  const base = answerCommand(name, request, from);
  lines.push('', 'Write the answers to a file (Write tool), one `key: value` line each, for example:', ...open.slice(0, 3).map((d) => `  ${d.key}: ${d.example}`), 'then run:', `  ${base} --answers <file>`,
    'or give each one on the command line:', `  ${base} --detail ${open[0].key}="..." --detail ${open[1]?.key ?? open[0].key}="..."`,
    'For an unattended run that guesses instead, add --defaults.', `To start from a finished film instead: vawe new ${name} --template list`);
  return lines;
}

/** A pitched film with no site to capture is an invented subject: the router then skips the launch-from-URL template. */
const studyNamedBy = (request) => {
  const dir = refsDir();
  const ref = namedRef({ dir, briefText: request });
  return ref ? readStudy(ref.id, dir) : null;
};

const routedRequest = (request, card) => (card.message && !/https?:\/\//.test(request ?? '') ? `${request ?? ''} invented` : request);

function chooseTemplate(root, { from, footage, request, name, title, length }) {
  if (footage) return { template: path.join(root, EDIT_TEMPLATE), route: { template: EDIT_TEMPLATE, type: 'edit', why: "--footage names the person's clips", known: true }, length };
  if (from) return { template: path.resolve(from), route: null, length: path.basename(from) === 'beat-sheet.md' ? beatSheetLength({ request, name, title, length }) : undefined };
  const route = pickTemplate({ request, name, title, length }, readRouting(root));
  const recipe = pickRecipe({ request, name, title, length }, readRecipes(root));
  return { template: path.join(root, route.template), route: recipe ? { ...route, recipe } : route, length: route.length };
}

// The starter's face goes into the film's own assets folder: a film carries its files.
function copyFace(root, dir, face) {
  const src = path.join(root, 'assets', 'fonts', face.font);
  ensureFonts(root, [face.font]);
  if (!fs.existsSync(src)) throw new UsageError(`${path.relative(root, src)} is missing and the fetch failed; run: node generators/media/fonts.mjs`);
  fs.mkdirSync(path.join(dir, 'assets'), { recursive: true });
  fs.copyFileSync(src, path.join(dir, 'assets', face.font));
}

const LATER_DOCS = [
  'for the later stages: cuts, the twelve handoff families: taste/craft/transitions.md; moves to copy, with clips: prompts/moves/README.md',
  'sound effects, recorded first: taste/craft/sound.md; lens (depth of field, bloom, LED grid): prompts/moves/lens.md',
  'what to make, by type (use when, length, beats): prompts/types/README.md; skill combos for DESIGN.md: prompts/skill-combos.md',
];

/** The next: line of a new film: its first steps, then where the rest of the loop is. */
const nextAfter = (steps) => nextLine(steps, '. The stages after it are in AGENTS.md, The loop; bin/vawe names the next one after each step.');

export function newFilmLines(name, { page, route, title, guesses = [], asked, request, from, defaulted = [], variety = { lines: [] } }) {
  if (asked) return askLines(name, request, from, asked);
  const lines = [`wrote ${page}, films/${name}/brief.md and films/${name}/directions.html`];
  if (defaulted.length) lines.push(`--defaults: details guessed, not asked: ${defaulted.join(', ')}`);
  if (guesses.length) lines.push(`guessed, each marked "${GUESS}" in brief.md: ${guesses.join(', ')}`);
  if (route) {
    lines.push(`template: ${route.template} (${route.type}: ${route.why})`);
    if (route.recipe) lines.push(recipeLine(route.recipe));
    lines.push(`another film type: delete films/${name}, then bin/vawe new ${name} --from prompts/<template>.md (rows in ${ROUTING}) or --request "<the ask>" --length <s>`);
  }
  if (route?.type === 'edit') {
    return [...lines, '', 'rules for authors: taste/build/DIGEST.md', '', nextAfter(say`${STEP.cut(name)}; then ${STEP.dev(name, page)}`)];
  }
  const advice = [
    `directions: films/${name}/directions.html holds one starter still per family (type, object, graphic); fill the three slots in brief.md, then pick one`,
    ...brandAdvice(`${name} ${title ?? ''}`),
  ];
  const spread = variety.lines.length ? ['', ...variety.lines] : [];
  return [...lines, ...spread, '', 'rules for authors: taste/build/DIGEST.md; the judge scores taste/build/CARD.md; every rule is in taste/README.md', '', ...tasteLines('explore'), '',
    ...adviceBlock(advice, '(advice only)'), '', ...LATER_DOCS, '', nextAfter(say`${STEP.study(name)}; then ${STEP.moves()}`)];
}

const withFootage = (footage, name, details) => (footage ? { show: "the person's own clips, cut as the Cut list says", assets: `${footage.length} clips in films/${name}/footage/ (films/${name}/footage.md)`, ...details } : details);

/** The page length, the shots and the starter page text of a film: an edit film from its clips, any other from its film type. */
function pageOf({ edit, route, length, questions, aspect, title, face, message }) {
  if (edit) return { pageLength: edit.length, beats: edit.beats, html: editStarterPage({ plan: edit, aspect, title, face }) };
  const pageLength = length ?? templateLength(questions);
  const type = starterType(route, pageLength);
  const given = Object.fromEntries(Object.entries({ length: pageLength, aspect, title }).filter(([, v]) => v !== undefined));
  return { pageLength, beats: type && typeBeats(type, pageLength), html: starterPage({ ...given, face, type, message }) };
}

const answersOf = ({ request, length, aspect, title }) => Object.fromEntries([['request', request], ['length', length === undefined ? undefined : `${length} s`], ['aspect', aspect], ['title', title]].filter(([, v]) => v !== undefined));

/**
 * Writes the film folder; returns { page, route, template, length, answered } (route is null when --from chose the template).
 * When a required detail is unanswered and `defaults` is off it writes nothing and returns { asked }.
 */
export function newFilm(name, { from, footage, root, work = root, length, aspect, title, request, details = {}, defaults = false }) {
  if (!/^[a-z0-9][a-z0-9-]*$/.test(name)) throw new UsageError(`film name "${name}" must be lowercase letters, digits and dashes`);
  const dir = path.join(work, 'films', name);
  if (fs.existsSync(path.join(dir, 'page.html'))) throw new UsageError(`${path.relative(work, dir)}/page.html already exists`);
  const format = askedFormat(details, request);
  length ??= format.length;
  aspect ??= format.aspect;
  readAnswers({ length, aspect, title });
  const card = cardFrom(details);
  title ??= card.hook || undefined;
  details = withFootage(footage, name, details);
  const answered = answeredDetails({ request, given: details, length, aspect });
  const open = unansweredDetails(answered);
  if (!defaults && open.some((d) => d.required)) return { asked: open, request, from };
  const { template, route, length: routedLength } = chooseTemplate(root, { from, footage, request: routedRequest(request, card), name, title, length });
  const markdown = fs.readFileSync(template, 'utf8');
  const questions = parseQuestions(markdown);
  length ??= routedLength;
  const face = starterFace(name);
  copyFace(root, dir, face);
  const edit = footage ? editPlan(footage, length) : null;
  const { pageLength, beats, html } = pageOf({ edit, route, length, questions, aspect, title, face, message: card.message });
  const given = Object.fromEntries(Object.entries({ length: pageLength, aspect, title }).filter(([, v]) => v !== undefined));
  fs.writeFileSync(path.join(dir, 'directions.html'), directionsPage(given));
  const answers = answersOf({ request, length, aspect, title });
  const sections = parseSections(markdown);
  const measured = measuredSections({ name, request, title, length: pageLength, beats, face, reference: sections.some((s) => s.name === 'swap'), study: studyNamedBy(request), details, answered });
  const variety = varietyFor(recentFromDisk(work, name), namesBrandKit([request, title, ...Object.values(details)].join(' ')));
  fs.writeFileSync(path.join(dir, 'brief.md'), briefText(name, posixPath(path.relative(root, template)), questions, sections, answers, measured, route?.recipe, variety, edit, card, details));
  fs.writeFileSync(path.join(dir, 'page.html'), html);
  return { variety, page: `films/${name}/page.html`, route, title, ranges: dialRanges(), guesses: measured.guesses, defaulted: defaults ? open.map((d) => d.key) : [], template: posixPath(path.relative(root, template)), length: pageLength, answered: [...answered] };
}
