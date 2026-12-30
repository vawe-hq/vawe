---
name: vawe-gradients
description: "Make a new moving gradient for a motion graphics video made from HTML, one that comes from real light and not from habit: look at pictures of light, write six different tries, compare them on one sheet, let a check name the copies, improve the best and choose. It can move with the sound of a track. Load when the brief or the brand asks for a gradient, a glow, an aurora, a mesh, foil, liquid, a light ribbon or a background that reacts to music."
effort: high
license: Apache-2.0
---

# vawe-gradients: look, try, compare, improve

Run this skill inside a vawe checkout: `AGENTS.md`, `taste/` and `bin/vawe` live there. With no checkout, get one: `git clone https://github.com/vawe-hq/vawe.git && cd vawe && npm install && bin/vawe-dev doctor`.

A gradient is not a default ground. `taste/craft/color.md` says when a film may use one: the brief or the brand asks, or the light is the subject.
If neither is true, stop here and use a ground from `prompts/moves/README.md`.

The first gradient that comes to mind is the one that every model makes. So do not write one gradient. Do this loop, and write each step in `films/<name>/gradient.json`.
`skills/vawe-gradients/example.json` is one full run. Its best tries are ready looks now, so the check calls them copies.

## The loop

1. **Job.** Write one line in `job`: what the light is for, where the words sit, which second is the strongest.
2. **Look.** Find 3 or more pictures of real light that fit the job, from different places. Open each picture and look at it. Do not write from memory.
   For each one, write `{ what, source, light }` in `seen`. `light` says where it is strongest, how the edge falls, and how the hue turns.
   Search for a thing, not for "gradient": ready gradients only give you other people's gradients.
3. **Try six.** Write 6 tries in `tries`: `{ name, idea, field }`. `idea` names the thing that you saw. `field` is a description for `gradientField` (tables below).
   Each try changes three things from the others: where the light is, how it is made, and its colours. Make one try that you expect to fail.
4. **See them together.** `bin/vawe frame skills/vawe-gradients/tries.html --data films/<name>/gradient.json --at 2 --out out/tries.png`, then open the picture.
   Look at it again at the size of a stamp. For each try, write what is wrong with it. "Nothing" is not an answer.
5. **Check.** `bin/vawe check gradient films/<name>/gradient.json`. It names a try that repeats another one, a ready look or the gradient of an earlier film, a mirrored copy too.
   It also gives `look again` lines for a flat, a centred or a usual one. Fix each `✗` line.
6. **Improve.** Take the best two or more. Compare each with the picture it came from: what does the real light do that yours does not?
   Write new tries with `"round": 2`, `from` and `change`. Look at the sheet with `--param round=2`. Do a round 3 when you can still name a fault.
7. **Choose.** Write `pick: { name, why }`. `why` names what a viewer sees. Then run the check again until it is clean.
8. **Keep the lesson.** A pick that a later film can use goes in `core/surfaces/gradient-looks.js` with a note, only when the person asks.

Where to look:

| Job | Things to look for |
|---|---|
| warm, a result | a forge, embers, a low sun through dust, tea in glass |
| cold, quiet | dusk from a plane, ice, fog lamps, a snow shadow |
| product, metal | heat colours on steel, brushed metal, car paint at night |
| play, colour | a soap film, oil on a wet road, petals, stained glass on a floor |
| sound, rhythm | ring waves on water or sand, a drum skin, a speaker cone |
| nature, growth | a leaf against the sun, a reef, wet moss, cut agate |

Good places: `bin/vawe refs`, Wikimedia Commons categories, museum collections, frames of films, photos from the person. Study the light and make your own. Do not copy an artwork or a site.

## Use it in a film

```js
import { gradientField } from '/core/surfaces/gradient-field.js';
const field = gradientField({ ramp: [[0, '#1c1108'], [0.55, '#b5853f'], [1, '#ffedbf']], across: [[0, 0.1], [1, 1]], loop: 8 }, { seed: 3 });
vawe.onFrame((t) => field.draw(t));
```

The canvas fills the page behind the content. For a smaller area, give `{ parent: element }`.
`GRADIENT_LOOKS` in `core/surfaces/gradient-looks.js` has 15 finished descriptions. They show how each option looks. Use one unchanged only when the person picks it by name.
See them: `bin/vawe frame skills/vawe-gradients/tries.html --at 2`.

## Move it with the sound

1. Write the levels of the track: `bin/vawe sound <track> --levels films/<name>/assets/levels.json`.
2. Name what moves, the band and the amount in `sound`. Give the levels to `gradientField`.

