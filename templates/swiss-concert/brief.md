# swiss-concert: brief

## Inputs
- request: a 10 s title for a concert season, in the style of the Zurich concert posters of the 1950s and 60s. Series, programme and people are invented.
- Length: 10 s. Aspect: 16:9. Sound: recorded effects only.

## Task
- what: announce one evening of a concert series
- for: a hall or festival, on a screen or a social post
- message: the series name, the programme, the night
- spectacle: 7.75 s, every ring locks into one figure and the ground turns black

## Style
- After the Zurich concert posters of the 1950s and 60s. Flat print: off-white `#edeae1`, black `#12110f`, one vermilion red `#e43c2a`, very faint paper grain.
- Instrument Sans, lowercase, tight, two sizes only, flush left on a hard column grid, much empty space.
- Shapes are the music: circles of 1:2:4:8, bars of different heights, rings whose widths double.
- Motion law: 120 bpm. A move speeds up and stops dead. Text appears in blocks. No bounce, no fade.

## Shots
| time | picture |
|---|---|
| 0 to 2.5 | circles roll into contact, one per beat; series name and dates snap to columns |
| 2.5 to 5 | red bars rise over the sheet and stand as notes; the programme; the red unit steps along the tops |
| 5 to 7.25 | bars leave, rings turn and stop at grid angles, then a still |
| 7.25 to 7.75 | rings wind, black sweeps round with them, lock |
| 7.75 to 10 | end poster; the unit ticks round the centre like a metronome |

## Sound
| second | file | on |
|---|---|---|
| 2 | piano-note-high | the red unit circle meets |
| 7.75 | timpani-hit | rings lock and the ground is black |
| 9 | piano-note-low | end chime |

## Edit
- Text: change the words in the element with that id. A comma starts a new line. A long line shrinks to its column.
- Colours: `--accent`, `--paper`, `--ink` in `:root`.
- Length: the beat times are numbers in the script (`CHAIN`, `RISE`, `NOTE_AT`, `RINGS`, `WIND`, `LOCK`) and the sound `data-at` values.
