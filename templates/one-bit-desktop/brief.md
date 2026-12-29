# one-bit-desktop: brief
## Inputs
- app, tagline, release: the product and its end frame
- log1 to log3: the problem, as three log entries
- place, tide, wind, swell, verdict, alarm: what the app shows and picks
- paper, ink, flood: colours
## Task
- What: a 12 s app launch told inside an old one-bit computer desktop.
- For: a small app with one clear job.
- Message: three wasted mornings, then the app says when to go.
- Spectacle: the screen inverts (7.65 s), dissolves by dither, and yellow floods it as the name fills the frame (8.25 s).
## Style
- A one-bit desktop on a 480 x 270 grid, scaled up with hard pixels.
- Taken: two colours, patterns for grey, ordered and Atkinson dither, coarse-to-fine picture loading, 1 px lines, zoom outlines.
- Palette: paper #ece9da, ink #0d0c0a, flood #ffd60a (end only).
- Face: own 7-row bitmap letters, written into the page. Bold is a 1 px smear.
- Texture: a wave pattern on the desktop, dither everywhere a tone is needed.
- Motion law: everything steps at 12 fps. Windows open from outlines, icons drag as outlines, nothing eases between pixels.

## Shots
| s | shot |
|---|---|
| 0 to 1.2 | desktop, log book types three bad mornings, barometer falls |
| 1.2 to 2.3 | disk window opens |
| 2.3 to 4 | app icon dragged to Apps, copy bar |
| 4.15 to 6.4 | app window zooms open, picture loads coarse to fine, readings type |
| 6.4 to 7.65 | verdict box, menu drops, alarm chosen |
| 7.65 to 8.3 | invert, dither dissolve |
| 8.25 to 12 | giant name, lighthouse sweeps, tagline, release button, hold |

## Sound
| second | file | on |
|---|---|---|
| 0.99 | click-one | first click on the disk |
| 1.16 | click-one | second click |
| 3.41 | floppy-drive-read | copy dialog, disk |
| 7.68 | alert-error-008 | screen inverts |
| 8.44 | bass-drum-big | name fills the frame |

## Edit
- Text: the paragraphs in `#copy`. Keep a log line under 32 characters and a reading under 9. The end title sizes itself to the name.
- Characters: no accents. The bitmap set holds letters, digits and common punctuation.
- Colours: `--paper`, `--ink`, `--flood` in `:root`, ink much darker than the other two.
- Length: 12 s. The cursor path is `PATH`; move the cues with any time you change.
