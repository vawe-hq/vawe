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
| 0.76 | whoosh-swish-4 | the ring front carries the word out |
| 4 | bass-drum-big | through the eye into the counter |
| 6 | glockenspiel-low | end chime |

## Edit
- Words: change `#word-a` and `#word-b`. A to Z, 0 to 9, space and hyphen. Other characters are dropped. Long words get narrower letters.
- The tunnel opens into the first O of the second word. With no O it uses another letter with a counter.
- Colours: `--accent`, `--paper`, `--ink` in `:root`.
- Length: the beat times are numbers in `state(t)` and the sound `data-at` values.
- Safety: fast black and white lines can trouble people with photosensitive epilepsy. Say so beside the film, and test the final video before you publish it.
