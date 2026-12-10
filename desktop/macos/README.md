# Vawe Studio for macOS

Native macOS desktop wrapper for Vawe Studio built with AppKit and WKWebView. Double-click `Vawe Studio.app` to launch Vawe Studio without opening a terminal.

## Requirements

- macOS 12 or newer
- Xcode Command Line Tools (`swiftc`)
- Node.js 22 or newer (`node` in `/opt/homebrew/bin`, `/usr/local/bin`, or `PATH`)
- Optional: Rust `vawe-engine` binary (auto-detected from `VAWE_ENGINE_BIN`, `../vawe-engine/target/release/vawe-engine`, or `~/.local/bin/vawe-engine`)

## Build

From the repository root:

```bash
bash desktop/macos/build.sh
```

This compiles `desktop/macos/VaweStudio.swift` into `dist/Vawe Studio.app`.

## Run

```bash
open "dist/Vawe Studio.app"
```

Or double-click `dist/Vawe Studio.app` in Finder.

## Environment Overrides

- `VAWE_APP_ROOT`: Path to the `vawe` repository (auto-detected by walking up from the `.app` bundle).
- `VAWE_ENGINE_BIN`: Path to the Rust `vawe-engine` binary.

## Shortcuts

- `Cmd+R`: Reload Studio
- `Cmd+Shift+B`: Open Studio in your default browser
- `Cmd+O`: Open the `films/` folder in Finder
- `Cmd+Q`: Quit Vawe Studio and stop the local server
