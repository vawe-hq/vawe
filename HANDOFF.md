# Handoff

Exact, verified state of `vawe`, `vawe-engine`, Studio, and the native macOS app for continuing in Claude.

## Repo & Branch State

- **`vawe` (`/Users/vandit/Developer/code/vawe`, public)**:
  - Active worktree for all recent work: `/Users/vandit/Developer/code/vawe/.claude/worktrees/vawe-ux-upgrade` (main checkout `/Users/vandit/Developer/code/vawe` was left untouched).
  - Pushed on `origin/main`: `1f321c031` (`Optimize Studio runtime, CSS containment, vawe.dev Geist typography, Rust MP4 preview, and playback`) + follow-up commit `Play rendered preview MP4 by default on Play and return to Live DOM on Pause`.
- **`vawe-engine` (`/Users/vandit/Developer/code/vawe-engine`, private)**:
  - Pushed on `origin/main`: `ac43034` (includes merged `svg-waapi`, `mask-grain`, and rewritten `/Users/vandit/Developer/code/vawe-engine/HANDOFF.md`).
  - Release binary built & verified: `/Users/vandit/Developer/code/vawe-engine/target/release/vawe-engine`.

## Exact State of Studio (`studio/`)

### Start Studio locally
```bash
cd /Users/vandit/Developer/code/vawe/.claude/worktrees/vawe-ux-upgrade
NOOPEN=1 PORT=8799 node studio/page-server.mjs films/examples/colour-sting/page.html --watch
# open http://127.0.0.1:8799/studio
```

### File-by-File Inventory
- **`studio/ai-providers.mjs`**:
  - Auto-detects local AI CLIs in order `claude` -> `codex` -> `gemini` -> `ollama` (30s TTL cache).
  - Runs prompts non-blocking via `spawn` and supports snapshot/undo (`saveSnapshot` / `restoreLatestSnapshot`, last 10 snapshots under `<filmDir>/.vawe/snapshots/`).
  - Unit tests: `tests/studio/ai-providers.test.mjs` (passing).
- **`studio/page-server.mjs`**:
  - Existing routes kept intact: `/`, `/studio`, `/api/health`, `/api/page`, `/api/edit`, `/api/switch`, `/api/job`, `/api/monitor`, `/api/live-frame`, `/api/download`, `/api/events` (80ms debounced SSE), `/api/export/*`.
  - New routes added:
    - `GET /api/films`, `POST /api/new-film` (film switcher + create new film)
    - `GET /api/engine`, `GET /api/doctor` (cached 30s)
    - `GET /api/ai/providers`, `POST /api/ai/select`, `POST /api/ai/prompt`, `POST /api/undo`
    - `GET /api/assets`, `POST /api/assets/upload` (cached 5s per film dir)
    - `POST /api/easing` (writes `cubic-bezier(...)` back to `page.html` with snapshot)
    - `GET /api/preview-status`, `POST /api/preview-render`, `GET /api/preview-mp4` (HTTP `Range` 206 streaming of `out/<film>-preview.mp4` or `out/<film>-draft.mp4`)
- **`studio/ui/page-studio.html` & `studio/ui/page-studio.css`**:
  - 4-region pitch-black single-edge layout (`#050506` / `#0a0a0c` / `#101013`), `vawe.dev` fonts (`Geist` for UI, `IBM Plex Mono` strictly for `tabular-nums`), font preloads, CSS `contain`, GPU `#ph` (`translate3d`), `content-visibility: auto`.
  - Top bar: film switcher, `+ New`, `Cmd+K`, Undo, AI Subscription pill, white `Export` popover (MP4 60fps, ProRes 4444, After Effects `.jsx`). No Chrome/engine dropdown.
  - Top-Left: Assets panel (`+ Import`, `All/Image/SVG/Sound`, click to attach chip to AI prompt).
  - Top-Center: Stage (`<iframe>` + `<video id="stage-video">` + Camera Overscan toggle + `Live | Rust MP4` toggle + `16:9 / 9:16 / 1:1` + Play/Pause + `tabular-nums` LCD).
  - Top-Right: `AI Director` (bottom-confined dot matrix + soft violet horizon glow, starter chips, `@timestamp` pin, attached assets) & `Edit` tab (white active pill).
  - Bottom: Explicit-grid Timeline (`Visual`, `Text`, `Sound` lanes + playhead pill in dedicated bottom gutter) + right-side interactive draggable Cubic-Bezier curve editor (`land / snap / spring / smooth`).
