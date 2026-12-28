# Roadmap

What we work on next, in order. Ask for something in [Discussions](https://github.com/vawe-hq/vawe/discussions), or [open an issue](https://github.com/vawe-hq/vawe/issues/new/choose) when a page fails.

## Now

- npm packages of the native engine for macOS and Linux, so `npm install @vawe/cli` renders with no browser.
- The CSS the native engine still refuses. `engine/tests/css/values-open.txt` lists each value.
- Native renders as the default for `vawe ship`, after each example film matches Chrome.

## Next

- Linux: native renders in the Docker image and the GitHub Action, on the CPU.
- Windows: a native package. Until then Windows renders in Chrome.
- WebGPU canvases in the native engine.
- Smoother scaling of animated layers in the native engine, the way Chrome does it.
- Vawe Studio for macOS as a signed app, with the engine inside.

## Later

- One binary for the CLI and the engine, with no Node.
- Import of a Remotion or HyperFrames project.
- More launch-film templates.
