---
name: vawe-threejs-film
description: "Make a beat-synced motion graphics film with vawe and three.js, from a style reference and a song. Use for reels, title films, launch films and video templates with 3D scenes built in code: light, materials, camera, bloom, beat counting and the check loop."
license: Apache-2.0
---

# vawe-threejs-film: 3D scenes, cut to a song

Run this skill inside a vawe checkout. With no checkout, get one: `git clone https://github.com/vawe-hq/vawe.git && cd vawe && npm install && bin/vawe-dev doctor`.

vawe opens one HTML page in its own engine, asks it to draw time `t`, and saves each frame into an mp4.
**Every frame depends only on `t`.** No `Date.now`, no `Math.random`, no value kept from the frame before. Use a seeded random.
Draw everything from one `draw(t)`, so the 3D, the type and the wipes share one clock.

Worked example: the pink film, `templates/pink-desktop/` (157 bpm, 84 beats, 32.1 s).

## 1. Count in beats

- `bin/vawe sound <song>` gives the tempo, the beat grid and the hits. Pick the section so the drop lands on a beat.
- `const b = t * bpm / 60`. Write every scene in beats. A new tempo then moves every scene.
- The drop of the pink film is beat 16 (6.1 s). Save the loudest picture for it.

## 2. Board

One line for each scene: beat in, beat out, what happens, how it hands over to the next. The pink film:

eye, hands, apology, loading ring, typed question, **drop into a flower field**, pink tunnel, statue, giant title, 3D desk,
seven flashes, prompt bar, flip phone, lily, notebook, end card.

The hand-overs matter most: zoom into a pupil, a full stop grows to black, a clicked square fills the frame, pixels wipe the
scene away. Plan them with `vawe-transitions`.

## 3. Who makes what

| what | made with |
|---|---|
| painted or photographic pictures | an image generator or a free library; ask for no words in them |
| text, product UI, wipes, graphs | HTML, SVG, canvas |
| objects that move | three.js, built in code, no model files |
| real places, hands, people | a clip, `<video data-at data-trim>` (see `vawe-page`) |

Make a negative and a heat-map version of a picture: one picture then gives three flashes.

## 4. three.js recipe

- **Shapes.** `RoundedBoxGeometry` for a computer, a phone, keys. Cylinders for a cup, a hinge, a disc. Bent planes for curtains
  and petals. `InstancedMesh` for a keyboard or pixel cubes.
- **Round every edge.** A sharp box looks fake.
- **Surfaces.** Draw screens, posters, wood and cloth on a 2D canvas and use it as a `CanvasTexture` with
  `colorSpace = SRGBColorSpace`. A screen uses it as `emissiveMap` too, so it glows.
- **Light.** A small bright room baked with `PMREMGenerator` for reflections, a hemisphere light, one strong warm sun with soft
  shadows (2048), and a weak front fill.
- **Materials.** `MeshStandardMaterial` with roughness 0.4 to 0.6. `MeshPhysicalMaterial` with clearcoat for shiny plastic.
  Metalness near 1 for chrome.
- **Camera.** Field of view about 30. A slow push or arc, never still.
- **A flower that opens.** Each petal is its own group, with its origin at the base. Rotate the petals by progress, one after the
  other, with a small overshoot.
- **Layers.** The WebGL canvas sits between HTML layers, so type goes behind and in front of the 3D.

## 5. The pixel wipe

`wipeOut` in `templates/pink-desktop/assets/film.js`. It cuts the old scene into 48 by 27 cells of 40 px.

1. Each cell gets its own start time: 62 % from its column (so the wipe runs left to right), 20 % from a seeded random for
   that cell, 18 % from a seeded random shared by a block of 3 by 3 cells (so it breaks in clumps).
2. Cells whose time has not come are added to one `clip-path: path(...)` on the old scene. The others show the new scene below.
3. On a canvas above, a cell that is just going is solid blue, then a checker pattern, then empty. That edge is what the eye reads.

## 6. Motion

- Ease: fast in, long settle, `1 - 2 ** (-10 * k)`. A small overshoot for pops.
- Cut on the beat. Something small always moves: a cursor, grain, a readout.
- One big idea for each scene.

## 7. Page

- `films/<name>/page.html` with the metas `duration`, `aspect`, `message` and `spectacle`.
- A fixed 1920x1080 stage, scaled to the window. `vawe.onFrame((t) => draw(t))`.
- Keep three.js and the fonts in `assets/`. Use real `<img>` tags and wait until all pictures and fonts are loaded.
- `<audio src="assets/song.mp3" data-role="music" data-at="0" data-gain="-3">`. `data-gain` is in dB: 0 is unchanged, minus is quieter.

## 8. Check loop

1. `bin/vawe frame <page> --at 1,2.5,6.1`: look at the stills, fix, repeat.
2. `bin/vawe dev <page>`: a draft.
3. Check the draft file: stills from start to end, the drop on the beat, the sound in sync.
4. Show a person, then follow `vawe-critique`. The final render needs their approval.

Mistakes seen: a hidden picture that shows through another scene, glass that pops in front of its picture, a flower that grows
from its corner, text drawn on a canvas before its font is loaded.

To pack the film as a template, follow step 7 of `vawe-reference-to-template`.
