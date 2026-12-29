# overprint-gig: brief

## Inputs
- date, doors, venue, tickets, presenter, name, support
- ink-a, ink-b, black, paper

## Task
- What: a 10 s vertical gig announcement.
- For: a small venue or band that posts to phone feeds.
- Message: who plays, where, and on what day.
- Spectacle: both inks sweep the whole sheet, it turns dark, and a cloud-shaped knock-out opens on the date (6.9 s).

## Style
Two-ink screen and riso print. Warm off-white stock, big flat weather shapes (clouds, steam ribbons, slanted rain strokes, all cut or printed hard-edged), two bright inks that multiply to navy, one halftone cloud, slight misregister, uneven coverage, small tight lowercase in two columns and a huge lowercase name.
- Palette: paper #e9e6da, riso red #f15060, riso blue #0078bf, navy #0c1a38.
- Face: a tight heavy grotesk, lowercase.
- Motion law: the print process. A blade pulls each plate, type stamps in two frames, the steam then rises, the rain falls and the clouds breathe. Edges stay hard. Registration shifts twelve times a second.

## Shots
| Time | What happens |
|---|---|
| 0.0 to 1.2 | Blank stock; red is pulled upward |
| 1.35 to 2.25 | Blue is pulled sideways; overlaps appear |
| 2.4 to 4.0 | Date, venue, name and support stamp on |
| 4.0 to 6.0 | Hold; the shapes keep making new overlaps |
| 6.0 to 7.3 | Both inks flood the sheet dark |
| 7.35 to 8.5 | A cloud opening shows the date; the inks draw back |
| 8.5 to 10.0 | End poster holds |

## Sound
| second | file | on |
|---|---|---|
| 0.34 | squeegee-pull | first pull |
| 1.47 | squeegee-pull | second pull |
| 3.19 | impact-soft-heavy | kettle |
| 6.89 | bass-drum-soft | the sheet goes dark |

## Edit
- Text: change the words inside the elements under `#t1`. The end poster copies them.
- Colours: the four `:root` variables. Set black close to the two inks multiplied.
- Length: the beats are the constants at the top of the script (`PULL_A`, `FLOOD`, `STAMP`).
- Render with `--aspect 9:16`.
