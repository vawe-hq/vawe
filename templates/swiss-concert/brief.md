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
| 0.25 | click-switch2 | the largest circle stops |
| 0.5 | tick-switch30 | series name |
| 1.0, 1.5 | tap-select-001 | circles meet |
| 1.25 | tick-001 | date block |
| 2.0 | tap-toggle-004 | the red circle meets |
| 2.62 | swipe-whoosh-b7ae78 | bars rise |
| 3.25, 3.5, 3.75 | tick-switch30 | programme lines |
| 4.0, 4.25, 4.5 | tap-select-001 | the unit steps |
| 5.1 | whoosh-swish-9 | bars leave |
| 5.5 to 6.75 | click-switch2, tap-toggle-004 | each ring stops |
| 7.45 | swipe-whoosh-b7ae78 | rings wind |
| 7.75 | impact-impactmetal-001 | the lock |
| 8.25, 8.75 | tick-switch30 | the unit ticks |
| 9.0 | chime-glass-004 | end |

## Edit
- Text: change the words in the element with that id. A comma starts a new line. A long line shrinks to its column.
- Colours: `--accent`, `--paper`, `--ink` in `:root`.
- Length: the beat times are numbers in the script (`CHAIN`, `RISE`, `NOTE_AT`, `RINGS`, `WIND`, `LOCK`) and the sound `data-at` values.
