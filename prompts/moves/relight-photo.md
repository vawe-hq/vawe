# Relight photo

**Use when** a still picture has to feel solid: one light travels over it and the relief shows, with no 3D model and no video.
The page reads the picture's brightness as height, makes a normal map from it, and lights that map in a shader. The light starts behind the head, crosses over the top and settles in front. Clip:
[relight-photo.mp4](clips/relight-photo.mp4). Demo: [demo/relight-photo.html](demo/relight-photo.html).

```js
import { relight } from '../../core/surfaces/relight.js';
const image = new Image();
image.src = 'assets/photos/bust.jpg';
await image.decode();
const scene = relight(image, { centre: [0.67, 0.5], size: 1 });   // picture centre in frame fractions, side in frame heights
vawe.onFrame((t) => {
  const go = glide(clamp((t - 0.3) / 3.4)), settle = carry(clamp((t - 3.7) / 1.3));
  const x = -0.35 + go * 1.75 - settle * 0.3;                     // picture widths from the picture's left edge
  const y = 0.62 - Math.sin(go * Math.PI) * 0.62 - go * 0.4 + settle * 0.04;
  const power = carry(clamp((t - 0.1) / 0.9)) * (1 - carry(clamp((t - 5.4) / 0.5)));
  scene.draw(t, { light: [x, y, 0.5 + settle * 0.12], power });   // power 0 is black
});
```

Sound: no sound.

Pick a picture that was lit softly from the front, on a dark ground: its bright parts must be its near parts. A photo with hard shadows or dark hair on a light wall reads inside out. Move the light slowly and on one path; a second light flattens the relief.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