- **`studio/ui/page-studio.js`**:
  - **Playback model**: On film load/switch, calls `POST /api/preview-render` in background (`--engine auto --no-judge --small`, `960x540` 30fps CRF 24). Pressing **Play (`Space`)** plays the hardware-decoded `<video id="stage-video">` smoothly with audio; pressing **Pause (`Space`)** or scrubbing switches back to Live DOM `<iframe>` at exact `S.t`.
  - `Live` mode (explicit override) uses `fastSeek(t)` with a `setTimeout` + `rAF` 30fps yield loop, GPU `translate3d` playhead, cached `rulerRect`, and delegated lane/asset click listeners.
- **`studio/ui/page-monitor.js` & `studio/ui/page-overlays.js`**:
  - `page-monitor.js`: per-section signature diffing (no redundant DOM rebuilds), pauses polling when `document.hidden`, rAF-coalesced live banner.
  - `page-overlays.js`: caches `overlayGeometry`, batches DOM reads before canvas writes, hides debug `WORLD ... | 0 anim` HUD unless `Boxes` or `Safe` is toggled on.

### Known Studio Issues / Ambiguities Still Open (Fix Next in Claude)
1. **Staggered clip overlap on dense films (`colour-sting`)**: In `page-studio.js`, `Text` and `Visual` lanes render multiple overlapping staggered spans (`span.w`, `em.w`, `div.world`) on a single flat row, causing overlapping text labels. Needs lane row-packing (multi-row lanes) or compact marker rendering for narrow clips (`< 46px`). (`Sound` lane pulse markers are already fixed and clean.)
2. **Preview MP4 quality & latency**: `/api/preview-render` currently uses `--small` (CRF 24, `960x540`) for speed; drop `--small` for sharper CRF 18 preview on Retina. Also note: for films with WebGL (`colour-sting`, `tracking-hud`), `--engine auto` falls back to Chrome for preview render (~15-30s); pure HTML/CSS/SVG/mask/grain films render natively in Rust `vawe-engine` in ~0.5-1.5s.
3. **Live DOM playback on heavy WebGL pages**: If the user forces `Live` mode on a heavy WebGL/Three.js page (`tracking-hud`), browser-side `window.seek(t)` is still inherently slow compared to MP4 playback. Keep **Rendered MP4 on Play + Live DOM on Pause** as the primary path.
4. **Native macOS App (`desktop/macos/VaweStudio.swift`)**:
   - Builds cleanly (`bash desktop/macos/build.sh` -> `dist/Vawe Studio.app`, arm64, transparent `#050506` titlebar, `Cmd+K`/`Cmd+E`, CLI `PATH` forwarding, `VAWE_ENGINE_BIN` discovery).
   - **Limitation**: It is currently a thin `WKWebView` wrapper around `studio/ui/`. User wants a cleaner, truly native-feeling Mac app UI (recommend either a native SwiftUI shell over `studio/page-server.mjs` with `AVPlayer`, or a screenshot-verified visual redesign pass on `studio/ui/`).

## Rust `vawe-engine` Integration Summary

- `harness/cli/engine.mjs`: auto-discovers `vawe-engine` binary without env vars.
- `harness/media/engine-render.mjs`: writes `.live.json` progress telemetry.
- `harness/lib/verb-log.mjs`: parses both Chrome and Rust native frame output lines for `--json` / Node API (`tests/lib/api.test.mjs` dropped from 3.7s to 0.74s).
- Verified `vawe-engine` (`ac43034`): `svg-waapi` + `mask-grain` merged, 10/10 fixtures PASS (`0.9803`-`1.0000` SSIM). Next in `vawe-engine`: run `verify --golden` to fix remaining golden pages and batch Vello submits toward ~17ms/frame.

## Distribution Plan Agreed

- Keep `vawe` public, `vawe-engine` private.
- Distribute compiled `vawe-engine` binaries via `@vawe/engine-<platform>-<arch>` optional npm packages + bundled inside a signed macOS `.dmg` for `Vawe Studio.app`.

## Repo Rules Reminder

- Never edit `/Users/vandit/Developer/code/vawe` main checkout directly if another session is active there; use a worktree.
- Zero em dashes (`\u2014`) in both repos (`node harness/dev/no-emdash.mjs`).
- Unsigned commits (`-c commit.gpgsign=false`), no AI attribution, one-line commit messages.
