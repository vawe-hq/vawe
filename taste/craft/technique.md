---
when: choosing how a look is rendered (CSS, canvas, shaders, three.js, footage), before DESIGN.md and the states; filling the brief's Technique table
answers: "which technique can make which look property, what each one cannot do, and how to keep light, bloom and grain deterministic"
group: look
---

# TECHNIQUE: choose how each look is rendered

The first technique you think of is often the wrong one. A look made of light (white-hot cores, bloom,
halation, grain) built from stacked blur filters on a 2D canvas reads as blurred paint, not light.

Decide after the Taken from study and before DESIGN.md. It is the agent's own check: weigh the options, pick, record why; do not ask the person. Fill `## Technique` in the brief: one row per world
or look. Name the properties the reference frames show, two or more candidates from the menu, the pick,
one `need: reason` per property, and what the rejected candidates would miss. `bin/vawe` refuses the page
until the table is filled or waived.

## The menu

| technique | gives | cannot do |
|---|---|---|
| CSS/SVG | crisp vector type and marks, UI, layout, `@keyframes` motion, masks | real light: a CSS blur or `drop-shadow` glow is paint, it never adds up or burns white; no grain per frame without a canvas |
| Canvas 2D | many particles, procedural marks, image-space grain (`core/surfaces/material.js`) | no tonemap: values clip at 1, so overlapping glows never burn to a white core; blur filters smear, they do not bloom; slow at full size |
| GPU shaders with an HDR post chain | additive light in linear float, tonemapped white cores, bloom, halation, aberration, grain, beams in perspective | crisp body type (draw type in CSS on top, or in a texture); more code; needs WebGL2 or WebGPU in the engine |
| three.js 3D | lit 3D forms (a globe, a product), real shading, perspective, depth (`core/three/`) | light bloom and grain need its own post pass; text in 3D is soft unless drawn in CSS |
| video or image layers | photographic footage, real textures, real light that was filmed | no change of the light or shape after capture; needs licensed or own files |
| a mix | each layer does what it is good at: a shader ground, a three.js hero, CSS type on top | more layers to keep in sync; each layer follows the seek |

## From look property to technique

| the look needs | use | not |
|---|---|---|
| additive light, white-hot cores where glows overlap | shaders, light summed in float, then a tonemap | Canvas 2D or CSS blur stacks |
| bloom, halation | shader post: threshold, blur pyramid, add back; halation is a warm, wide bloom under the core | `filter: blur()` on copies |
| film grain | a hash of the pixel and the frame number, in the shader or `grain()` | `Math.random()` with no seed |
| a lit 3D form | three.js with lights and a physical material | a flat SVG with a gradient |
| beams or rays in perspective | shader (ray march or projected quads) or three.js | rotated CSS boxes |
| crisp body type, UI | CSS/SVG on the top layer | type drawn in a shader |
| photographic subject | video or image layers | a drawn imitation |

## Rules that keep it deterministic

- Time is the seek: a shader takes `u_time` from `window.seek(t)` or `vawe.onFrame`, never a clock. `core/surfaces/shader-field.js` sets this up.
- Grain and noise come from a seeded hash of the pixel and the frame (`hash01` in `core/surfaces/material.js`, `noiseFrame` in `core/surfaces/lens.js`), never from unseeded random.
- `core/surfaces/lens.js` is a ready post chain (bloom, aberration, grain, vignette) over an HTML or canvas source.

## Native engine

Render with `bin/vawe dev <page> --engine native`. When it names a feature it lacks (a canvas or GPU
call, a filter), the feature gets built in the engine; do not pick a weaker technique to avoid it.
