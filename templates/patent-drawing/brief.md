# patent-drawing: brief

## Inputs
- request: a 12 s product film drawn as an old patent sheet. The lamp, the inventor, the witnesses and the number are invented.
- Length: 12 s. Aspect: 16:9. Sound: recorded effects only.

## Task
- what: show how a small device is made and that it works
- for: a product page, a launch post or an opening title
- message: the device, its parts, its name
- spectacle: 4.7 s, the lamp stands fully apart on its axis

## Style
- A letters-patent sheet of the 1890s: aged cream `#e9dcbd` with foxing and folds, black ink `#221b14` in two weights, one red `#9e2a1f` for the stamp.
- Old Standard, serif capitals and italic numerals; Pinyon Script for the signatures.
- Lengthwise shade lines and stipple for round bodies, dash-dot axis, lazy S leaders.
- Motion law: ink appears only as a pen would lay it, outline before shade. Parts move only along their axis and turn as they go. No fade.

## Shots
| time | picture |
|---|---|
| 0 to 3.5 | the header writes itself, the pen inks the lamp, then shades it |
| 3.5 to 5 | the parts separate and turn |
| 5 to 7 | leaders and numerals 10 to 28; the witnesses sign |
| 7 to 8 | the parts close |
| 8.1 to 9.9 | the crank winds, the thumb switch slides, the light is ruled |
| 9.55 to 12 | the inventor signs, the stamp lands, the sheet holds |

## Sound
| second | file | on |
|---|---|---|
| 0.15 to 2.15 | paper-bookflip, card-slide-3 | paper and pen |
| 3.55, 4.05 | switch-metallatch, 13th-whoosh-swing | apart |
| 4.5 to 4.74 | tick-chip-lay-2, switch-switch1, drop-chip-lay-3 | parts stop |
| 5.05, 5.55, 6.05 | tick-chip-lay-2, paper-bookflip3 | numerals, witness |
| 7.6 to 7.9 | switch-switch1, drop-chip-lay-3, switch-metallatch | parts home |
| 8.3 to 8.94 | click-switch2 | crank ratchet |
| 9.5, 9.8 | switch-switch15, card-slide-3 | switch, signature |
| 10.33 | stamp-wood-hammer-01 | stamp |

## Edit
- Text: change the words in the element with that id. A long line shrinks to fit.
- Colours: `--paper`, `--ink`, `--red` in `:root`.
- Device: the parts are the `PARTS` list; each draws itself from its axis position.
- Length: `OPEN`, `CLOSE`, `WIND`, `LIT`, `STAMP` in the script and the sound `data-at` values.