```js
const levels = await (await fetch('assets/levels.json')).json();
const field = gradientField({ ...look, sound: { rise: ['bass', 0.12], light: ['hit', 0.25] } }, { levels });
```

| `sound` part | What moves | Good amounts |
|---|---|---|
| `rise` | the colours move along the ramp; rings and bands travel | 0.04 to 0.12 |
| `warp` | the field bends more | 0.03 to 0.15 |
| `ribbon` | the ribbons get wider | 0.3 to 1 |
| `light` | the middle tones get brighter, black and white stay; the calm side does not move | 0.2 to 0.6 |
| `sparkle` | the small lights get brighter | 0.5 to 2 |

Bands: `level` (all of it), `bass` (under 150 Hz), `treble` (over 3000 Hz), `hit` (a sudden rise). Use one or two parts. Give the largest shape to `bass`.
Set `calm` on the words' side: at the loudest hit a ring or a band moves toward the words.
The track starts at film second 0. When it starts later, use `field.draw(t)` with a levels file made from the finished mix.

## Describe a field

One number from 0 to 1 picks the colour at each point. `across` and `down` make that number, and `join` puts them together.

| Option | What it does | Values that work |
|---|---|---|
| `ramp` | `[position, colour]` stops, blended with no grey middle | 3 to 6 stops; 10 or more for bands and rings |
| `across`, `down` | `[position, value]` keys from left to right and from top to bottom | 2 to 4 keys; two keys 0.005 apart make a hard horizon |
| `join` | `mean`: broad light. `product`: one pool. `screen`: a cross. `gap`: folds with dark lines. `max`, `min`: one curve wins, the other limits it | start with `mean` |
| `calm` | a flat side for the words: `side`, `size`, `level` (a place on the ramp), `strength` | `size` 0.4 to 0.5 |
| `warp` | bends the field: `soft`, `folds`, `waves`, `cells`, `brush`, with `amount`, `scale`, `angle`, `evolve` | `amount` 0.01 to 0.3; `brush` to 0.5 |
| `ribbons` | light along a line: `points`, `width`, its own `ramp`, `travel` (whole trips in one loop), `sway` | 1 or 2 ribbons |
| `relief` | light and shine on the slopes, for foil and satin | 0.5 to 1 |
| `drift` | slow movement of the curves: `across`, `down`, `rise` | 0.02 to 0.14 |
| `screen` | printed `dots` or `lines`: `gap`, `size`, `color`, `opacity`, `angle` | `gap` 0.012 or more |
| `paper`, `grain`, `sparkle`, `split` | paper fibre, noise, small lights, a colour edge at the sides | `grain` 0.01 to 0.03, `split` 0.004 to 0.01 |

From light to description:

- **A thin bright edge:** two light stops close together with dark on both sides, or two near keys in `down`.
- **Bands or rings:** repeat two or three colours along the ramp. The curves set the shape: `down` alone gives bands, `mean` with both curves rising to a corner gives arcs.
- **Light from outside the frame:** let a curve reach 1 at the edge, not in the middle.
- **Metal:** the ramp goes dark, light, dark. Stops 0.08 apart give a hard glint, 0.2 apart give satin. Add `relief: 1`.
- **A colour that turns:** the dark end and the light end have different hues. Shadows of warm light are often blue or plum.
- **Print:** `screen` plus `paper`, flat colours, no `relief`.

## Motion

- Everything repeats after `loop` seconds. For a film that loops, make the film length a whole number of loops.
- Move one thing: the warp (`evolve`), the curves (`drift`), the ribbon (`travel`) or the sound. Two at the same speed read as noise.
- Slow is right for a ground: `loop` 6 to 12. A ribbon that is the subject can go in 3 to 5.
- The brightest place must not cross the words. At a payoff, make the light quieter.

## Mistakes

- Six tries that are one idea in six colours. The check finds this.
- Purple to cyan with no brand reason, a soft ball in the middle, one hue from dark to light (`taste/rules/no-tells.md`).
- Texture to save a weak shape. Remove the texture and look again.
- `relief` with `join: 'gap'` above 0.7: each fold line gets an edge and the frame looks like cracked glass.
- `screen` with a `gap` under 0.01: the dots shimmer after video compression.

## Last check

1. `bin/vawe check gradient films/<name>/gradient.json` is clean.
2. `bin/vawe frame <page> --at` at the start, the middle and the end of one loop, and at the loudest hit. Read the picture.
3. The words pass the contrast check in the draft (`bin/vawe dev <page>`), at the brightest second too.
4. Take the words away. If the picture now looks like a stock wallpaper, go back to step 2 of the loop.
