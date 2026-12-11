# Set up vawe-engine

This file is for a coding agent. Do each step in order. Run the command. Compare the output with the "Expect" line. If the output differs, go to "Troubleshooting" at the end.

vawe-engine is a private Rust renderer. It draws a vawe `page.html` to an mp4 with no browser. The public repo `vawe` (HTML page to film) calls it with `--engine native`.

Machine: macOS on Apple Silicon (arm64). The GPU path and the WebGL step need it. Other platforms: see "Other platforms" at the end.

Measured on an M-series Mac, fresh clones, a cold cargo cache, other jobs running: see the "Time and disk" table. Your times will differ.

## 1. Prerequisites

1. Install the Xcode command line tools.

   ```sh
   xcode-select -p || xcode-select --install
   ```

   Expect: a path such as `/Library/Developer/CommandLineTools`. If the installer opens, finish it, then run the command again.

2. Install Rust with rustup. The engine needs Rust 1.89 or newer (edition 2024). There is no `rust-toolchain` file, so stable is correct. Tested with 1.99.

   ```sh
   cargo --version || curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
   . "$HOME/.cargo/env"
   rustup update stable
   cargo --version
   ```

   Expect: `cargo 1.89` or newer.

3. Install Node 22 or newer, git, ffmpeg and the GitHub CLI. vawe needs Node 22 or newer (tested with 25). The engine runs `ffmpeg` to encode, so the build must have libx264.

   ```sh
   brew install node git ffmpeg gh
   node -v && ffmpeg -hide_banner -encoders 2>/dev/null | grep -c libx264
   ```

   Expect: `v22` or newer, then `1`.

4. Install sccache (optional). It makes a second build much faster.

   ```sh
   brew install sccache
   export RUSTC_WRAPPER=sccache
   ```

   Expect: `sccache --version` prints a version. Skip this step and skip the `export` if you do not want it.

5. Get access to the private repo. A vawe-hq owner must invite you first.

   ```sh
   gh auth status
   gh repo view vawe-hq/vawe-engine --json name -q .name
   ```

   Expect: `vawe-engine`. If `gh auth status` fails, run `gh auth login`. If the second command says "Could not resolve", you have no access yet: ask for an invite.

## 2. Clone both repos side by side

The two folders must be siblings. vawe finds the engine at `../vawe-engine/target/release/vawe-engine` with no setting.

```sh
mkdir -p ~/vawe-work && cd ~/vawe-work
gh repo clone vawe-hq/vawe-engine
gh repo clone vawe-hq/vawe
ls
```

Expect: `vawe  vawe-engine`. The vawe clone is about 1.2 GB.

## 3. Build the engine

```sh
cd ~/vawe-work/vawe-engine
cargo build --release -p ve-cli
```

Expect: `Finished release profile` and the file `target/release/vawe-engine`. The first build downloads a prebuilt V8 (about 150 MB) and compiles about 600 crates.

```sh
target/release/vawe-engine --version
```

Expect: `vawe-engine 0.0.1`.

Offline or behind a proxy: download `librusty_v8-<version>.a` for the `v8` version in `Cargo.lock` from github.com/denoland/rusty_v8/releases, then `export RUSTY_V8_ARCHIVE=/path/to/librusty_v8-<version>.a` before `cargo build`.

## 4. Build ANGLE (for WebGL pages)

A page that calls `getContext('webgl')` or `getContext('webgl2')` needs ANGLE (libEGL and libGLESv2, Metal backend). The engine loads it at run time. Skip this step if no film of yours uses WebGL. Three.js films with the WebGL renderer use it. Without ANGLE the render stops with exit code 3 and a line that names `scripts/build-angle.sh`. The reason for this design is in `docs/webgl-approach.md`.

```sh
cd ~/vawe-work/vawe-engine
scripts/build-angle.sh
```

Expect: the last line is `installed ANGLE <hash> in /Users/<you>/.cache/vawe-engine/angle`.

