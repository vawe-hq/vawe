// The verb table for bin/vawe. Each verb names the script it forwards to and the one command to run next.
// build() returns the steps to run in order; a step is { script, args, env }.
import fs from 'node:fs';
import path from 'node:path';
import { UsageError } from './parse.mjs';
import { opt, pageName, PAGE, ASPECT, ASPECT_FLAG, PARAM, DATA, JSON_FLAG } from './helpers.mjs';
import { FRAME } from './frame.mjs';
import { BATCH_VERB } from './batch.mjs';
import { atListProblem } from '../media/see/at-problem.mjs';
import { seeProblem } from '../media/see/one-math.mjs';
import { filmKey, freshImages, summaryLines } from '../lib/critique-summary.mjs';
import { readFindings } from '../lib/findings.mjs';
import { scratch } from '../lib/scratch.mjs';
import { refsDir, refsEmpty, refVideo } from '../lib/refs.mjs';
import { isClipDemo } from '../lib/clip-demo.mjs';
import { planAdvice } from '../lib/dev-window.mjs';
import { STEP, WAIT_STEP, nextStep } from '../live/stage-say.mjs';
import { say, vawe, bare, doc, asText } from '../lib/next-step.mjs';
import { critiqueProblem, critiqueCommandStep, critiqueFreshStep } from '../lib/critique-gate.mjs';
export { commitsBehind } from '../lib/stale-checkout.mjs';

import { WORK } from '../lib/workspace.mjs';
const ROOT = WORK;
const ENGINE_FLAG = { name: 'engine', type: 'string', retired: 'the vawe engine draws every render: leave the flag out' };

/** The sentence for an unknown verb on a checkout that lags main, or '' when it does not. Pure. */
export const staleNote = (behind) => (behind > 0 ? `this checkout is ${behind} commit${behind === 1 ? '' : 's'} behind main: the verb may exist there (git pull or rebase on main)` : '');

export const devFixStep = (reason, [page]) => {
  if (/render slot/i.test(reason)) return say`${vawe('wait', page)}`;
  return say`${vawe('frame', page, '--world', 'all')}`;
};
export const devFix = asText(devFixStep);
/** The steps of `dev --animatic` or `dev --studio`, or null for a draft. */
function devModeSteps(v, page) {
  if (v.animatic && v.studio) throw new UsageError('--animatic and --studio are two modes of dev: run one');
  if (v.fps !== undefined && !v.animatic) throw new UsageError('--fps needs --animatic');
  if (v.port !== undefined && !v.studio) throw new UsageError('--port needs --studio');
  if (v.watch && !v.studio) throw new UsageError('--watch needs --studio');
  if (v.animatic) return [{ script: 'harness/media/animatic.mjs', args: [page, ...opt('--fps', v.fps), ...opt('--out', v.out)] }];
  if (v.studio) return [{ script: 'studio/page-server.mjs', args: [...(v.watch ? ['--watch'] : []), page], env: v.port ? { PORT: String(v.port) } : {} }];
  return null;
}
const devNextStep = (v, [page]) => {
  if (v.animatic) return 'Watch the mp4: each world holds for its planned time; retime the world starts in the page, then bin/vawe dev';
  if (v.studio) return null;
  if (isClipDemo(page)) return nextStep(path.resolve(page), ROOT).step;
  if (v.from != null || v.to != null) return say`${vawe('frame', page, '--moment', '<the second you fixed>')} and Read it; when every named second is fixed: ${STEP.critique(pageName(page), page)}`;
  if (critiqueProblem(page, { root: ROOT })) return say`before anything else: ${critiqueFreshStep(page)} (its own session), or in a separate terminal ${critiqueCommandStep(page)}`;
  const state = nextStep(path.resolve(page), ROOT);
  if (state.stage === 'draft') return STEP.motion(pageName(page), page);
  return state.stage === 'motion' && !/Motion pass/.test(state.why) ? state.step : say`${state.step} (${state.whyStep})`;
};
const devNext = asText(devNextStep);
const readFresh = (file, sinceMs) => (fs.existsSync(file) && fs.statSync(file).mtimeMs >= sinceMs ? readFindings(file) || [] : []);
const critiqueFindingsFile = (page) => path.join(scratch('critique', filmKey(page)), 'findings.json');
function seeSpec(v, film) {
  const specOnly = ['fps', 'elements', 'fast'].find((f) => v[f] !== undefined);
  if (specOnly && !v.spec) throw new UsageError(`--${specOnly} needs --spec`);
  const video = film.endsWith('.mp4') ? film : refVideo(refsDir(), film);
  const out = v.out ?? (film.endsWith('.mp4') ? undefined : path.join(refsDir(), 'spec', film));
  if (!video) throw new UsageError('--spec measures a reference: usage: vawe see <ref.mp4 | ref-id> --spec (ids: vawe refs list)');
  return [{ script: 'harness/media/ref-spec.mjs', args: [video, ...opt('--out', out), ...opt('--fps', v.fps), ...opt('--elements', v.elements), ...(v['no-ocr'] ? [] : ['--ocr']), ...(v.fast ? ['--fast'] : []), ...(v['no-cache'] ? ['--no-cache'] : [])] }];
}

function seeStudy(v, film) {
  if (['spec', 'fps', 'elements', 'fast'].some((f) => v[f] !== undefined)) throw new UsageError('--study prints a measured reference as :root literals; measure first with --spec');
  return [{ script: 'harness/media/ref-study-css.mjs', args: [film] }];
}

