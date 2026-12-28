# radiant-lines: brief

## Inputs
- request: a 7 s title in the style of 1960s op art and radiating parallel-line lettering. Two words, both editable.
- Length: 7 s. Aspect: 16:9. Sound: recorded effects only.

## Task
- what: announce a name in two words
- for: a festival, a show or a channel ident, on a screen or a social post
- message: the two words
- spectacle: 3.6 s, the fall through the checked tunnel as black turns to white

## Style
- Black `#0e0d0c`, warm white `#f4f1e8`, one flat vermilion `#f2421b`. Hard edges. No texture, gradient or shadow.
- Own letters: rounded geometric centre lines. Every line is a distance from them, 16 px wide at 1080p (32 px pitch).
- Motion law: lines always travel outward. Shapes arrive on damped springs. One fast fall, then a near stop.

## Shots
| time | picture |
|---|---|
| 0 to 0.7 | a dot pulses three times and sends rings |
| 0.7 to 2.0 | a ring front grows the first word out of the dot; letters inflate; red floods out |
| 2.0 to 2.8 | a bulge rises under the word and rolls left, right, centre |
| 2.6 to 3.3 | the word twists; a helix of slices opens from its eye and breaks into checks |
| 3.3 to 4.0 | the camera falls; black turns to white; the eye grows past the frame |
| 4.0 to 5.6 | the eye is the counter of a letter; the camera pulls back to the second word |
| 5.6 to 7 | the lines keep travelling; the letters give one beat at 5.9 |

## Sound
| second | file | on |
|---|---|---|
| 0.08, 0.33, 0.55 | pop-5-6ff2d0 | dot pulses |
| 0.82 | swipe-whoosh-b7ae78 | ring front |
| 1.02 | drop-004 | word lands |
| 1.20, 1.42 | tap-toggle-004, tick-switch30 | letters inflate, inline cuts in |
| 1.80 | whoosh-swish-4 | red flood |
| 2.12, 2.50 | 13th-whoosh-swing-sound-416a41, whoosh-swish-9 | bulge rolls |
| 2.88, 3.12, 3.38 | tap-select-001, swosh-swoosh-whoosh-air-sound-fr-f1dc60, tick-switch30 | helix opens, winds, checks |
| 3.62 | 13th-whoosh-swing-sound-416a41 | colour swap |
| 4.00 | impact-impactmetal-001 | through the eye |
| 4.45, 5.10 | whoosh-swish-9, click-switch2 | pull back, word seats |
| 5.92, 6.00 | drop-004, chime-glass-004 | last beat |

## Edit
- Words: change `#word-a` and `#word-b`. A to Z, 0 to 9, space and hyphen. Other characters are dropped. Long words get narrower letters.
- The tunnel opens into the first O of the second word. With no O it uses another letter with a counter.
- Colours: `--accent`, `--paper`, `--ink` in `:root`.
- Length: the beat times are numbers in `state(t)` and the sound `data-at` values.
- Safety: fast black and white lines can trouble people with photosensitive epilepsy. Say so beside the film, and test the final video before you publish it.
