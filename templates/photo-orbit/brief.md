# photo-orbit: brief

Template: prompts/beat-sheet.md. Shape: prompts/ANATOMY.md.

## Inputs

- request: A 6 s photo showreel. Five portrait cards sit on a ring that turns in 3D perspective over a huge three-row headline. One card swings to the front and holds.
- Length: 6 s
- Aspect: 16:9
- Pictures: five CC0 / public-domain photos (makeitkenya, Flickr, PDM), `assets/photo-1.jpg` to `photo-5.jpg`
- Font: Inter (OFL), `assets/InterVariable.woff2`

## Task

- what: a photo showreel for a product shoot, a portfolio or a drop
- for: people who see it once, muted, in a feed
- message: carry the day
- spectacle: 3.9 s, the ring stops and card 4 swings to the front

## Beats

| time | what moves |
|---|---|
| 0.1 to 1.2 s | five cards rise in on a stagger of 0.12 s; headline rows slide in; captions follow |
| 0.35 to 3.85 s | the ring turns once and a half; motion blur grows with speed, far cards blur by depth |
| 3.9 to 4.7 s | card 4 swings forward, others soften |
| 4.7 to 6 s | hold: camera drift, headline rows keep sliding |

## Rules kept

- Cards face the camera with a gentle tilt, so at least three read at all times.
- Time is the seek: every value is a pure function of t.
- Swap a picture with `--slot photo-1=path`; swap text and the accent in `template.json` `inputs`.
