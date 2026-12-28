# pixel-logo-sting: brief

## Inputs

- request: A 5 s logo sting. Ten looks flash behind a centred mark every 0.1 s, the mark turns black to white at 2.5 s, the picture breaks into pixel blocks and settles to a near-black end frame with the mark.
- aspect: 16:9
- Length: 5 s
- Cues: recorded effects, a tick on every other look, then the break

## Task

- what: A 5 s logo sting for any brand. Fictional brand Halden. Own direction, replaceable mark, tagline and photos.
- for: people who see it once, muted, in a feed
- message: halden: motion for small teams
- spectacle: 2.5 s, the mark turns white and the picture starts to break into blocks

## Structure

| time | shot | what happens |
|---|---|---|
| 0 to 2.5 s | loop | every 0.1 s a new look: photo, inverted photo, grid, flat grey, swatch card, then the same five with the second photo and the orange palette; the black mark sits centred and grows 3.5 percent |
| 2.5 to 4.0 s | break | the mark turns white and punches; the picture becomes a nearest-neighbour mosaic, the block size grows every frame (2 to 240 px on the 960 px canvas), rows smear sideways, then the blocks sink into near-black |
| 4.0 to 5.0 s | end | near-black ground, a soft light slides across, a rule and the tagline arrive |

## Notes

- The picture is one 960x540 canvas drawn as a pure function of t. Each look is drawn once into an offscreen canvas and reused.
- The look colours are `:root` properties. The photos and the logo are slots in `template.json`.
- Photos are CC0 (see `assets/web/CREDITS.md`).
- Safety: the picture changes ten times a second for 2.5 s. Fast flashes can trouble people with photosensitive epilepsy. Say so beside the film, and test the final video before you publish it.