function seeProbe(v, film) {
  if (!film.endsWith('.html')) throw new UsageError('--probe reads a page: usage: vawe see <page> --probe --sel <css> --at <s>');
  if (!v.sel) throw new UsageError('--probe needs --sel <css>, the elements to read: vawe see <page> --probe --sel ".card" --at 2.4');
  const problem = atListProblem(v.at ?? '0');
  if (problem) throw new UsageError(problem);
  return [{ script: 'harness/media/see.mjs', args: [film, '--probe', '--sel', v.sel, ...opt('--at', v.at)] }];
}

function seePage(v, film) {
  const flag = v.plan ? '--plan' : '--sync-brief';
  if (!film.endsWith('.html')) throw new UsageError(`${flag} reads a page: usage: vawe see <page> ${flag}${v.plan ? ' [--json]' : ''}`);
  return v.plan ? [{ script: 'harness/media/timeline.mjs', args: [film, ...(v.json ? ['--json'] : [])] }] : [{ script: 'harness/media/spec-sync.mjs', args: [film] }];
}

function templateProblems(v, name) {
  if (v.template === undefined) throw new UsageError(`${v.slot !== undefined ? '--slot' : '--key'} needs --template`);
  const clash = ['from', 'ref', 'footage'].find((f) => v[f] !== undefined);
  if (clash) throw new UsageError(`--template copies a finished film and --${clash} starts another film type: run one`);
  if (v.template !== 'list' && !name) throw new UsageError('missing <name>; usage: vawe new <name> --template <id>');
}

function newSteps(v, [name]) {
  const other = v.footage && ['from', 'ref'].find((f) => v[f] !== undefined);
  if (other) throw new UsageError(`--footage starts an edit film from the person's clips and --${other} picks another film type: run one`);
  if (v.footage && !name) throw new UsageError('--footage needs a <name>: vawe new <name> --footage <folder|clip>...');
  if (v.key !== undefined || v.slot !== undefined || v.template !== undefined) { templateProblems(v, name); return null; }
  if (!name) throw new UsageError('missing <name>; usage: vawe new <name> [flags]');
  if (v.ref) return [{ script: 'harness/dev/recreation-new.mjs', args: [], env: { TYPE: 'recreation', NAME: name, REF: v.ref, ...(v.score ? { SCORE: '1' } : {}) } }];
  return null;
}

/** Step scripts bin/vawe calls in-process: each exports `run` (harness/lib/step.mjs). A script is listed here, never probed, because importing a script that has no `run` would start it. */
export const IN_PROCESS = new Set(['harness/live/ship-approval.mjs', 'harness/live/study-gate.mjs']);

