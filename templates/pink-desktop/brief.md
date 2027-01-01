# pink-desktop: brief

## Inputs

- request: A 32 s Y2K reel cut to music. The words, the pictures and the tempo are replaceable.
- length: 32.1 s (84 beats at 157 bpm)
- aspect: 16:9
- reference: the structure and pacing follow "Motion Designer, 2026 Creative Reel" by 32Bitsxz; the pictures, words, 3D scenes and code here are not from it

## Task

- what: a reel that says a name and shows a style, on the beat
- for: designers and makers, or anyone who wants a pink film
- message: a soft Y2K desktop comes to life on the beat
- spectacle: 6.12 s, the drop: a pink square bursts into a flower field

## Board

One beat is 0.382 s. `film.js` counts in beats, so every scene moves with the tempo.

| beat | in s | out s | what happens |
|---|---|---|---|
| eye | 0 | 1.5 | painted eye, tracking box, zoom into the pupil |
| hands | 1.5 | 2.9 | two hands and a phone, colour flashes |
| late | 2.9 | 3.8 | the apology, a bird crosses, the full stop grows to black |
| loading | 3.8 | 4.6 | ring of portholes |
| ask | 4.6 | 6.1 | typed question, the pink square is clicked and fills the frame |
| field | 6.1 | 8.9 | the drop: flower field, 3D glass windows build from pixels |
| tunnel | 8.9 | 10.7 | turning pink squares and the flower mark |
| statue | 10.7 | 12.2 | statue in headphones, found line |
| title | 12.2 | 14.6 | two-line title with film strips and picture-filled letters |
| desk | 14.3 | 18.3 | 3D desk, the lily blooms |
| flashes | 18.3 | 19.9 | seven pictures |
| typing | 19.9 | 22.3 | the prompt bar, the scene turns pink |
| phone | 21.7 | 24.5 | 3D flip phone and its message |
| film | 24.5 | 25.5 | the 3D lily blooms full frame |
| notebook | 25.5 | 29.2 | cover opens, handwriting |
| end | 29.2 | 32.1 | end card, petals |

## Edit

- Words: the `WORDS` block at the end of `page.html`. The length limits are in `template.json` `inputs`.
- Pictures: the `slots` in `template.json`. Some pictures appear in two or three colour versions (`-neg`, `-hot`): swap every version together.
- Colours: `--pk`, `--cr`, `--bl`, `--bk` in `page.html`. The scenes in `assets/film.js` and `assets/desk.js` also hold their own hex values.
- Music: none included. The `audio` note at the end of `page.html` says where it goes. The drop is on beat 16.
- Tempo: `bpm` in `WORDS`, then set the `duration` meta to 84 * 60 / bpm.
- 3D: the desk, lily, computer and phone are built in code in `assets/desk.js`; there are no model files.
