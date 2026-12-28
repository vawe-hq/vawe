# transit-roadmap: brief

## Inputs
- request: a 12 s explainer of a plan, drawn as a city transit map. The city, lines and stops are invented.
- Length: 12 s. Aspect: 16:9. Sound: recorded effects only.

## Task
- what: explain a plan with several workstreams that meet at milestones
- for: a product or project team, on a screen or a social post
- message: five lines of work, two places where they all meet
- spectacle: 6.6 s, five trains run side by side, then the pull back

## Style
- A printed metro map: pale ground `#f3f1ea`, faint grey streets, one pale river, thick lines `#d9272e` `#ee7d11` `#00853e` `#0067b1` `#8b2c8f`, 45 degree bends with round corners.
- White stops with black rings, interchange capsules, numbered line bullets, a legend strip, a neatline with grid letters.
- Archivo, black, tight, sentence case.
- Motion law: a line is drawn by its own train, which leaves and stops softly; a stop switches on as the train reaches it. Nothing fades.

## Shots
| time | picture |
|---|---|
| 0 to 3.2 | close on the red train as it draws Sketch and Mockups and runs down to the first interchange |
| 3 to 6 | the camera opens; four more lines draw in and line up; the capsule closes round all five |
| 6 to 7.6 | five trains leave together and reach the second interchange |
| 7.3 to 9.6 | pull back; the last stops, the title and the legend print |
| 9.6 to 12 | the whole map, one train still running on every line |

## Sound
| second | file | on |
|---|---|---|
| 0.2, 1.4 | tick-switch30 | stops of line 1 |
| 0.4, 1.85 | swipe-whoosh-b7ae78 | the train leaves |
| 3.0 to 4.6 | tick-001, tick-switch30 | the other lines and their stops |
| 3.2, 4.9, 5.3 | tap-toggle-004 | trains arrive |
| 5.95 | switch-switch1 | first capsule |
| 6.2 | 13th-whoosh-swing | five trains leave |
| 7.2 | impact-wood-slam-02 | second capsule |
| 7.9 | swosh-swoosh-whoosh | pull back |
| 8.55, 9.0 | click-switch2, tick-switch30 | title and legend |
| 9.15 | chime-bell-01 | the whole map |

## Edit
- Text: change the words in the element with that id. A line reads "Name: first stop, second stop, last stop". Keep a stop name under about 12 letters.
- Colours: `--line-1` to `--line-5`, `--ground`, `--ink` in `:root`.
- Length: the train times are in `LEAD` and `follower`, the camera times in `camera`, the sound times in `data-at`.
