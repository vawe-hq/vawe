# vawe-engine

vawe-engine is a private Rust renderer for [vawe](https://github.com/vawe-hq/vawe). It draws one `page.html` to one mp4 with no browser: V8 runs the page script, and the engine does style, layout, text and GPU painting. A page that uses a feature the engine does not support is refused with exit code 3. The engine never draws it wrong.

- Install and first render: [SETUP.md](SETUP.md). An agent reads this file first.
- Design and crate interfaces: [ARCHITECTURE.md](ARCHITECTURE.md).
