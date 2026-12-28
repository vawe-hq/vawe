# vawe-engine

The Rust renderer of [vawe](../README.md). It draws one `page.html` to one mp4 with no browser: V8 runs the page script, and the engine does style, layout, text and GPU painting. It refuses a page that uses a feature it does not have (exit code 3). It does not draw that page wrong.

- Build it and render: [SETUP.md](SETUP.md).
- Design and crate interfaces: [ARCHITECTURE.md](ARCHITECTURE.md).
- Packages and releases: [packaging/README.md](packaging/README.md).
