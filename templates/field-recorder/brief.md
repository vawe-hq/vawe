# field-recorder: brief

## Inputs

- request: a long launch film in the style of award-site films, with real pictures, real footage, 3D and effects
- length: 33 s
- aspect: 16:9
- product: Tolland R1, an invented pocket field recorder that records places, not meetings

## Task

- what: a product launch film
- for: people who like sound, walks and small hardware
- message: a pocket recorder that keeps places, not meetings
- spectacle: 25 s, the train platform photograph turns out to be a wall of bars and the sound pushes them out

## Look: paper, ink, one red lead

- Type: Anybody 900 at 150% width, upper case, very large. IBM Plex Mono for times and small facts.
- Colours: paper `#e8e3d8`, ink `#14120f`, record red `#ff4b1f`. Red is only for sound and the button.
- Light: one soft window from the upper left, with a real shadow on the paper. The photographs keep their own light.
- Grain: a fine seeded grain that moves at 24 fps.
- Rule: sound is the cutter. Each place has its own waveform, and that shape moves the picture, the trace and the device screen.

## Board

| beat | in s | out s | what happens | how it arrives |
|---|---|---|---|---|
| hook | 0 | 2.75 | "Hear this?": a market seen only through waveform bars, which open to the full photograph | bars are already sounding at frame 0 |
| object | 2.75 | 5.45 | the picture shuts to a red line, the recorder spins up in 3D, "Tolland R1" behind it | squash to one line |
| claim | 5.45 | 7.0 | close view of the screen: "Records places, not meetings." | the object moves, no cut |
| rain | 7.0 | 11.35 | roof footage in rain, then a close cut on the drops, recorder in front | a slit with waveform edges opens |
| market | 11.35 | 15.3 | produce on a mat, rows moving with the talk | rows slide in from both sides |
| forest | 15.3 | 18.7 | beech trunks, columns twitch with each chirp | columns drop like trunks |
| harbour | 18.7 | 22.7 | the long breath: small boats in drizzle, slow swell, small type, small recorder | the forest is pressed flat, the harbour opens from the line |
| press | 22.7 | 23.62 | dark, the recorder comes close, the red button goes in | dim and push in |
| all of it | 23.62 | 27.7 | spectacle: 576 bars of photograph in depth, four places cross them | the flat photograph extrudes |
| end | 27.7 | 33 | recorder at rest on paper, name, line, price, date; the trace settles flat | the bars fall away in columns |

## Sound

Five effects from the vawe sound kit (CC0). To use your own, put a file with the same name in `assets/sfx/`.

| second | action on screen | sound |
|---|---|---|
| 3.0 | the recorder turns into view | `mechanical-latch-light` |
| 7.9 | drops on the roof | `props-drip` |
| 15.62 | the forest columns land | `impact-wood-slam-02` |
| 23.4 | the red button goes in | `click-latch-firm` |
| 25.0 | the bars are at their deepest | `impact-deep-firm` |

## Edit

- Words: the `WORDS` block in `page.html`. Keep them short. Long titles shrink to fit.
- Pictures: the `slots` in `template.json`, all 16:9 or wider. They are cropped to fill.
- Footage: `assets/rainroof.webm`. The engine cannot copy video into a canvas, so footage is a page layer and the slit is a `clip-path`.
- Colours: `--paper`, `--ink`, `--red` in `page.html`. `assets/places.js`, `assets/film.js` and `assets/device.js` hold the same values.
- Times: text in `assets/type.js`, the recorder's moves in `POSE` in `assets/film.js`, places in `assets/places.js`.
- 3D: the recorder and the bar wall are built in code in `assets/device.js` and `assets/bars.js`. There are no model files.