- It takes about 15 minutes (12 to fetch sources, 4 to compile) and about 9 GB of disk. Keep 12 GB free. After the build you may delete `~/.cache/vawe-engine/angle-build`. The result is 6 MB.
- It needs network access to chromium.googlesource.com and Google storage, `python3` and `curl`.
- The Chrome version is fixed in the script (`CHROME`). It must match `.puppeteerrc.cjs` in vawe. If vawe changes that version, run `CHROME=<new version> scripts/build-angle.sh` again. A mismatch makes the engine refuse WebGL (exit 3).
- Another install folder: set `OUT=<dir>` for the build, and `VE_ANGLE_DIR=<dir>` when you run the engine.

Check:

```sh
cat ~/.cache/vawe-engine/angle/REVISION
```

Expect: `angle <hash> (Chrome 156.0.8078.80), Metal only`.

## 5. Install the vawe dependencies

```sh
cd ~/vawe-work/vawe
npm install
node generators/media/fonts.mjs
bin/vawe-dev doctor
```

Expect: `fonts: ... all free faces ready`, then `vawe-dev: doctor ok`. Lines that start with `advice:` are optional.

The font step matters. The font files are not in git. Without them the engine refuses most example films with `font not loaded` (exit 3).

For a Chrome comparison (`vawe-engine verify`) vawe needs Chrome: `npx puppeteer browsers install chrome` if `doctor` says it is missing.

## 6. Check that vawe sees the engine

```sh
cd ~/vawe-work/vawe
node -e "import('./harness/cli/engine.mjs').then(m=>console.log(m.engineAvailable()))"
```

Expect: `available: true` and `source: 'sibling'`.

vawe looks for the binary in this order. The first match wins.

| Order | Where | Source name |
|---|---|---|
| 1 | `VAWE_ENGINE_BIN` (a full path to the binary) | `env` |
| 2 | the npm package `@vawe/engine-darwin-arm64` | `package` |
| 3 | `../vawe-engine/target/release/vawe-engine`, up to four folders above vawe | `sibling` |
| 4 | `~/.local/bin/vawe-engine` | `local` |
| 5 | `vawe-engine` on PATH | `path` |

If your clones are not siblings: `export VAWE_ENGINE_BIN=/full/path/to/vawe-engine/target/release/vawe-engine`.

vawe passes `--root <vawe checkout>` to the engine, so `/core/...` URLs in pages resolve. When you run the engine by hand on a vawe film, pass `--root ~/vawe-work/vawe` or `export VAWE_ROOT=~/vawe-work/vawe`. `VAWE_REPO` (the same checkout) is the fallback for `--root`, and the Chrome source for `verify`.

## 7. Smoke test

1. Render the smallest page with the engine alone.

   ```sh
   cd ~/vawe-work/vawe-engine
   target/release/vawe-engine render examples/solid.html --size 480x270 --fps 30 --out /tmp/solid.mp4
   echo "exit $?"
   ```

   Expect: `rendered 30 frames in ... s on ... worker(s): /tmp/solid.mp4` and `exit 0`.

2. Render a real film through vawe.

   ```sh
   cd ~/vawe-work/vawe
   bin/vawe dev films/examples/colour-sting/page.html --engine native --no-judge
   ```

   Expect: the last line is `vawe: dev ok in <n>s`. The film is `out/colour-sting-draft.mp4`. The same folder has `colour-sting-draft-full.png`, a still from the film. Lines about a missing storyboard or `VAWE_AGENT` are warnings, not errors.

   Other films that pass `vawe-engine check`: `edit-reel`, `moth-photogram`, `three-star` and `tracking-hud` in `films/examples/`.

3. Check a page before you render it.

   ```sh
   ../vawe-engine/target/release/vawe-engine check films/examples/colour-sting/page.html --root .
   ```

   Expect: `check ok: ...`. A page that uses an unsupported feature prints `unsupported css property: ...` or `unsupported dom api: ...` and exits 3.

4. Let vawe choose. `--engine auto` renders native when `check` passes, and Chrome when it does not, with one line that says why. `--engine native` refuses instead of falling back.

## 8. Verify against Chrome (optional)

`verify` renders a page twice (determinism), renders it in Chrome, and compares the frames (SSIM and PSNR). It needs the vawe checkout.

```sh
cd ~/vawe-work/vawe-engine
export VAWE_REPO=~/vawe-work/vawe
target/release/vawe-engine verify tests/pages/mask-svg
target/release/vawe-engine verify --golden
```

