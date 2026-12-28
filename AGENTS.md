# AGENTS.md

vawe turns one HTML page into one film.

- Start: `bin/vawe new <name> --request "<the ask>"` writes `films/<name>/page.html`. `bin/vawe --help` lists the verbs. Each verb ends with a `next:` line.
- A film is `films/<name>/page.html` with `<meta name="duration" content="seconds">`.
- Time is the seek, never the clock: CSS `@keyframes`, `element.animate()` or `window.seek(t)`. No timers, no unseeded random.
- Use a `bin/vawe` verb, never raw `ffmpeg` or Chrome.
- Never run `approve` or `ship`: the person approves with `/vawe-approve` (skill `vawe-approve`).
- A change to the code of vawe: run `bin/vawe-dev verify` before you say it is done. A mistake that happens twice becomes a lint rule, a test or a gate.
