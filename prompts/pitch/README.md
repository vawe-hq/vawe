# prompts/pitch: the words of the pitch steps

Each file is the text of one step. `harness/media/pitch.mjs` reads them, and the skill `vawe-brief` ("Pitch with the person") reads `mine.md`, `offer.md` and `card.md` aloud to the person. To try a change, edit one file, or copy this folder and point `VAWE_PITCH_DIR` at the copy: the sessions use the copy, and a file missing there falls back to this folder. `{{name}}` slots are filled by the script.

| file | step | slots |
|---|---|---|
| `probe.md` | blind run: what a model writes first for the request | `request`, `devices` |
| `mine.md` | the questions for the person, one round | `average` |
| `offer.md` | five concepts built from the person's words | `request`, `words`, `defaults` |
| `pick.md` | a session that wrote none of the concepts picks one | `concepts`, `defaults` |
| `card.md` | the four card lines, in the person's words | `words`, `concept` |
| `stand-in.md` | `--auto` only: a session answers `mine.md` for a person who is not there | `request`, `questions` |
