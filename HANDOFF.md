# Handoff

Exact, verified state of `vawe`, `vawe-engine`, Studio, the native macOS app, and the reference-study / clone-engine pipeline.

## Repo & Branch State

- **`vawe` (`/Users/vandit/Developer/code/vawe`, public)**:
  - Rebased on `origin/main` (`9bb89ea98` + adaptive study pack, motion parity, physics, auto-polish loop).
- **`vawe-engine` (`/Users/vandit/Developer/code/vawe-engine-speed`, private)**:
  - `origin/speed` @ `acf98b5`: adds native in-RAM `parity`, `tune`, `track`, `boxes`, and silent SVG diagnostics (`check.rs`).
  - Release binary built & verified: `/Users/vandit/Developer/code/vawe-engine-speed/target/release/vawe-engine`.

## Adaptive Reference Study, Motion Parity & Auto-Polish (`vawe`)

- `bin/vawe frame <ref.mp4> --study [--fps <n>] [--out <dir>]` ([study-plan.mjs](harness/lib/study-plan.mjs), [ref-study.mjs](harness/media/ref-study.mjs), [frame.mjs](harness/cli/frame.mjs)):
  - Dual-band scene detection (10 fps pre-sampled global + center-band crop) + greedy NMS (`pickScenePeaks`): **100% transition recall** across 1x, 2x, and 4x sped-up videos.
  - Adaptive FPS (`adaptiveRates`): scales overview (`5-15 fps`), paginated seam strips (`10-30 fps`, 12 rows/sheet), high-res mid-shot hero frames (`shots-hero.png`), audio onset hits, 30 fps `motion-curves.json` (`Motion DNA` presets), and OCR `ui-blueprint.json`.
  - Auto-runs during `bin/vawe new <name> --ref <video>` ([recreation-new.mjs](harness/dev/recreation-new.mjs)).
- **Unskippable dual-ledger gate** ([study-gate.mjs](harness/live/study-gate.mjs), [verbs.mjs](harness/cli/verbs.mjs)): `vawe dev` refuses to render (exit 2) while either `## Transition Ledger` or `## Per-Shot Craft & Secondary Motion` in `study/study.md` still has `[fill]` rows.
- **Motion Brain, Physics & Verifier**:
  - `core/motion/physics.js`: pure seek-safe closed-form `spring(t)`, `whipSettle(t)`, `handoffExit`/`handoffEnter`, and 3-layer `choreograph(t)`.
  - `harness/lib/motion-curve.mjs` & `harness/media/motion-profile.mjs`: 30/60 fps velocity extraction, preset fitting, and Motion Parity correlation.
  - `harness/media/compare-frames.mjs`: `--at shots` (reads mid-shot timestamps from `study/study.md`), per-row SSIM parity score, and Motion Parity summary.
  - `harness/media/verify-clone.mjs`: 5-axis objective clone verifier (Stills SSIM, Motion Parity, Color/Lighting, Beat Alignment, Typography OCR).
  - `harness/media/tune-params.mjs` & `harness/media/auto-polish.mjs`: derivative-free coordinate-descent parameter tuning and autonomous `parity -> windowed tune -> worst-shot report` loop.
  - `harness/media/extract-plate.mjs`: clean 1080p background plate extractor with optional `delogo` inpainting.
- **Completed 1080p 60 fps Reference Clone Videos (local `out/`, not tracked in git)**:
  - `out/livon-1to1-final.mp4` (`28 MB`, `27.41 s`, `1920x1080` 60 fps, `--final --blur 4` + stereo music, rendered in `33.47 s` on 4w): mid-shot SSIM `0.682`, peak timing error `89 ms`, Color `0.896`.
  - `out/pin-778911-final.mp4` (`13 MB`, `14.87 s`, `1920x1080` 60 fps, `--final --blur 4` + stereo music, rendered in `12.68 s` on 4w): mid-shot SSIM `0.645` (every shot `>= 0.51`), Motion Parity `0.538`, Color `0.843`.

## Next Priorities

1. Native `backdrop-filter: blur()` in `vawe-engine` (`ve-paint` + `ve-comp` scene-split prefix blur pass with full golden e2e tests).
2. Unify `vawe` CLI + `vawe-engine` under one `vawe` Rust binary (folding `study` into `ve-cli` alongside `parity`, `tune`, `track`, `boxes`).
3. Remix 6-8 clean, brand-agnostic SaaS launch templates (`--slot` ready) for `vawe.dev/templates`.

## Exact State of Studio (`studio/`)

### Start Studio locally
```bash
NOOPEN=1 PORT=8799 node studio/page-server.mjs films/examples/colour-sting/page.html --watch
# open http://127.0.0.1:8799/studio
```

### File-by-File Inventory
- **`studio/ai-providers.mjs`**:
  - Auto-detects local AI CLIs in order `claude` -> `codex` -> `gemini` -> `ollama` (30s TTL cache).
  - Runs prompts non-blocking via `spawn` and supports snapshot/undo (`saveSnapshot` / `restoreLatestSnapshot`, last 10 snapshots under `<filmDir>/.vawe/snapshots/`).
  - Unit tests: `tests/studio/ai-providers.test.mjs` (passing).
- **`studio/page-server.mjs`**:
  - Routes: `/`, `/studio`, `/api/health`, `/api/page`, `/api/edit`, `/api/switch`, `/api/job`, `/api/monitor`, `/api/live-frame`, `/api/download`, `/api/events` (80ms debounced SSE), `/api/export/*`, `/api/films`, `/api/new-film`, `/api/engine`, `/api/doctor`, `/api/ai/*`, `/api/undo`, `/api/assets/*`, `/api/easing`, `/api/preview-*`.
- **`studio/ui/page-studio.html`, `page-studio.css`, `page-studio.js`, `page-monitor.js`, `page-overlays.js`**:
  - 4-region pitch-black single-edge layout (`#050506` / `#0a0a0c` / `#101013`), `Geist` + `IBM Plex Mono`, After Effects style layer timeline with scenes, property rows, audio waveforms, contextual Properties panel, live drag/type editing with write-back, and rendered MP4 on Play + Live DOM on Pause.
- **`desktop/macos/VaweStudio.swift`**:
  - Builds cleanly (`bash desktop/macos/build.sh` -> `dist/Vawe Studio.app`, arm64).

## Distribution Plan Agreed

- Superseded once the owner approves: the engine goes public under Apache-2.0, because a private engine keeps new users on the slow path. Branch `release-prep` in `vawe-engine` holds the licence, notices and npm packaging.
- Distribute compiled `vawe-engine` binaries via `@vawe/engine-<platform>-<arch>` optional npm packages + bundled inside a signed macOS `.dmg` for `Vawe Studio.app`.

## Repo Rules Reminder

- Zero em dashes (`\u2014`) in both repos (`node harness/dev/no-emdash.mjs`).
- Unsigned commits (`-c commit.gpgsign=false`), no AI attribution, one-line commit messages.