export const VERBS = [
  {
    tier: 'core',
    name: 'new', summary: 'use when you start a film or recreate a reference mp4: writes page.html and brief.md',
    positional: [{ name: 'name', help: 'film name, lowercase with dashes' }],
    flags: [
      { name: 'from', type: 'path', default: 'the guides/ROUTING.md row that --request, the name and --length point at; a sting when none does', help: 'prompts/<template>.md whose inputs section becomes brief.md', kind: 'file' },
      { name: 'request', type: 'string', help: 'the ask in its own words: picks the template when --from is absent, and goes into brief.md' },
      { name: 'answers', type: 'path', help: 'a markdown or `key: value` file with the details the request leaves open (subject, message, show, format, assets, ending)', kind: 'file' },
      { name: 'detail', type: 'string', repeat: true, help: 'one answer as key=value, repeatable; same keys as --answers' },
      { name: 'defaults', type: 'bool', help: 'unattended run: guess every open detail, marked (guess: change me), instead of printing the questions' },
      { name: 'questions-json', type: 'bool', help: 'print the open details as AskUserQuestion calls (JSON, at most 4 questions each) and write nothing' },
      { name: 'footage', type: 'string', repeat: true, help: 'the person\'s clips (a folder or an mp4, repeatable): they are copied to films/<name>/footage/, logged to footage.md, and the film starts from prompts/edit-from-clips.md with a Cut list and a starter page of one world per clip' },
      { name: 'template', type: 'string', help: 'start from a finished template: its id, or `list` to see the ids (free ones are in templates/, Pro ones come from vawe.dev)' },
      { name: 'key', type: 'string', help: 'with --template: the Pro license key; else env VAWE_KEY, else ~/.vawe/key' },
      { name: 'slot', type: 'string', repeat: true, help: 'with --template: put your own picture or clip in one of its media slots as key=path, repeatable; an image is resized and cropped from the centre to the slot size, a video is cut or looped to the slot length; a wrong key lists the valid ones' },
      { name: 'ref', type: 'path', help: 'recreate this reference mp4: writes films/recreations/<name> with SPEC.md', kind: 'file' },
      { name: 'length', type: 'number', help: 'film length in seconds: written to brief.md and the page duration meta' },
      { name: 'aspect', type: 'string', help: 'a W:H ratio of whole numbers (16:9 9:16 1:1 4:5 4:3 are the common ones): written to brief.md and the page aspect meta' },
      { name: 'title', type: 'string', help: 'the starter headline: written to brief.md and the page' },
      { name: 'score', type: 'bool', help: 'with --ref: also render the starter and score it against the reference (slow)' },
      { name: 'from-url', type: 'string', retired: 'save the screenshots yourself (a browser, or your agent) into films/<name>/assets/site/ and start from --from prompts/brand-launch-from-url.md' },
    ],
    example: 'vawe new my-launch --from prompts/story-explainer.md   |   vawe new acme-launch --request "a launch film for acme"   |   vawe new trip-edit --footage ~/Movies/trip --request "a 20 s edit of my trip"',
    build: newSteps,
  },
  {
    tier: 'core',
    name: 'see', summary: 'use when you read a film, page or reference as numbers (shots, motion, light, type, sound); --vs, --plan, --probe, --spec',
    positional: [{ name: 'film', required: true, help: 'a rendered mp4, a page (its draft is rendered first when missing or older than the page), or a reference id from vawe refs list' }],
    flags: [
      { name: 'vs', type: 'string', help: 'a second film (same kinds as <film>), usually the reference: both are read, with a delta per measure, one advice line per delta and paired images of the same moment' },
      { name: 'at', type: 'string', help: 'a moment, or a comma list of them (1.2,3.4): adds its native frame, a strip, an onion and an edge zoom (with --vs, the same moment of both)' },
      { name: 'at-b', type: 'string', help: 'with --vs and --at: the second of the second film; one second for every --at moment, or one for each' },
      { name: 'from', type: 'string', help: 'start second: shots before it are left out of the report and the images' },
      { name: 'to', type: 'string', help: 'end second: shots after it are left out of the report and the images' },
      { name: 'draft', type: 'path', help: 'for a page: read this mp4 as its draft instead of out/<name>-draft.mp4', kind: 'file' },
      { name: 'out', type: 'path', default: 'out/see/<name>', help: 'folder for see.md, see.json and the images' },
      { name: 'no-ocr', type: 'bool', help: 'skip reading the words (OCR runs by default when tesseract is installed)' },
      { name: 'no-cache', type: 'bool', help: 'measure again even if this film and the code were measured before (the result is cached by content hash)' },
      { name: 'spec', type: 'bool', help: 'a reference mp4 only, nothing else is read: measure it into SPEC.md and spec.json (with --out, --no-ocr, --no-cache, --fps, --elements, --fast)' },
      { name: 'study', type: 'bool', help: 'a reference id measured with --spec: print its palette, shot times and key move as :root custom properties to paste into a page' },
      { name: 'fps', type: 'number', default: 'the video rate', help: 'with --spec: frame rate for the tables' },
      { name: 'elements', type: 'number', default: 6, help: 'with --spec: moving elements to track' },
      { name: 'fast', type: 'bool', help: 'with --spec: half the analysis width and OCR samples, for iteration' },
      { name: 'probe', type: 'bool', help: 'a page only, nothing else is read: print the box, opacity, transform, filter and animation progress of every element matching --sel at --at; use it instead of a throwaway page.evaluate script' },
      { name: 'sel', type: 'string', help: 'with --probe: the CSS selector of the elements to read' },
      { name: 'plan', type: 'bool', help: 'a page only, nothing else is read: no render, the worlds, the cut rhythm, the spectacle and every audio cue as text (3 s)' },
      { name: 'json', type: 'bool', help: 'with --plan: print the same data as JSON' },
      { name: 'sync-brief', type: 'bool', help: 'a page only, nothing else is read: write the times the last draft measured into the brief\'s Words and Objects tables (after you retimed on purpose)' },
    ],
    example: 'vawe see out/my-launch.mp4   |   vawe see films/my-launch/page.html --vs <ref-id>   |   vawe see <ref-id> --at 2.4   |   vawe see refs/ad.mp4 --spec',
    build: (v, [film]) => {
      if (v.json && !v.plan) throw new UsageError('--json needs --plan');
      if (v.sel && !v.probe) throw new UsageError('--sel needs --probe');
      if (v.study) return seeStudy(v, film);
      if (v.spec || ['fps', 'elements', 'fast'].some((f) => v[f] !== undefined)) return seeSpec(v, film);
      if (v.probe) return seeProbe(v, film);
      if (v.plan || v['sync-brief']) return seePage(v, film);
      const problem = seeProblem({ at: v.at, atB: v['at-b'], from: v.from, to: v.to, vs: v.vs });
      if (problem) throw new UsageError(problem);
      return [{ script: 'harness/media/see/one.mjs', args: [film, ...opt('--vs', v.vs), ...opt('--at', v.at), ...opt('--at-b', v['at-b']), ...opt('--from', v.from), ...opt('--to', v.to), ...opt('--draft', v.draft), ...opt('--out', v.out), ...(v['no-ocr'] ? ['--no-ocr'] : []), ...(v['no-cache'] ? ['--no-cache'] : [])] }];
    },
    next: asText((v, [film]) => (v.plan ? say`fix a flagged rhythm or a cue in the wrong world, then ${vawe('sound', film, '--waveform')} to check each sound on its event` : v.probe ? say`compare the numbers with the move you meant; ${bare('frame', '<page>', '--moment', '<s>')} shows the frames through that second` : v.spec ? say`mark every SPEC.md line KEEP or CHANGE, then ${bare('new', '<name>')} and rebuild` : v['sync-brief'] ? say`${vawe('dev', film)}; the changed cells end in *` : v.vs ? say`Read see.md, then every image path in it at full size, each with the numbers under it; act on the advice lines (each names the page literal), then ${bare('see')} again` : say`Read see.md, then every image path in it at full size, each with the numbers under it; ${bare('see', '<film>', '--vs', '<ref id>')} puts a reference beside it`)),
  },
  FRAME,
  {
    tier: 'core',
    name: 'footage', summary: 'use when the film holds your own clips: add makes seekable proxies, log writes footage.md, captions times words',
    positional: [{ name: 'action', required: true, help: 'add (clips or folders into proxies), log (footage.md) or captions (captions.json, .srt, .vtt)' }, { name: 'film', required: true, help: 'film name or films/<name> folder' }],
    rest: true,
    flags: [
      { name: 'full', type: 'bool', help: 'with add: keep up to 3840 wide (2160 high for a portrait clip) instead of 1920 by 1080. A screen recording (UI, text) gets this and a 4:4:4 proxy without the flag' },
      { name: 'from', type: 'path', default: 'the transcripts of the clips the page plays', help: 'with captions: an .srt or .vtt file, its times in film seconds (with --clip, in that clip\'s source seconds)', kind: 'file' },
      { name: 'clip', type: 'string', help: 'with captions: only the clip footage/<clip>.mp4, mapped through its data-at, data-trim, data-trim-end and data-rate' },
      { name: 'aspect', type: 'string', default: 'the page meta, else 16:9', help: 'with captions: the frame the lines are cut for' },
      { name: 'max-chars', type: 'number', default: '42 wide, 32 square, 22 portrait', help: 'with captions: characters a line, two lines at most' },
    ],
    example: 'vawe footage add my-film ~/Movies/trip/   |   vawe footage log my-film   |   vawe footage captions my-film',
    build: (v, [action, film, ...clips]) => {
      if (!['add', 'log', 'captions'].includes(action)) throw new UsageError(`unknown action "${action}": add, log or captions`);
      if (v.full && action !== 'add') throw new UsageError('--full goes with add');
      const captionFlags = ['from', 'clip', 'aspect', 'max-chars'].filter((f) => v[f] !== undefined);
      if (captionFlags.length && action !== 'captions') throw new UsageError(`--${captionFlags[0]} goes with captions`);
      if (action === 'captions' && clips.length) throw new UsageError(`unexpected argument "${clips[0]}": a subtitle file goes in --from, a clip in --clip`);
      return [{ script: 'harness/media/footage-cli.mjs', args: [action, film, ...clips, ...(v.full ? ['--full'] : []), ...captionFlags.flatMap((f) => [`--${f}`, String(v[f])])] }];
    },
    next: asText((v, [action, film]) => (action === 'add' ? vawe('footage', 'log', film) : action === 'captions' ? say`mountCaptions() from core/text/captions.js in page.html (films/examples/captions/page.html shows it), then ${vawe('dev', `${film.includes('/') ? film : `films/${film}`}/page.html`)}` : say`fill the brief's "Cut list" in ${doc(film, 'brief.md', 'edit')} from footage.md, then point each <video src="footage/<slug>.mp4"> at it; ${vawe('footage', 'captions', film)} captions the speech`)),
  },
  {
    tier: 'core',
    name: 'gen', summary: 'use when a film needs a generated picture or clip: paid, sends with --yes',
    positional: [{ name: 'kind', help: 'image, video or all (each numbered line of films/<film>/pictures.md); none lists the services and their key variables' }, { name: 'prompt', help: 'what to make, in quotes' }],
    flags: [
      { name: 'film', type: 'string', help: 'film name or films/<name> folder: the file goes to its assets/gen/' },
      { name: 'yes', type: 'bool', help: 'send the request (it can cost money); without it the request is only shown' },
      { name: 'service', type: 'string', default: 'the one with a key', help: 'higgsfield, fal, kie, openai or gemini' },
      { name: 'model', type: 'string', help: 'another model of the same service with the same input fields' },
      { name: 'from', type: 'string', help: 'a png, jpg or webp to start from, in the film folder or a path; it is sent to the service' },
      { name: 'seconds', type: 'number', default: '5', help: 'with video: clip length' },
      { name: 'aspect', type: 'string', default: 'the page meta, else 16:9', help: 'W:H; the nearest of 16:9, 9:16 and 1:1 is asked for' },
      { name: 'name', type: 'string', default: 'from the prompt', help: 'file name without the extension' },
      { name: 'again', type: 'bool', help: 'make a new one for a request that was made before (a new charge)' },
      { name: 'max', type: 'number', help: 'with all: send at most this many new requests' },
    ],
    example: 'vawe gen image "a wheat field at dawn" --film my-film   |   vawe gen image "a wheat field at dawn" --film my-film --name field --yes',
    build: (v, positional) => [{ script: 'harness/media/gen.mjs', args: [...Object.entries(v).flatMap(([name, value]) => (value === true ? [`--${name}`] : [`--${name}=${value}`])), '--', ...positional] }],
    next: asText((v, [kind]) => (!kind ? say`set the key of one service, then ${vawe('gen', 'image', '"<prompt>"', '--film', '<name>')}` : v.yes ? say`check each picture at full size, put it in page.html, then ${vawe('dev', 'films/<name>/page.html')}` : say`read the request, then run the same command with --yes`)),
  },
  {
    tier: 'core',
    name: 'dev', summary: 'draft render: half size, 30 fps, with sound; also writes a key-frame sheet PNG next to it; --animatic, --studio',
    positional: [PAGE],
    flags: [
      { name: 'from', type: 'number', help: 'start second' },
      { name: 'to', type: 'number', help: 'end second' },
      ASPECT_FLAG,
      { name: 'lock-length', type: 'bool', help: 'write the found length of a duration="auto" page into its meta, so a cut to music can fix it' },
      { name: 'silent', type: 'bool', help: 'picture-only draft: leave the audio tags out of the mix (faster)' },
      { name: 'whole', type: 'bool', help: 'accepted and ignored: dev always renders the whole film, whatever the plan holds' },
      { name: 'small', type: 'bool', help: 'encode the draft about 5x smaller for a file to post, such as an og:video share loop (x264 preset fast, CRF 24; about 0.2 s more encode for 5 s)' },
      ENGINE_FLAG,
      PARAM,
      DATA,
      { name: 'out', type: 'path', default: 'out/<name>-draft.mp4, or out/<name>-draft-<from>-<to>.mp4 for a range (out/<name>-animatic.mp4 with --animatic)', help: 'output file' },
      { name: 'animatic', type: 'bool', help: 'instead of a draft: the key frame of each world held for its planned span, hard cuts, silent, in a few seconds, to check the timing before you animate' },
      { name: 'fps', type: 'number', default: 10, help: 'with --animatic: frame rate of the animatic' },
      { name: 'studio', type: 'bool', help: 'instead of a draft: a live scrubbable preview that edits the page literals in place (Ctrl-C stops it)' },
      { name: 'port', type: 'number', default: 8799, help: 'with --studio: http port' },
      { name: 'watch', type: 'bool', help: 'with --studio: auto-follow the most recently edited film' },
      { name: 'fast', type: 'bool', help: 'run only the fast checks (page errors, text size and collisions, still windows, tail tiles, smoothness, motion lint on declared animations)' },
      { name: 'full', type: 'bool', help: 'also run the ship-tier checks: per-frame box motion lint, object tracks, loudness and peak' },
      { name: 'taste', type: 'bool', help: 'also print the taste lines (they are always in out/<name>.dev.md)' },
      { name: 'no-judge', type: 'bool', help: 'skip the stills judge that dev runs on the three directions, once per change of directions.html or their brief lines (about 25 s)' },
      JSON_FLAG,
    ],
    example: 'vawe dev films/my-launch/page.html --from 2 --to 6   |   vawe dev films/my-launch/page.html --animatic   |   vawe dev films/my-launch/page.html --studio',
    build: (v, [page]) => {
      const mode = devModeSteps(v, page);
      if (mode) return mode;
      const advice = planAdvice(path.resolve(page), { root: ROOT });
      return [
      { script: 'harness/live/study-gate.mjs', args: [page] },
      { script: 'harness/live/dev-warn.mjs', args: [page] },
      { label: advice, script: 'harness/media/render-page.mjs', args: [page, ...(v.out ? [v.out] : []), ...opt('--aspect', v.aspect), ...opt('--from', v.from), ...opt('--to', v.to), ...(v.silent ? ['--silent'] : []), ...(v.small ? ['--small'] : []), ...(v['lock-length'] ? ['--lock-length'] : []), ...(v.fast ? ['--fast'] : []), ...(v.full ? ['--full'] : []), ...(v.taste ? ['--taste'] : [])] },
      ...(v['no-judge'] ? [] : [{ script: 'harness/media/directions-judge.mjs', args: [page] }]),
      { script: 'harness/live/dev-end.mjs', args: [page] },
      ];
    },
    next: devNext,
    fix: devFix,
  },
  {
    tier: 'core',
    name: 'ship', summary: 'final render: 60 fps, motion blur, audio mixed; refused until a fresh review and the owner approval',
    positional: [{ name: 'page', required: true, help: 'films/<name>/page.html' }],
    flags: [
      { name: 'aspect', type: 'string', default: 'the page meta, else 16:9', help: `${ASPECT}, or all for one file each` },
      ENGINE_FLAG,
      PARAM,
      DATA,
      { name: 'out', type: 'path', default: 'out/<name>.mp4', help: 'output file (not with --aspect all)' },
      { name: 'master', type: 'string', help: 'prores: also write <name>.prores.mov, ProRes 422 HQ tagged bt709, next to the mp4 (a layer render is already ProRes 4444)' },
      { name: 'wait', type: 'bool', help: 'block until the render ends instead of running it in the background' },
      { name: 'status', type: 'bool', retired: 'wait for the render with bin/vawe wait <page> (it returns within 100 seconds; on STILL RUNNING run it again)' },
      { name: 'profile', type: 'bool', help: 'print the wall ms per frame and the mean ms of each stage (seek, style, layout, paint, draw, encode)' },
      JSON_FLAG,
    ],
    example: 'vawe ship films/my-launch/page.html --aspect all   (then: vawe wait films/my-launch/page.html)',
    build: (v, [page]) => {
      if (v.master !== undefined && v.master !== 'prores') throw new UsageError(`unknown --master ${v.master}; valid: prores`);
      const args = [page, ...(v.out ? [v.out] : []), ...(v.profile ? ['--profile'] : []), ...opt('--master', v.master), ...opt('--aspect', v.aspect)];
      const before = [{ script: 'harness/live/ship-approval.mjs', args: [page] }, { script: 'harness/live/ship-warn.mjs', args: [page] }];
      return [...before, v.wait ? { script: 'harness/media/render-page.mjs', args: [...args, '--final'] } : { script: 'harness/media/ship-job.mjs', args: ['start', ...args] }];
    },
    fix: asText((reason, [page]) => (page?.endsWith('.html') && !/ship refused/.test(reason) ? vawe('dev', page) : null)),
    next: asText((v, [page]) => {
      if (v.wait) return critiqueFreshStep(page);
      return say`rendering in the background: ${vawe('wait', page)} (one call waits up to 100 seconds, then says STILL RUNNING: call it again; run it alone, not in parallel); ${WAIT_STEP}`;
    }),
  },
  {
    tier: 'core',
    name: 'wait', summary: 'use when a render or critique is running, instead of sleep or ps: prints its result line',
    positional: [{ name: 'page|film', required: true, help: 'films/<name>/page.html, or the film name; a call returns after 100 seconds with a STILL RUNNING line and a progress line every 20 seconds: call it again' }],
    flags: [JSON_FLAG],
    example: 'vawe wait films/my-launch/page.html   |   vawe wait my-launch   |   vawe wait my-launch --json',
    build: (v, [film]) => [{ script: 'harness/media/ship-job.mjs', args: ['wait', film] }],
    next: asText(() => WAIT_STEP),
  },
  {
    tier: 'core',
    name: 'critique', summary: 'use when a draft is ready for fresh eyes: phone sheet, strip, loop seam, measured deltas; --fresh starts a critic session',
    positional: [PAGE],
    flags: [
      { name: 'ref', type: 'path', help: 'reference mp4 to measure against (default: the reference the brief names)', kind: 'file' },
      { name: 'at', type: 'string', default: 'auto', help: 'seconds for the strip, or auto' },
      { name: 'from', type: 'number', help: 'with --ref: match only from this second' },
      { name: 'to', type: 'number', help: 'with --ref: match only to this second' },
      { name: 'final', type: 'bool', help: 'with --ref: match the full-size render; a pass unlocks vawe ship' },
      { name: 'fresh', type: 'bool', help: 'after the views, start a separate headless claude session (Read tool only) that critiques the draft and writes out/<film>.critique-<n>.md ending in REJECT or PASS; about 1 to 5 min; exit 2 when the claude CLI is missing; the ship gate accepts it from your own session' },
      { name: 'model', type: 'string', default: 'the claude CLI default', help: 'with --fresh: the model the critic session runs' },
    ],
    defaultRef: (v, [page]) => page,
    example: 'vawe critique films/my-launch/page.html --ref refs/ad.mp4 --at 4.2   |   vawe critique films/my-launch/page.html --fresh',
    build: (v, [page]) => (v.model && !v.fresh ? (() => { throw new UsageError('--model needs --fresh'); })() : [
      { label: 'page code traps', script: 'quality/gates/anim-traps.mjs', args: [page] },
      { label: 'phone sheet, strip and loop seam (renders a draft with audio when the last one is stale or silent; 1 to 3 min)', script: 'harness/media/see.mjs', args: [page, '--phone', '--strip', v.at || 'auto', '--loop'] },
      v.ref
        ? { label: 'motion against the reference (1 to 3 min)', advice: true, script: 'harness/media/see.mjs', args: [page, '--dom', '--ref', v.ref, ...opt('--from', v.from), ...opt('--to', v.to), ...(v.final ? ['--final'] : [])] }
        : { label: 'measured deltas', script: 'harness/media/see.mjs', args: [page, '--measure'] },
      { label: 'page-check: text, cues, spectacle, cuts (1 to 3 min)', script: 'quality/gates/page-check.mjs', args: [page, ...opt('--ref', v.ref)], env: { VAWE_FINDINGS_OUT: critiqueFindingsFile(page) } },
      ...(v.fresh ? [{ label: 'fresh critic session (1 to 15 min)', script: 'harness/media/critic-fresh.mjs', args: [page, '--since', String(Date.now()), ...opt('--ref', v.ref), ...opt('--model', v.model)] }] : []),
    ]),
    report: (v, [page], sinceMs) => summaryLines(
      readFresh(critiqueFindingsFile(page), sinceMs),
      freshImages(scratch('see', filmKey(page)), sinceMs),
    ),
    next: asText((v, [page]) => (v.fresh
      ? say`Read the critique file above, fix its top five with ${vawe('dev', page, '--from', 's', '--to', 's')}`
      : say`look at the sheets above, or start a critic session with ${STEP.critique(pageName(page), page)}`)),
  },
  {
    tier: 'core',
    name: 'refs', summary: 'use when you study references before you design: list them, print the settled frame of every shot, add a film',
    positional: [{ name: 'action', required: true, help: 'list, index (build refs.json from the folder), add, find (search yt-dlp for short reference films, never downloads), or frames (the settled full-size frame of each shot, into frames/<id>/ with a frames.json manifest; prints every absolute path)' }, { name: 'source', help: 'with add: an mp4 file or a URL (yt-dlp, 360p); with find: the search words; with frames: one film id (default: every film in scope); with list: one film id, whose frame paths it prints' }],
    flags: [
      { name: 'type', type: 'string', help: 'with add: product (product and UI launch films) or brand (idents, brand and studio films); left out, the film is added with no type and a brief does not pick it' },
      { name: 'title', type: 'string', help: 'with add: the film title' },
      { name: 'kind', type: 'string', help: 'with find: a template kind from harness/data/ref-keywords.json (runs up to 3 of its phrases)' },
      { name: 'all', type: 'bool', help: 'with find --kind: run every phrase of the kind' },
      { name: 'max-s', type: 'string', help: 'with find: longest film in seconds (default 45)' },
      { name: 'n', type: 'string', help: 'with find: results asked per phrase (default 8)' },
      { name: 'no-measure', type: 'bool', help: 'with add: only download and record the film (no ref-spec, no OCR); measure it later with vawe see <id>' },
    ],
    example: 'vawe refs find "kinetic typography promo" --max-s 30   |   vawe refs find --kind logo-sting   |   vawe refs list [id]   |   vawe refs frames u6iro1jHujs   |   vawe refs add https://youtu.be/xxxx --type product --title "Linear Agent"   |   vawe refs add <url> --no-measure',
    build: (v, [action, source]) => [{ script: 'harness/dev/refs.mjs', args: [action, ...(source ? [source] : []), ...opt('--type', v.type), ...opt('--title', v.title), ...opt('--kind', v.kind), ...(v.all ? ['--all'] : []), ...opt('--max-s', v['max-s']), ...opt('--n', v.n), ...(v['no-measure'] ? ['--no-measure'] : [])] }],
    next: asText((v, [action]) => (action === 'find' ? say`${vawe('refs', 'add', '<url>')} for the top row, then ${vawe('see', '<id>', '--spec')}` : action === 'add' ? say`${vawe('see', '<id>', '--spec')} (the id is on the added line); ${vawe('refs', 'list')}` : action === 'list' && refsEmpty(refsDir()) ? say`${vawe('frame', 'films/examples/colour-sting/page.html', '--world', 'all', '--full')}, then Read the stills at full size before you design` : action === 'list' ? say`${vawe('refs', 'frames')}, then Read the absolute paths it prints (one per frame) at full size before you design; ${vawe('frame', '<id>', '--cuts')} shows how the film moves through each cut` : action === 'frames' ? 'Read the frames at full size; write what you take from which frame before you design' : vawe('refs', 'list'))),
  },
  {
    tier: 'core',
    name: 'check', summary: 'use when you run one named gate or report; bare lists the gates',
    positional: [{ name: 'name', help: 'gate name, then that gate\'s own args' }],
    flags: [], raw: true,
    example: 'vawe check anim-traps films/my-launch/page.html',
    build: (v, args) => [{ script: 'harness/lib/check-gate.mjs', args }],
  },
  {
    tier: 'core',
    name: 'sound', summary: 'use when you choose, check or cut to sound: voices, beat grid, cues of a page, --sfx, --lab',
    positional: [{ name: 'input', required: false, help: 'an audio file (m4a, mp3, wav), an mp4 with audio, a reference id from vawe refs list, or a page (reads its <audio loop> bed, the synth cues as separate rows, and the page\'s own cuts); none: list the synth voices for <audio data-synth>' }],
    flags: [
      { name: 'cuts', type: 'string', help: 'a page (exact worlds from the DOM), an mp4 or a reference id (shot cuts): a table per cut with the nearest hit and beat line, offset in ms and frames, verdict, and the second to move each off cut to' },
      { name: 'from', type: 'number', help: 'start second of the window' },
      { name: 'to', type: 'number', help: 'end second of the window' },
      { name: 'at', type: 'string', help: 'a page: comma-separated seconds, for example 0.8,2.75: the cues sounding there, how far into each and its level in dB' },
      { name: 'waveform', type: 'bool', help: 'a page: one PNG of the mixed waveform, loudness curve, world starts and a tick per cue; prints LUFS and true peak' },
      { name: 'out', type: 'path', default: 'out/see/<name>, or out/<film>-waveform.png with --waveform', help: 'folder for sound.md, sound.json and sound.png, or the PNG path with --waveform' },
      { name: 'levels', type: 'path', help: 'a track: write its level, bass, treble and hits as short lists (JSON, 30 values a second) for a picture that moves with the sound, for example films/<name>/assets/levels.json; read by core/beats/levels.js and the `sound` option of gradientField' },
      { name: 'no-cache', type: 'bool', help: 'read the track again even if this file and the code were read before' },
      { name: 'sfx', type: 'bool', help: 'instead of reading: trim, pitch, fade and level the <input> effect file into the film\'s assets/sfx/ as mp3 and print the <audio> line to paste; needs --film' },
      { name: 'film', type: 'string', help: 'with --sfx: the page or film name that gets the file in its assets/sfx/' },
      { name: 'trim', type: 'string', help: 'with --sfx: a,b in seconds of the source, for example 0.1,0.6' },
      { name: 'dur', type: 'number', help: 'with --sfx: target beat duration in seconds (pitch-preserving time-stretch)' },
      { name: 'hp', type: 'number', help: 'with --sfx: highpass cutoff in Hz after stretching (e.g. 60)' },
      { name: 'lp', type: 'number', help: 'with --sfx: lowpass cutoff in Hz after stretching (e.g. 12000)' },
      { name: 'fade-in', type: 'number', help: 'with --sfx: seconds of fade in' },
      { name: 'fade-out', type: 'number', help: 'with --sfx: seconds of fade out' },
      { name: 'pitch', type: 'number', help: 'with --sfx: semitones, 12 is an octave up; the speed moves with the pitch' },
      { name: 'gain', type: 'number', help: 'with --sfx: dB added to the level' },
      { name: 'peak', type: 'number', help: 'with --sfx: set the loudest sample to this dBFS, for example -6 (not with --gain)' },
      { name: 'name', type: 'string', help: 'with --sfx: the output name (default: the input name)' },
      { name: 'index', type: 'bool', help: 'instead of reading: the effects in sounds/index.json (listed in sounds/README.md); alone, each action with its count; with an action as <input> (for example tap, whoosh, paper), a picked file and the <audio> line; with words (for example "paper tear"), every effect whose name, action, tags or uses hold all of them' },
      { name: 'measure', type: 'bool', help: 'with --index: measure every file (length, peak, leading and trailing silence) and store it in sounds/index.json' },
      { name: 'lab', type: 'bool', help: 'instead of reading: render every synth cue to out/sound-lab/*.wav and open the lab to listen and mark verdicts' },
    ],
    example: 'vawe sound assets/bed.m4a --cuts films/my-launch/page.html   |   vawe sound films/my-launch/page.html   |   vawe sound films/my-launch/page.html --at 0.8,2.75   |   vawe sound ~/Downloads/click.wav --sfx --film films/my-launch/page.html --trim 0.05,0.4 --fade-out 0.08 --pitch 3 --peak -6 --name click-high   |   vawe sound   |   vawe sound --index [tap]   |   vawe sound --index "paper tear"   |   vawe sound --lab',
    build: (v, [input]) => {
      if (v.lab) return [{ script: 'harness/dev/sound-lab.mjs', args: [] }];
      if (v.measure && !v.index) throw new UsageError('--measure needs --index: usage: vawe sound --index --measure');
      if (v.index) return [{ script: 'harness/lib/sound-index.mjs', args: [...(input ? [input] : []), ...(v.measure ? ['--measure'] : [])] }];
      const sfxFlag = ['film', 'trim', 'dur', 'hp', 'lp', 'fade-in', 'fade-out', 'pitch', 'gain', 'peak', 'name'].find((f) => v[f] !== undefined);
      if (v.sfx) {
        if (!input) throw new UsageError('missing <input>; usage: vawe sound <file> --sfx --film films/my-launch/page.html [--trim a,b] [--dur s] [--hp Hz] [--lp Hz] [--fade-in s] [--fade-out s] [--pitch st] [--gain dB | --peak dB]');
        if (!v.film) throw new UsageError('missing --film <page|name>; usage: vawe sound <file> --sfx --film films/my-launch/page.html [--trim a,b] [--dur s] [--hp Hz] [--lp Hz] [--fade-in s] [--fade-out s] [--pitch st] [--gain dB | --peak dB]');
        return [{ script: 'harness/media/sfx.mjs', args: [input, '--film', v.film, ...opt('--trim', v.trim), ...opt('--dur', v.dur), ...opt('--hp', v.hp), ...opt('--lp', v.lp), ...opt('--fade-in', v['fade-in']), ...opt('--fade-out', v['fade-out']), ...opt('--pitch', v.pitch), ...opt('--gain', v.gain), ...opt('--peak', v.peak), ...opt('--name', v.name)] }];
      }
      if (sfxFlag) throw new UsageError(`--${sfxFlag} needs --sfx`);
      const view = Boolean(v.at || v.waveform);
      if (!input) {
        if (view || v.cuts) throw new UsageError('give a page: usage: vawe sound <page> --at 0.8,2.75 | --waveform');
        return [{ script: 'harness/dev/list-assets.mjs', args: ['sounds'] }];
      }
      if (view) {
        if (!input.endsWith('.html')) throw new UsageError('--at and --waveform read a page: usage: vawe sound <page> --at 0.8,2.75 | --waveform');
        return [{ script: 'harness/media/audio-view.mjs', args: [input, ...opt('--at', v.at), ...(v.waveform ? ['--waveform'] : []), ...opt('--out', v.out)] }];
      }
      return [{ script: 'harness/media/sound.mjs', args: [input, ...opt('--cuts', v.cuts), ...opt('--from', v.from), ...opt('--to', v.to), ...opt('--out', v.out), ...opt('--levels', v.levels), ...(v['no-cache'] ? ['--no-cache'] : [])] }];
    },
    next: asText((v, [input]) => (v.levels ? 'in the page: gradientField({ ...look, sound: { rise: [\'bass\', 0.2] } }, { levels })' : v.lab ? 'verdicts are kept in quality/baselines/sound-verdicts.json' : v.index ? 'paste the <audio> line into the page and set data-at to the second of the action' : v.sfx ? say`set data-at on the <audio> line, then ${vawe('sound', '<page>', '--at', '<s>')} to check the cue sounds on its event` : !input ? say`a voice goes in <audio data-synth="name" data-at="s">; ${bare('sound', '<track>')} gives the beat grid and hits of a music file the user gave`
      : v.at || v.waveform ? (v.waveform ? 'Read the PNG: each orange tick must sit on the dashed world line of its visual event; move a cue with data-at or data-on' : 'a cue 0 s into itself starts at that second; move one that is off its event with data-at')
        : say`Read sound.md and sound.png; put each cut on a hit or a beat line at the frame the cut table names, then ${bare('sound', '<track>', '--cuts', '<page>')} again`)),
  },
];

