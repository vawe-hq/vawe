# tracking-hud: brief

## Inputs
Seventeen short strings, one for each shot and one for the small mark, in `#words`. A `|` starts a new line. Keep them near the default length.

## Task
- What: an 8 s title film.
- For: an opener or a teaser for a product, talk or tool.
- Message: the last line, by default "every frame, computed."
- Spectacle: 5.18 s, the long hold on the big word with every letter tracked.

## Style
- A computer-vision tracking overlay on big words, cut fast.
- Hatched boxes and coordinate readouts lock on letters; a lens adds tilt, depth of field, bloom, a pixel grid, colour fringes and tears.
- Palette: a new lens palette per shot (mono, green phosphor, paper, thermal, navy), one yellow letter, red on the lock frames.
- Face: Archivo 800 for words, JetBrains Mono for readouts and code.
- Style inspiration: a tracking-HUD test by Michael Nowak (@mnowakdesign); no frames, words or layouts of his are used.

## Shots
| Seconds | Picture | Camera |
|---|---|---|
| 0 to 1.95 | seven short words and numbers | tilted, pushes in, a new angle each cut |
| 1.95 to 2.77 | three lines type themselves | pulls back |
| 2.77 to 4.77 | five words and numbers | tilted pushes |
| 4.77 to 5.58 | the big word, then connectors to three nodes | wide tilt, then a pull |
| 5.58 to 6.8 | the first half of the message | slow pull back |
| 6.8 to 8 | the message and the mark | pulls back to the whole line |

## Sound
| second | file | on |
|---|---|---|
| 0.35 | select-003 | a box locks on |
| 2.784 | switch-006 | flash cut |
| 5.2 | impact-lowfrequency-explosion-001 | every letter is tracked, the nodes fan out |

## Edit
Change the strings in `#words`. The `SHOTS` table in the script holds each shot: time, palette, tilt, zoom and which letters get a box. A long word shrinks to fit.