Expect: a table with `PASS` and `1 of 1 pages pass`. Then the golden table, with a line `<n> golden page(s) skipped: not in this checkout` when your clone lacks some pages.

- Chrome frames are made once with `bin/vawe frame` and cached in `~/.cache/vawe-engine/chrome-refs`. The first run of a page is slower. A change in the cache path: `VE_REFS_CACHE=<dir>`.
- `scripts/chrome-refs.sh` makes the frames by hand. Its usage is in the first lines of the file.
- `verify --golden` runs the pages in `verify/golden.txt`, relative to the vawe checkout. A listed page that is not in your vawe clone is skipped and counted (`skipped: not in this checkout`). A page that exists and fails makes the command exit 3.

## 9. Exit codes

The engine and `bin/vawe` use the same codes.

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | other error |
| 2 | bad flag or argument |
| 3 | the page breaks the contract or uses a feature the engine refuses. The engine never draws it wrong. Fix the page, or render it with `--engine chrome` |
| 4 | engine error (GPU, ffmpeg or V8) |
| 5 | file or IO error |
| 6 | refused by a gate (vawe approval or critique missing) |

## Time and disk

Measured on one M-series Mac with other builds running at the same time.

| Step | Time | Disk |
|---|---|---|
| clone engine | 5 s | 30 MB |
| clone vawe | 2 min 20 s | 1.2 GB |
| `cargo build --release -p ve-cli` | 10 min | 2.1 GB (`target/`) |
| `scripts/build-angle.sh` | 16 min (12 fetch, 4 compile) | 9 GB while building, 6 MB kept |
| `npm install` and fonts | 20 s | 150 MB |
| smoke test, `solid.html` | 17 s | |
| smoke test, `colour-sting` through vawe | 14 s | 6 MB |
| `verify tests/pages/mask-svg` | 5 s | |

## Troubleshooting

| What you see | Cause and fix |
|---|---|
| `Could not resolve to a Repository` from gh | No access. A vawe-hq owner must invite you. |
| `linker ... not found` or `xcrun: error` during `cargo build` | Install the command line tools (step 1). |
| `error: font not loaded: <name>: ... file is missing` (exit 3) | Run `node generators/media/fonts.mjs` in vawe (step 5). |
| `vawe-engine was not found` | The clones are not siblings and `VAWE_ENGINE_BIN` is not set (step 6). |
| `WebGL needs ANGLE: no ANGLE build` (exit 3) | Run `scripts/build-angle.sh` (step 4). |
| ANGLE message about another revision (exit 3) | Chrome pin changed in vawe. Rebuild: `CHROME=<version from .puppeteerrc.cjs> scripts/build-angle.sh`. |
| `python3_bin_reldir.txt not found` in the ANGLE build | An old copy of `build-angle.sh`. `git pull`, run `depot_tools/ensure_bootstrap` in the `angle-build` folder, run the script again. |
| `unsupported css property: ...` (exit 3) | The page uses CSS the engine does not draw yet. Change the page, or use `--engine chrome`. |
| `--engine native cannot render this call: ...` | The call needs a feature only Chrome has. Use `--engine auto`. |
| `golden pages not found` | None of the golden pages exists: set `VAWE_REPO` to the vawe clone (step 8). |
| V8 download fails | Use `RUSTY_V8_ARCHIVE` (step 3). |
| Build uses too much memory or the Mac is slow | `nice -n 15 cargo build --release -p ve-cli -j 2`. |
| Disk is full | `cargo clean` in an old worktree. Delete `~/.cache/vawe-engine/angle-build`. |

## Other platforms

Linux (x64 and arm64) builds the CPU renderer only: `cargo build --release --locked -p ve-cli --no-default-features --features cpu`. WebGL needs the macOS ANGLE build and does not work there. The `Dockerfile` builds a CPU test renderer, not the full CLI.

## Work on the engine

Read `HANDOFF.md` and `ARCHITECTURE.md` first. For a second checkout with a warm build, run `scripts/new-worktree.sh <branch>`. It clones `target/` (APFS) and caches the V8 archive in `~/.cache/vawe-engine`.