/** Verbs bin/vawe runs itself before it reads the table: they start a long-lived program and take their own argv, so they have no build step. */
export const SERVED_VERBS = [
  BATCH_VERB,
  { tier: 'served', name: 'mcp', summary: 'serve the film tools to an MCP client over stdio', positional: [], flags: [], raw: true, example: 'vawe mcp' },
  { tier: 'served', name: 'agent', summary: 'chat with a pi SDK session that has only the film tools and read; needs ANTHROPIC_API_KEY', positional: [], flags: [], raw: true, example: 'vawe agent --model claude-sonnet-5-5 "<the ask>"' },
];

/** Verbs that are no longer in the table: only an alias in aliases.mjs reaches them, so they stay out of --help and the list of valid verbs. */
export const ALIAS_TARGETS = [
  {
    tier: 'alias',
    name: 'fonts', summary: 'the free font faces, one line each, with the file to copy into films/<name>/assets/; with --system the faces installed on this machine, usable through local() in a film you render yourself',
    positional: [], flags: [{ name: 'system', type: 'bool', help: 'list the installed system faces (Tahoma, Verdana, ...) with their local() name; never copy or commit the font file' }],
    example: 'vawe fonts --system',
    build: (v) => [{ script: 'harness/dev/list-assets.mjs', args: ['fonts', ...(v.system ? ['--system'] : [])] }],
  },
  {
    tier: 'alias',
    name: 'palette', summary: 'one OKLCH brand seed with its mood, and how to compose a full palette around it; the same key always gives the same seed',
    positional: [],
    flags: [
      { name: 'from', type: 'string', help: 'hash this key (a film name, a brand) to a seed: deterministic; with neither flag the seed is random' },
      { name: 'id', type: 'string', help: 'a specific seed, for example seed-021' },
    ],
    example: 'vawe palette --from my-launch',
    build: (v) => [{ script: 'harness/dev/palette.mjs', args: [...opt('--id', v.id), ...opt('--from', v.from)] }],
    next: () => 'write the palette into films/<name>/DESIGN.md as OKLCH roles',
  },
];
