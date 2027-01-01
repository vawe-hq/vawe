# Pattern field

**Use when** a title or a product shot needs a ground that moves and has no photo: contour lines, low-poly triangles or turning tiles.
Each ground comes from a seed, so the same page gives the same film. The demo wipes from one kind to the next. Clip:
[pattern-field.mp4](clips/pattern-field.mp4). Demo: [demo/pattern-field.html](demo/pattern-field.html).

```js
import { contourLines, lowPoly, turningTiles } from '../../core/surfaces/pattern.js';
// <canvas width="1920" height="1080">, one per ground
vawe.onFrame((t) => {
  contourLines(a, t, { ground: '#122029', ink: '#f2b35b', seed: 7, drift: 0.22 });
  lowPoly(b, t, { colors: ['#14213d', '#27496d', '#3f7d8c', '#9fc9b4', '#f3e3c3'], seed: 12, size: 200 });
  turningTiles(c, t - 3.7, { ground: '#e9e2d0', ink: '#1d2b53', accent: '#d9481c', seed: 4, size: 180, every: 0.9, spread: 0.04, turnSeconds: 0.5 });
});
// the next ground opens over the last one from the left
b.animate([{ clipPath: 'inset(0 100% 0 0)' }, { clipPath: 'inset(0 0% 0 0)' }], { duration: 520, delay: 1740, fill: 'both' });
```

Sound: no sound.

Use one kind as a ground for the whole film. Put type on its own solid block: lines and triangles under letters lower the contrast. `colors` in `lowPoly` runs from the shaded face to the lit one.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
