# till-receipt: brief
## Inputs
- shop, address, year-line: receipt header
- row1 to row6: item and count, written LABEL|COUNT
- hero-label, hero-number: the year's one big number
- ticket-number, ticket-line: the last ticket
- ground, paper: colours
## Task
- What: a vertical 12 s year-in-numbers film.
- For: a shop or app that thanks its customers.
- Message: a small bakery served 31,806 neighbours this year.
- Spectacle: the huge number prints strip by strip (5.2 s), then the receipt tears off (8.35 s).
## Style
- A thermal till receipt photographed flat on one saturated ground under one hard light.
- Taken: long narrow stock, dot-built mono with uneven heat, right-aligned counts, rules of = and *, a queue-ticket number, a barcode, torn teeth, a soft curl.
- Palette: ground #2440c4, paper #f4c9d3, ink #2b1730, stamp #c4230f, printer #15172a.
- Face: Share Tech Mono cut to a 12 x 24 dot cell, one dot = 3 px.
- Texture: security dots, fibres and creases in the stock; heat bands and one weak column in the ink.
- Motion law: paper moves in printer line steps, the head draws left to right, the torn slip falls like paper. Jitter at 12 fps.

## Shots
| s | shot |
|---|---|
| 0 to 4.5 | header and six item lines print and feed |
| 4.5 to 5.2 | label, then quiet |
| 5.2 to 6.8 | big number prints strip by strip |
| 6.9 to 8.2 | stars and barcode |
| 8.35 to 9.3 | tear, printer drops away, receipt settles |
| 9.45 to 12 | last ticket lands, stamp, hold |

## Sound
| s | file | on |
|---|---|---|
| 0.33 to 1.2 | typewriter keys | header lines |
| 1.57 | tick-switch30 | first rule |
| 1.84 to 3.86 | keyboard and typewriter bursts | the six item lines |
| 4.51 | typewriter key | big number label |
| 5.15 to 6.4 | keyboard bursts | number strips |
| 6.67 | stamp-bookplace2 | number finished |
| 7.45 | card-shove-1 | barcode feeds |
| 8.36 to 8.68 | bookflip, paper-02, card slide | tear and pull |
| 9.26 | drop-chip-lay-3 | receipt settles |
| 9.9 | card-place-1 | ticket lands |
| 10.43 | stamp-wood-hammer-01 | stamp |

## Edit
- Text: the paragraphs in `#copy`. An item label plus its count fit 21 characters. `#stamp-text` sets the stamp, `#thanks` the ticket's top line.
- Colours: `--ground`, `--paper`, `--ink`, `--stamp`, `--printer` in `:root`.
- Big and ticket numbers: digits and commas; the cells resize to fit.
- Length: 12 s. Line times are the second argument of each `line` or `strips` call; move the cues with them.
