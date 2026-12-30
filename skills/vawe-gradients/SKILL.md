---
name: vawe-gradients
description: "Make a moving gradient background for a motion graphics video made from HTML: light pools, folds, foil, ribbons of light, brush, printed dots. Pick a ready look or describe a new one in a few lines, keep a quiet side for the words, close the loop and check it. Load when the brief or the brand asks for a gradient, a glow, an aurora, a mesh, foil, liquid or a light ribbon."
effort: medium
license: Apache-2.0
---

# vawe-gradients: a gradient with a job

Run this skill inside a vawe checkout: `AGENTS.md`, `taste/` and `bin/vawe` live there. With no checkout, get one: `git clone https://github.com/vawe-hq/vawe.git && cd vawe && npm install && bin/vawe-dev doctor`.

A gradient is not a default ground. `taste/craft/color.md` says when a film may use one: the brief or the brand asks, or the light is the subject.
If neither is true, stop here and use a ground from `prompts/moves/README.md`.

## Start

```js
import { gradientField } from '/core/surfaces/gradient-field.js';
import { GRADIENT_LOOKS } from '/core/surfaces/gradient-looks.js';
const field = gradientField({ ...GRADIENT_LOOKS['kiln'], loop: 8 }, { seed: 3 });
vawe.onFrame((t) => field.draw(t));
```

The canvas fills the page behind the content. For a smaller area, give `{ parent: element }`.
See every look: `bin/vawe frame prompts/moves/demo/gradient-looks.html --at 1,3,5,7,9,11,13,15,17,19 --cols 2`.

## Steps

1. **Write the job in one line.** What is this light for: a title, a pause, a reveal, a print feel? Where do the words sit? Which second is the strongest?
2. **Pick the shape before the colour.** Use the table below. One large shape and one small counterweight. No third shape.
3. **Set the words' side.** `calm: { side, size }` keeps that side at one flat value. Do this before the colours.
4. **Set the ramp.** Take the colours from the brand. 3 to 6 stops. Put the darkest or the lightest one at 0, because `calm` rests there.
5. **Look at it small.** `bin/vawe frame <page> --at <s>`, then look at the picture at the size of a stamp. If you cannot say where the light is, change the curves, not the colours.
6. **Add one motion.** Then add texture last, and only one texture.
7. **Check** (the last section).

## Pick by job

| The brief says | Look | Words |
|---|---|---|
| warm, a result, an opening | `kiln` | light, left |
| a quiet title, night | `night-lamp` | light, left |
| hardware, tools, serious | `graphite` | light, left |
| a light product film | `milk` | dark, left |
| water, glass, a pause between scenes | `harbour` | none |
| an award, a price, premium | `brass` | none |
| data, sound, speed | `signal` | none |
| a poster, a gig, print | `risograph` | none |
| nature, food, growth | `moss` | none |
| art, beauty, music | `bristle` | none |

A look is a start. Change the ramp to the brand's colours, or two films get the same ground. "none" means: add your own `calm`, or keep the words off it.

## Describe your own

One number from 0 to 1 picks the colour at each point. `across` and `down` make that number, and `join` puts them together.

| Option | What it does | Values that work |
|---|---|---|
| `ramp` | `[position, colour]` stops, blended with no grey middle | 3 to 6 stops |
| `across`, `down` | `[position, value]` keys from left to right and from top to bottom | 2 to 4 keys |
| `join` | `mean`: broad light. `product`: one pool. `screen`: a cross. `gap`: folds with dark lines. `max`, `min`: hard meeting edges | start with `mean` |
| `calm` | a flat side for the words: `side`, `size`, `level` (a place on the ramp), `strength` | `size` 0.4 to 0.5 |
| `warp` | bends the field: `soft`, `folds`, `waves`, `cells`, `brush`, with `amount`, `scale`, `angle`, `evolve` | `amount` 0.05 to 0.3; `brush` to 0.45 |
| `ribbons` | light along a line: `points`, `width`, its own `ramp`, `travel` (whole trips in one loop), `sway` | 1 or 2 ribbons |
| `relief` | light and shine on the slopes, for foil and satin | 0.5 to 1 |
| `drift` | slow movement of the curves: `across`, `down`, `rise` | 0.04 to 0.14; a pale or soft look needs more |
| `screen` | printed `dots` or `lines`: `gap`, `size`, `color`, `opacity`, `angle` | `gap` 0.012 or more |
| `paper`, `grain`, `sparkle`, `split` | paper fibre, noise, small lights, a colour edge at the sides | `grain` 0.01 to 0.03, `split` 0.004 to 0.01 |

Recipes:

- **Metal:** the ramp goes dark, light, dark. Put the light stop near its neighbours (0.08 apart) for a hard glint, or far (0.2) for satin. Add `relief: 1`.
- **A lamp:** `join: 'product'`, with one peak in each curve. Put the peak where the subject sits.
- **A neon line:** two ribbons on the same points. The wide one is dark and dull, the narrow one is bright. The dark one gives the glow its edge.
- **Print:** `screen` plus `paper`, flat colours, no `relief`.

## Motion

- Everything repeats after `loop` seconds. For a film that loops, make the film length a whole number of loops.
- Move one thing: the warp (`evolve`), the curves (`drift`) or the ribbon (`travel`). Two at the same speed read as noise.
- Slow is right for a ground: `loop` 6 to 12. A ribbon that is the subject can go in 3 to 5.
- The brightest place must not cross the words. `calm` stops this; still check three seconds.
- At a payoff, make the light quieter. The words win.

## Mistakes

- Purple to cyan with no brand reason. It is the most common AI look (`taste/rules/no-tells.md`).
- Texture to save a weak shape. Remove the texture and look again.
- `relief` with `join: 'gap'` above 0.7: each fold line gets an edge and the frame looks like cracked glass.
- `screen` with a `gap` under 0.01: the dots shimmer after video compression.
- The same look in two scenes next to each other.

## Check

1. `bin/vawe frame <page> --at` at the start, the middle and the end of one loop. Read the picture.
2. The frame at `t` and at `t + loop` is the same.
3. The words pass the contrast check in the draft (`bin/vawe dev <page>`), at the brightest second too.
4. Take the words away. If the picture now looks like a stock wallpaper, go back to step 1 of Steps.
