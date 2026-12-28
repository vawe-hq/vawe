# stat-poster: brief

Template: prompts/beat-sheet.md. Shape: prompts/ANATOMY.md.

## Inputs

- request: A 7 s results poster for a year in review or a product milestone. One huge number counts up beside a photo in an arch, an accent disc wipes across, then three stats, a 12 month bar chart, a quote and the brand.
- Length: 7 s
- Aspect: 16:9
- Picture: one CC0 photo (Vulturesong, Wikimedia Commons), `assets/photo.jpg`, 4:5, 1200x1500; credit in `assets/web/CREDITS.md`
- Font: Inter (OFL), `assets/InterVariable.woff2`

## Task

- what: a results poster with one number to remember
- for: people who see it once, muted, in a feed
- message: 2.4M projects shipped in 2026
- spectacle: 3.5 s, the accent disc covers the frame and the shots swap

## Beats

| time | what moves |
|---|---|
| 0.1 to 1.0 s | brand row drops in; the photo reveals upward in its arch |
| 0.45 to 2.0 s | the number counts up on a spring and settles; the photo pushes in all shot |
| 1.5 to 2.6 s | rule draws, unit line and label rise |
| 3.05 to 3.95 s | one accent disc travels from the bottom left to the top right; the shots swap while it covers the frame |
| 3.6 to 4.7 s | three stats drop in 0.12 s apart, their rules draw and the values count up |
| 4.3 to 5.5 s | twelve bars grow, left to right, 0.05 s apart; the axis draws |
| 5.0 to 7 s | quote and brand rise; a playhead walks the months, stops at each bar's height and lights it, with the number above |

## Rules kept

- Three type sizes (50u, 8.7u, 4.6u), one left edge, tight tracking on the big number.
- Time is the seek: every value is a pure function of t, drawn in `vawe.onFrame`.
- Depth: layered shadow on the photo, paper fibres, grain and a soft vignette over the whole frame.
- Swap the picture with `--slot photo=path`; swap words and colours through `template.json` `inputs`.
