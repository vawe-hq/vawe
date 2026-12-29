---
when: you want to change this repo rather than use it
answers: the licence you are contributing under, how to run the suite, and the four things this repo pushes back on
group: project
---

# Contributing to Vawe

Thanks for looking. Everyone taking part follows the [Code of Conduct](https://github.com/vawe-hq/.github/blob/main/CODE_OF_CONDUCT.md). This file is short because the repo explains itself: `AGENTS.md` is the authoring
doctrine (tool-neutral; `CLAUDE.md` is a shim that loads it).

## Licence, first, so nobody wastes an afternoon

Vawe is licensed under the **Apache License 2.0**. Use it, change it, ship it, commercially or not:
keep the notices, and the patent grant comes with it. `LICENSE` is the full text and `NOTICE` carries
the third-party attribution a redistribution must keep. Contributions are accepted under the same
licence.

## Getting it running

```bash
npm install
bin/vawe new hello --template swiss-concert   # films/hello/page.html
bin/vawe dev films/hello/page.html       # -> out/hello-draft.mp4
bin/vawe --help                          # every verb; bin/vawe <verb> --help lists its flags
```

## The one rule that explains most of the codebase

**A frame is a pure function of the seek time `t`.** The same `t` must produce the same pixels
regardless of what was rendered before it, because frames are captured across parallel workers.
Anything that breaks that is a bug even if it looks right. `tests/media/render-page-determinism.test.mjs`
checks it.

## The native engine

`engine/` is the Rust renderer. You need it only to change it.

```bash
make engine                            # needs Rust; engine/SETUP.md has the tools
make engine-test
```

The engine draws a page the way a browser does, or it refuses the page by name. A wrong frame with exit code 0 is the worst
bug it can have. A good first change is one line of `engine/tests/css/values-open.txt`: a CSS value that browsers accept and
the engine does not. Read `engine/ARCHITECTURE.md` first: it says which crate owns what.

## Before you open a PR

```bash
bin/vawe-dev verify                    # runs only the checks your change can break
bin/vawe-dev verify --dry-run          # prints that plan and the reason for each check
bin/vawe-dev test                      # the whole test suite (tests/**/*.test.mjs)
```

`verify` reads the files that changed on your branch. It runs the static gates each time, and adds the unit tests, a draft
of every film, or `cargo fmt`, `clippy` and `test` when the change can affect them.

`make install-hooks` turns on the pre-commit hook (no em dash, `node --check`, doc references) and the pre-push hook (the
`verify` plan without the film drafts and the Rust checks).

### What runs where

| Check | Your machine | GitHub |
|---|---|---|
| Static gates and unit tests | Each push | Each push to `main` and each pull request |
| Rust checks on macOS and Linux | `bin/vawe-dev verify`, on your system only | Each change to the engine or its test pages |
| A draft of every film | `bin/vawe-dev verify` | By hand, before a release: `gh workflow run gates.yml -f e2e=true` |

GitHub does not draw the films on each push. Its machines have no graphics card, and the film drafts there took more than an
hour. Run `bin/vawe-dev verify` before you push: it draws the films when your change can affect them.

The `code-quality` gate is a **ratchet, not a threshold**. The repo has known complexity debt recorded in
`quality/baselines/code-quality-baseline.json`; the gate fails only if your change makes a file worse than that
line. Fixing something and running `bin/vawe-dev check code-quality --write` lowers the line permanently.

If you touch a **gate**, run it over every film before and after and diff the results. The
only acceptable outcomes are "no film changed" or "these N changed, and here is why each was a false
positive". One film going from pass to fail is a regression until proven otherwise. This rule exists
because a gate that measures the wrong thing does not merely miss defects, it manufactures them, and
the author pays by deforming good work until a number moves.

**The same mistake twice becomes a check.** Do not leave it as a reminder in a review or a doc. Pick the first of these that
can hold it: a type, a lint rule in `.oxlintrc.json` or `engine/Cargo.toml`, a test, a static gate. A test must fail on the
broken code: break the line it guards and see it fail before you commit it.

## Things this repo will push back on

- **A new gate.** Fix it at the write site if you can. A gate is for what is only knowable after a
  render, across the whole library, or by a human. `AGENTS.md` has the full test, and two gates have
  been deleted here for measuring the wrong thing.
- **A second way to say something the code can already say.** Two mechanisms for one fact is the drift
  that produces most of the bugs here.
- **Sugar that silently does nothing.** An input the engine accepts and then ignores must either work
  or fail loudly by name.
- **Em dashes in on-screen text.** The validator rejects them.

## Assets

Never commit a font, photo or brand mark without a licence and a source. `NOTICE` records every
one, and photos are fetched on demand rather than committed. No recreation of another company's
marketing page ships from here, in any form.

## Which repo

This repo holds the CLI, the native engine (`engine/`), the checks, the studio and the agent skills (`skills/`, mirrored to
[vawe-hq/skills](https://github.com/vawe-hq/skills) on each change). The website, template gallery and
marketplace are in [vawe-hq/vawe-site](https://github.com/vawe-hq/vawe-site), and the docs pages are in
[vawe-hq/vawe-docs](https://github.com/vawe-hq/vawe-docs).

## Reporting something

Questions go to [Discussions](https://github.com/vawe-hq/vawe/discussions). A vulnerability goes to the
private report described in the [security policy](https://github.com/vawe-hq/.github/blob/main/SECURITY.md).
For a bug, open an issue with the `page.html` that reproduces it, or the exact command and its output. If you
believe an asset is misattributed, say so and it will be removed.
