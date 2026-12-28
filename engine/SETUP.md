# Build vawe-engine

You need this only to change the engine, or to run it before its npm package exists for your machine. Run each command from the root of the vawe checkout.

## 1. Tools

| Tool | Install | Check |
|---|---|---|
| Xcode command line tools (macOS) | `xcode-select --install` | `xcode-select -p` prints a path |
| Rust 1.89 or newer | [rustup.rs](https://rustup.rs) | `cargo --version` |
| Node 22 or newer, ffmpeg with libx264 | `bin/vawe-dev doctor` prints the line for your system | `bin/vawe-dev doctor` ends with `doctor ok` |
| sccache (optional) | `brew install sccache`, then `export RUSTC_WRAPPER=sccache` | `sccache --version` |

## 2. Build

```sh
npm install
node generators/media/fonts.mjs
make engine
```

The binary is `engine/target/release/vawe-engine`. The first build downloads V8 (about 150 MB), compiles about 600 crates and takes about 10 minutes. `engine/target` then holds about 2 GB.

The fonts are not in git. Without them the engine refuses most example films with `font not loaded` (exit 3).

On Linux, build the CPU renderer:

```sh
cd engine && cargo build --release --locked -p ve-cli --no-default-features --features cpu
```

Behind a proxy: download `librusty_v8-<version>.a` for the `v8` version in `Cargo.lock` from github.com/denoland/rusty_v8/releases. Then set `RUSTY_V8_ARCHIVE` to its path before the build.

## 3. Render

```sh
bin/vawe dev films/examples/colour-sting/page.html --engine native --no-judge
```

The film is `out/colour-sting-draft.mp4`.

- `--engine native` refuses a page the engine cannot draw. `--engine auto` renders that page in Chrome and prints one line that says why.
- `engine/target/release/vawe-engine check <page> --root .` lists what a page uses that the engine does not have.

vawe looks for the binary in this order:

| Order | Where |
|---|---|
| 1 | `VAWE_ENGINE_BIN`, the full path to a binary |
| 2 | `engine/target/release/vawe-engine` in this checkout |
| 3 | the npm package `@vawe/engine-<platform>` |
| 4 | `~/.local/bin/vawe-engine` |
| 5 | `vawe-engine` on PATH |

A second worktree has no build of its own. On macOS, copy the first one: `cp -c -R <first checkout>/engine/target engine/target`. The copy takes no disk until a file changes.

## 4. WebGL pages (macOS on Apple silicon)

A page that uses `webgl` or `webgl2` needs ANGLE. The npm package holds it. For your own build:

```sh
engine/scripts/build-angle.sh
```

It takes about 15 minutes and 9 GB of disk, and keeps 6 MB in `~/.cache/vawe-engine/angle`. You can delete `~/.cache/vawe-engine/angle-build` after it. It builds the ANGLE of the Chrome version in `.puppeteerrc.cjs`. When that version changes, change `ANGLE_REVISION` in `engine/crates/ve-js/src/webgl.rs` too. The design is in [docs/webgl-approach.md](docs/webgl-approach.md).

## 5. Test

```sh
make engine-test
engine/target/release/vawe-engine verify engine/tests/pages/mask-svg
engine/target/release/vawe-engine verify --golden
```

`verify` renders a page two times, compares the bytes, then compares the frames with Chrome (SSIM). It passes at 0.98. Chrome frames come from `bin/vawe frame` and stay in `~/.cache/vawe-engine/chrome-refs`. `--golden` runs the pages in `verify/golden.txt`.

## Exit codes

The engine and `bin/vawe` use the same codes.

| Code | Meaning |
|---|---|
| 0 | ok |
| 1 | other error |
| 2 | bad flag or argument |
| 3 | the page breaks the contract, or uses a feature the engine does not have |
| 4 | engine error (GPU, ffmpeg or V8) |
| 5 | file or IO error |
| 6 | refused by a gate (approval or critique missing) |

## Problems

| Message | Fix |
|---|---|
| `linker ... not found` | Install the Xcode command line tools. |
| `font not loaded: <name>` | Run `node generators/media/fonts.mjs`. |
| `WebGL needs ANGLE` | Run `engine/scripts/build-angle.sh`. |
| `the ANGLE in ... is not revision ...` | Run `engine/scripts/build-angle.sh` again: the Chrome version changed. |
| `unsupported css property: ...` | Change the page, or use `--engine auto`. [Report it](https://github.com/vawe-hq/vawe/issues/new?template=2-native-engine.yml) if you need it. |
| the build uses too much memory | `cd engine && nice cargo build --release -p ve-cli -j 2` |
