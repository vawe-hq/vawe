<p align="center">
  <a href="https://vawe.dev"><img alt="vawe: write one HTML page, get an mp4" src="assets/banner.png" width="100%"></a>
</p>

<p align="center">
  <a href="https://github.com/vawe-hq/vawe/blob/main/LICENSE"><img src="https://img.shields.io/github/license/vawe-hq/vawe?style=flat" alt="License"></a>
  <a href="https://github.com/vawe-hq/vawe/stargazers"><img src="https://img.shields.io/github/stars/vawe-hq/vawe?style=flat" alt="GitHub stars"></a>
  <a href="https://github.com/vawe-hq/vawe/commits/main"><img src="https://img.shields.io/github/last-commit/vawe-hq/vawe?style=flat" alt="Last commit"></a>
  <a href="https://nodejs.org"><img src="https://img.shields.io/badge/node-%3E%3D22-brightgreen?style=flat" alt="Node.js 22 or newer"></a>
  <a href="https://github.com/vawe-hq/skills"><img src="https://img.shields.io/badge/skills-npx%20skills%20add%20vawe--hq%2Fskills-black?style=flat" alt="Install the vawe skills: npx skills add vawe-hq/skills"></a>
</p>

<p align="center"><b>Write one HTML page, get an mp4.</b><br>Beta, version 0.1: commands and page rules can still change.</p>

<p align="center">
  <a href="https://vawe.dev">vawe.dev</a> |
  <a href="https://vawe.dev/docs">Docs</a> |
  <a href="https://github.com/vawe-hq/vawe/discussions">Discussions</a> |
  <a href="https://github.com/vawe-hq/skills">Skills</a>
</p>

# vawe: HTML to video for coding agents

English | [简体中文](README.zh-CN.md) | [日本語](README.ja.md)

vawe is an open-source HTML to video framework for agent-native motion graphics: one HTML page in, one
film out. It is programmatic video and motion graphics as code, a free alternative to Remotion,
HyperFrames and Motion Canvas, built so that coding agents (Claude Code, Codex, Cursor) write the films.
The page is plain HTML, CSS, Web Animations, SVG, canvas or three.js. vawe seeks it frame by
frame in its own Rust engine, mixes its `<audio>` tags offline and encodes one deterministic mp4.

