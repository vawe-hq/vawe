# Upload states

**Use when** a file goes into a product: it is dragged in, uploads, fails, is retried and lands.
The drop zone and the file are two elements for the whole clip. The dragged photo shrinks into the row's thumbnail, and at the end it grows into the finished picture. Clip:
[upload-states.mp4](clips/upload-states.mp4). Demo: [demo/upload-states.html](demo/upload-states.html).

```js
import { stateTrack } from '../../core/motion/states.js';
// state rules move the SAME file element: [data-state="send"] #file { left: 3.5u; top: 3.5u; width: 26u; height: 17u }
// <div id="up"><div id="zone" data-morph></div><div id="file" data-morph><img></div><i id="bar" data-morph></i></div>
const steps = [[0, 'empty'], [500, 'over', 750], [1400, 'send', 500], [2450, 'fail', 300], [3450, 'retry', 650], [4400, 'done', 600]];
stateTrack(up, steps, { end: 6000 });
// the number follows the same ease as the bar it names: 3 to 62, then 62 to 100
const land = easeFn('land');
const run = (ms, from, to, at, dur) => from + (to - from) * land(Math.min(1, Math.max(0, (ms - at) / dur)));
vawe.onFrame((s) => {
  const ms = s * 1000;
  pct.textContent = `${Math.round(ms < 3450 ? run(ms, 3, 62, 1400, 500) : run(ms, 62, 100, 3450, 650))}%`;
});
```

Sound: no sound in the demo. In a film, one soft drop at 1.4 s and one chime at 4.4 s.

The failure keeps the bar where it stopped (62 percent) and Retry goes on from there, so the viewer sees that nothing was lost. The pointer carries the file in: give it the same easing as the file for that leg (`pointer()` takes one in `demo/assets/stage.js`).

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