Site and docs: [vawe.dev](https://vawe.dev). For an AI agent: [vawe.dev/ai-agents](https://vawe.dev/ai-agents)
or [llms.txt](https://vawe.dev/llms.txt).

![A page.html file beside the film it makes: change a value in the code and the wave changes](assets/readme/readme-hero.webp)

## Quickstart

```bash
npm install github:vawe-hq/vawe
npx vawe new my-film --template swiss-concert
npx vawe dev films/my-film/page.html
```

`new` prints which words to change in `page.html`. `npx vawe new my-film --template list` shows the other templates. For
a film of your own, ask your coding agent: it starts with `--request "<the ask>"` and answers a few questions first.

Needs Node 22+, git and ffmpeg on PATH. The film goes in `films/` and the mp4 in `out/`, in the folder you run it
from. The first render downloads the engine once (about 35 MB). Nothing to compile, no browser. The package is `@vawe/cli`; its command is `vawe`. `npx vawe --help` lists the verbs. In the docs, read
`bin/vawe` as `npx vawe`.

From source, for work on vawe itself:

```bash
git clone --filter=blob:none https://github.com/vawe-hq/vawe.git && cd vawe   # about 120 MB, not 1.1 GB of history
npm install                                  # Node 22+; ffmpeg must be on PATH
bin/vawe new hello --template swiss-concert
# then run the next: line that each command prints (AGENTS.md is the map)
```

## Studio: change a film by hand

```bash
bin/vawe dev films/<name>/page.html --studio    # open the printed address
```

A live editor for one page: scrub the film, drag keys on the timeline, change colours and text, switch the
aspect. Every edit is a text patch in `page.html`, so the agent keeps working on the same file. More at
[vawe.dev/studio](https://vawe.dev/studio) and in `studio/README.md`.

![The vawe studio: a preview, a timeline of keys and the Key panel](https://vawe.dev/studio/studio-main.webp)

## Films made with vawe

Each film is one `page.html`. Click a still to play the mp4.

| | |
|---|---|
| [![showcase: a nautilus shell drawn in glowing gold particles on black](https://vawe.dev/examples/showcase.webp)](https://vawe.dev/examples/showcase.mp4) | [![CINDRE: a red lotus of soft light opens on black, a perfume film](https://vawe.dev/examples/cindre.webp)](https://vawe.dev/examples/cindre.mp4) |
| **showcase**, 14 s: one page rendered to 16:9, 9:16, 1:1, 4:5 and 4:3 | **CINDRE**, 10 s: a perfume film, one page |
| [![tracking HUD: the words "every frame" with tracking boxes, colour fringes and scan lines over a field of coordinates](https://vawe.dev/examples/tracking-hud.webp)](https://vawe.dev/examples/tracking-hud.mp4) | [![retro remix: desktop windows on a green hill read learn After Effects, buy a template, hire a studio, keyframe for 3 days](https://vawe.dev/examples/retro-remix.webp)](https://vawe.dev/examples/retro-remix.mp4) |
| **tracking HUD**: a screen filmed through the lens shader (`films/examples/tracking-hud/`) | **retro remix**: a desktop-window style remix |

More: over 120 moves to copy, each with a clip, at [vawe.dev/moves](https://vawe.dev/moves) and in
`prompts/moves/README.md`. Not sure what to make? `prompts/types/README.md` lists the types of motion
graphics, with when and how to use each.

## Templates: start from a finished film

Thirty-eight films to copy, free to use, each with its own fonts and pictures. All of them:
[templates/](templates/README.md).

| | | |
|---|---|---|
| <a href="templates/pink-desktop/preview.mp4"><img src="templates/pink-desktop/poster.webp" width="280" alt="pink-desktop: a 32 s launch film with a 3D desk, a flip phone and a pixel wipe"></a> | <a href="templates/field-recorder/preview.mp4"><img src="templates/field-recorder/poster.webp" width="280" alt="field-recorder: a 33 s launch film for a pocket recorder, cut by its own waveform"></a> | <a href="templates/open-museum/preview.mp4"><img src="templates/open-museum/poster.webp" width="280" alt="open-museum: a 33 s launch film: a painted figure walks out of its frame"></a> |
| **[pink-desktop](templates/pink-desktop/)**: a 32 s launch film with a 3D desk, a flip phone and a pixel wipe | **[field-recorder](templates/field-recorder/)**: a 33 s launch film for a pocket recorder, cut by its own waveform | **[open-museum](templates/open-museum/)**: a 33 s launch film: a painted figure walks out of its frame |
| <a href="templates/domino-run/preview.mp4"><img src="templates/domino-run/poster.webp" width="280" alt="domino-run: painted dominoes flood a field and fall into your name"></a> | <a href="templates/kintsugi-mark/preview.mp4"><img src="templates/kintsugi-mark/poster.webp" width="280" alt="kintsugi-mark: a plate breaks, hangs in slow time, and is mended with gold"></a> | <a href="templates/radiant-lines/preview.mp4"><img src="templates/radiant-lines/poster.webp" width="280" alt="radiant-lines: op art lines grow a word and fall through it"></a> |
| **[domino-run](templates/domino-run/)**: painted dominoes flood a field and fall into your name | **[kintsugi-mark](templates/kintsugi-mark/)**: a plate breaks, hangs in slow time, and is mended with gold | **[radiant-lines](templates/radiant-lines/)**: op art lines grow a word and fall through it |
| <a href="templates/cut-paper-titles/preview.mp4"><img src="templates/cut-paper-titles/poster.webp" width="280" alt="cut-paper-titles: a thriller title sequence in cut paper"></a> | <a href="templates/patent-drawing/preview.mp4"><img src="templates/patent-drawing/poster.webp" width="280" alt="patent-drawing: a patent sheet that draws itself, comes apart and lights"></a> | <a href="templates/transit-roadmap/preview.mp4"><img src="templates/transit-roadmap/poster.webp" width="280" alt="transit-roadmap: a plan drawn as a metro map"></a> |
| **[cut-paper-titles](templates/cut-paper-titles/)**: a thriller title sequence in cut paper | **[patent-drawing](templates/patent-drawing/)**: a patent sheet that draws itself, comes apart and lights | **[transit-roadmap](templates/transit-roadmap/)**: a plan drawn as a metro map |
| <a href="templates/one-bit-desktop/preview.mp4"><img src="templates/one-bit-desktop/poster.webp" width="280" alt="one-bit-desktop: an app launch on an old one-bit desktop"></a> | <a href="templates/swiss-concert/preview.mp4"><img src="templates/swiss-concert/poster.webp" width="280" alt="swiss-concert: a concert programme as a 1960s Swiss poster"></a> | <a href="templates/flap-board/preview.mp4"><img src="templates/flap-board/poster.webp" width="280" alt="flap-board: a split-flap board that spells the name"></a> |
| **[one-bit-desktop](templates/one-bit-desktop/)**: an app launch on an old one-bit desktop | **[swiss-concert](templates/swiss-concert/)**: a concert programme as a 1960s Swiss poster | **[flap-board](templates/flap-board/)**: a split-flap board that spells the name |

```bash
npx vawe new my-film --template domino-run
```

## How it works

![vawe asks a page for one second at a time, keeps each frame, and joins the frames into a film](assets/readme/how-it-works.webp)

### A film is one HTML page

```html
<!doctype html>
<meta name="duration" content="6">
<meta name="message" content="one page, one film">
<style>
  body { margin: 0; background: #0b0d12; color: #f4f6fb; font: 700 calc(var(--vh) * 0.08) system-ui; }
  h1 { position: absolute; left: 8%; top: 40%; animation: rise 0.6s var(--ease-land) both 0.4s; }
  @keyframes rise { from { transform: translateY(40px); opacity: 0 } to { transform: none; opacity: 1 } }
</style>
<h1>one page, one film</h1>
<audio data-sfx="notification-success-chime" data-at="0.4" data-gain="-6"></audio>
```

- `<meta name="duration">` is the length in seconds. Everything else is what you already know.
- Time is the seek. CSS `@keyframes` and `element.animate()` are paused and driven by `currentTime`,
  or define `window.seek(t)` and paint frame t as a pure function of t.
- Before any page script runs, the renderer installs a virtual clock (`Date`, `performance.now`,
  `requestAnimationFrame`, timers and a seeded `Math.random` all follow the seek). It also sets
  `<html data-aspect>`, `--vw`/`--vh` and `window.vawe`, so one page lays out for `16:9 9:16 1:1 4:5 4:3`
  (`bin/vawe ship <page> --aspect all` renders every one).
  ![One page changes from 16:9 to 9:16 to 1:1, and its headline and bars move to fit](assets/readme/one-page-every-shape.webp)
- The named eases are CSS variables too: `var(--ease-land)` to arrive, `var(--ease-launch)` to exit. The renderer and
  the studio set them; a plain browser does not, so there the page shows its end state with no motion.
- Audio is `<audio>` tags with `data-at`, `data-gain` and `data-fade-out`. `loop` marks a music file the
  user gives. `data-sfx` plays a sound by name from the [CC0 effects in `sounds/`](sounds/README.md), and
  its hit lands on `data-at`. `data-synth` picks a fallback voice from `core/audio/kit.mjs`. The mix is offline and as written; `<meta name="loudness">` opts in to a target.
- Springs, keyframe tables and seeded noise: `core/motion/springs.js`.

The whole contract, and the mistakes a first draft makes, is `AGENTS.md`. In the
example the line rises 40 px as it fades in, holds long enough to read, and the chime lands with the move.

### The loop

```
brief -> reference study -> design and kit -> key frames -> board -> draft -> motion pass
      -> critique in a FRESH session -> fix the named seconds -> owner approval -> final
```

`bin/vawe` is the one command. The core verbs (`bin/vawe --help`; `--help --all` lists every verb):

| verb | does |
|---|---|
| `new` | starts a film: writes `page.html` and `brief.md`, and asks for missing facts first |
| `refs`, `see` | study references and read a film as numbers: shots, motion, light, type, sound |
| `frame` | every picture: one frame, a sheet, the key state of each world, a cut, a move, a zoom, an HTML board |
| `dev` | the draft: half size, 30 fps |
| `critique` | phone sheet, strip, loop seam and page checks for a session that did not write the page |
| `ship`, `wait` | the final renders at 60 fps with motion blur and mixed audio; `wait` waits for any render |
| `gen` | a picture or a clip from a service you have a key for; nothing is sent without `--yes` |
| `sound`, `check` | voices, beat grid and cues; one named gate (`anim-traps`, `page-check`, `doc-refs`, ...) |

Each verb prints a `next:` line with the next command. The critique rejects by default and names every
finding as shot, frame and fix (`skills/vawe-critique/SKILL.md`). A reference is matched through `SPEC.md`
and a KEEP or CHANGE list. One prompt template per film type:
`guides/ROUTING.md`.

### Pictures and clips from a paid service

You can make a picture or a clip with your own key. Set the variable of one service in your shell:

| service | variables | makes |
|---|---|---|
| `higgsfield` | `HF_API_KEY_ID`, `HF_API_KEY_SECRET` | pictures, clips |
| `fal` | `FAL_KEY` | pictures, clips |
| `kie` | `KIE_API_KEY` | pictures, clips |
| `openai` | `OPENAI_API_KEY` | pictures |
| `gemini` | `GEMINI_API_KEY` | pictures, clips |

```sh
vawe gen                                                   # services, and which keys are set
vawe gen image "a wheat field at dawn" --film my-film      # shows the request, sends nothing
vawe gen image "a wheat field at dawn" --film my-film --name field --yes
vawe gen video "slow push through the field" --film my-film --from assets/gen/field.png --seconds 5 --yes
vawe gen all --film my-film --max 3 --yes                  # the numbered lines of pictures.md
```

The file goes to `films/<name>/assets/gen/` with its record and its credit line. The same request is not sent twice. The render itself stays offline. The service's price and terms apply.

### Determinism

Every frame is a pure function of its seek time: no wall clock, no state carried between frames, no
unseeded random. That lets the renderer draw frames on several engine workers at once, blur from
fractional subframes, and re-render only the seconds a critique named. `bin/vawe check anim-traps <page>`
finds the seven ways a seeked CSS animation breaks without an error. More: [vawe.dev/determinism](https://vawe.dev/determinism).

## Use it from your agent

- Codex, Cursor and other agents read `AGENTS.md`: setup, the hard rules, the loop and an index of the
  docs. Claude Code reads `CLAUDE.md`, which points to `AGENTS.md`.
- `skills/` holds the skills an agent loads per stage: `vawe-page` (start here),
  `vawe-transitions`, `vawe-gradients`, `vawe-reference-to-template` (a reel and a song in, an original
  film and a template out), `vawe-threejs-film`, `vawe-critique`, `vawe-approve`. Any agent can read a
  `SKILL.md`. The skills call the `vawe` command: `bin/vawe` in a checkout, `npx vawe` in a folder where you ran `npm install @vawe/cli`. Install them in two ways:

  ```bash
  npx skills add vawe-hq/skills
  claude plugin marketplace add vawe-hq/skills
  claude plugin install vawe@vawe-skills
  ```

  The first line works for any agent the `skills` CLI supports. The last two are for Claude Code.
- The Claude Code plugin `vawe-agent` goes further than skills: the `vawe` agent has no shell and no file
  writer, only the `vawe` MCP tools (status, new film, rules, write page, frame, draft, look, critique)
  plus Read, Grep and Glob. A hook denies a hand-made write to `films/` and a raw `ffmpeg` or Chrome
  call, and names the tool to use. Only the person approves a film (`/vawe-agent:approve`). Install from
  this repository, then run `/vawe <the ask>`:

  ```bash
  claude plugin marketplace add vawe-hq/vawe
  claude plugin install vawe-agent@vawe-skills
  ```
  [vawe-hq/skills](https://github.com/vawe-hq/skills) is a small copy of `skills/` that a workflow
  keeps in sync, so an install does not download this repository.
- Four ways to give an agent the checked vawe tools:

  | Host | Install |
  |---|---|
  | Claude Code plugin | `claude plugin install vawe-agent@vawe-skills` (see above) |
  | any MCP client | add a stdio server with the command `npx -y @vawe/cli mcp`, started in the folder that holds your films |
  | pi package | `pi install npm:vawe` adds the vawe tools, a guard against hand-made film writes, and the skills to pi |
  | `npx vawe agent` | a chat with only the vawe tools and read; needs `ANTHROPIC_API_KEY` and `npm install @earendil-works/pi-coding-agent@1.5.2` |

  `vawe agent` takes API keys only. Claude subscription login stays with Anthropic's own apps.
- Ask your agent for a film in plain words. It runs `bin/vawe new <name> --request "<the ask>"` and
  follows the `next:` lines.

## Scripts and CI

A final render normally waits for a fresh review and your OK. A script or a CI job has no one to give it, so set `VAWE_UNATTENDED=1` and `ship` skips both checks. Set it yourself in the job. Agents are blocked from setting it.

```bash
VAWE_UNATTENDED=1 npx vawe ship films/my-film/page.html --out dist/my-film.mp4 --wait
```

`--data rows/42.json` hands the page a JSON file as `window.VAWE_DATA`, so one page makes many videos. `--json` prints one result line on stdout (`ok`, `out`, `exitCode`, `reason`, `warnings`) and sends the rest to stderr.

`--out` names the file. `--wait` holds the command until the render ends, so the exit code is the result. Without it, `ship` starts the render and returns. The codes: 0 ok, 1 other error, 2 bad flag or argument, 3 the page breaks the contract, 4 engine or render slot, 5 file or IO, 6 refused by a gate. Code 6 means the variable is not set.

From Node, `import { render } from '@vawe/cli/api'` and `await render({ page, data, out, aspect, final })`. It returns the `--json` result as an object and never exits the process.

`vawe batch films/my-film/page.html --data-dir rows --jobs 2 --json` renders the page once per `*.json` file, in name order. Files with the same content render once. A failed row does not stop the rest. The exit code is non-zero if any row failed. `--jobs` is capped by `VAWE_RENDER_SLOTS`.

The `Dockerfile` has Node 22, ffmpeg, fonts and the engine, and runs as a non-root user: `docker build -t vawe . && docker run --init --user "$(id -u):$(id -g)" -v "$PWD:/work" vawe dev films/my-film/page.html --json`. The `--user` flag makes the mounted folder writable on Linux. For a final render add `-e VAWE_UNATTENDED=1` and use `ship ... --wait`.

In GitHub Actions: `uses: vawe-hq/vawe@main` with `args: ship films/my-film/page.html --wait --out dist/film.mp4`. It sets `VAWE_UNATTENDED=1` and gives the outputs `ok`, `out` and `result`.

## Install

From source: Node 22+, git, ffmpeg (with libx264 and drawtext), and tesseract (optional, for OCR).

```bash
npm install
bin/vawe-dev doctor
bin/vawe dev films/<name>/page.html
```

`bin/vawe-dev doctor` checks each tool and prints the install line for your system (macOS, Linux or Windows)
for each missing one. It exits 1 only when a required tool is missing. Output can differ between
hosts that rasterise on a different GPU.

## The engine

vawe has one renderer: its own engine, written in Rust (`engine/`). It draws a page with no browser. When a page uses
something the engine does not have, it stops with exit code 3 and names it. It does not draw the page wrong.

The first render downloads the ready engine for your system: macOS or Linux, on Intel or ARM. On Windows, run vawe in
WSL 2 or in Docker. To change the engine, build it from a checkout with `make engine` (`engine/SETUP.md`).
`npx vawe doctor` prints the engine it found.

3D scenes (WebGL, three.js) and the lens effects need a Mac with Apple silicon for now. On Linux and on Intel Macs, vawe
stops on such a page and says why. Of the 38 templates, 8 need it: `colour-sting`, `field-recorder`,
`kintsugi-mark`, `moth-photogram`, `open-museum`, `pink-desktop`, `radiant-lines` and `tracking-hud`.

## Architecture

```
  films/<name>/page.html            the film: HTML · CSS · WAAPI · seek(t) · <audio> · assets/
          │
          ▼
  harness/media/render-page.mjs     virtual clock (core/engine/page-clock.js) · aspect vars ·
          │                         seek every frame on N engine workers · subframe blur
          ▼
  ffmpeg                            frames -> H.264, one pass
          │
          ▼
  harness/media/page-audio.mjs      <audio> tags -> one offline mix (synth voices: core/audio/kit.mjs)
          │
          ▼
  out/<name>[-<aspect>][-draft].mp4
```

```
core/motion/       springs.js (spring, track, approach, kf, springLinear, rng, noise1), curves.js
core/engine/       page-clock.js (the virtual clock), page-api.js (vawe.onFrame, three.js helpers)
core/audio/        kit.mjs: the synth voices
engine/            the native engine (Rust): engine/ARCHITECTURE.md
bin/               vawe: the one command; --help lists the verbs
harness/cli/       the verb table and argument parser behind it
harness/media/     render-page.mjs · page-audio.mjs · see.mjs (the views) · ref-spec.mjs · review.mjs
quality/gates/     page-check.mjs · anim-traps.mjs · judge.mjs · doc-refs.mjs
prompts/           one template per film type, prompts/types/ (kinds of motion graphics), prompts/moves/ (moves to copy, with clips)
skills/            vawe-page (start here) · vawe-transitions · vawe-gradients · vawe-reference-to-template · vawe-threejs-film · vawe-critique · vawe-approve
taste/             rules/ (one rule per file) · craft/ · build/ (generated) · README.md (the index)
guides/            engine and process guides (ROUTING.md picks a film type) · judge.md
films/             <name>/page.html per film; films/examples/ holds the reference films
out/               rendered mp4s (gitignored)
```

## Docs

- [vawe.dev](https://vawe.dev): the site (source in [vawe-hq/vawe-site](https://github.com/vawe-hq/vawe-site); the docs app is [vawe-hq/vawe-docs](https://github.com/vawe-hq/vawe-docs)), [features](https://vawe.dev/features), [moves](https://vawe.dev/moves),
  [blog](https://vawe.dev/blog), [Remotion alternatives](https://vawe.dev/remotion-alternatives) and
  [HyperFrames alternatives](https://vawe.dev/hyperframes-alternatives).
- In the repo: `AGENTS.md` (the map), `guides/ROUTING.md` (film types), `prompts/types/README.md`, `prompts/moves/README.md`,
  `taste/README.md` (every taste rule; `taste/build/DIGEST.md` is the first
  read) and `guides/judge.md` (how a film is scored).

## FAQ

**What is vawe?** An HTML to video renderer and workflow for motion graphics as code. You, or your
agent, write one HTML page; `bin/vawe ship` turns it into an mp4.

**How is it different from Remotion?** There is no React component tree and no timeline API to learn.
The page uses CSS animations, Web Animations or a `window.seek(t)` function, and the renderer drives
them by seek time. Comparisons: [vawe.dev/remotion-alternatives](https://vawe.dev/remotion-alternatives).

**How is it different from HyperFrames?** Both turn HTML into video, and both are Apache-2.0. HyperFrames renders in
Chrome. vawe renders in its own engine, with no browser. More:
[vawe.dev/hyperframes-alternatives](https://vawe.dev/hyperframes-alternatives).

**Which agents does it work with?** Any agent that reads files and runs shell commands. Claude Code
reads `CLAUDE.md`; Codex, Cursor and others read `AGENTS.md`.

**Is the output deterministic?** Yes. The same page renders the same frames in any frame order,
because a virtual clock replaces `Date`, timers, `requestAnimationFrame` and `Math.random`.

**Which formats and aspect ratios?** H.264 mp4, at 16:9, 9:16, 1:1, 4:5 and 4:3 from one page.

**Can I use GSAP, three.js or canvas?** Yes: anything that paints from the seek time. See
`core/engine/page-api.js` for `vawe.onFrame` and the three.js helpers.

**Is it free for commercial use?** Yes, under the Apache License 2.0.

## Status and license

vawe is in beta. It is released under the [Apache License 2.0](LICENSE): free to use,
change and distribute for any purpose, including production and commercial use. [LICENSE](LICENSE) has
the full text and the patent grant; [NOTICE](NOTICE) has the third-party attribution. Contributions and issues are welcome (`CONTRIBUTING.md`).
[ROADMAP.md](ROADMAP.md) says what comes next.
