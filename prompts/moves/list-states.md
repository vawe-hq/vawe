# List states

**Use when** a list has to show its whole life: loading, empty, filled, a row added, a row removed and a failed refresh.
Each row is one element from the skeleton to the end. A new row opens its own height and pushes the others down. A removed row first steps aside and says why, then the gap closes. Clip:
[list-states.mp4](clips/list-states.mp4). Demo: [demo/list-states.html](demo/list-states.html).

```js
import { stateTrack } from '../../core/motion/states.js';
// .new is height 0 until "added"; .gone steps aside in "cancel" and is height 0 from "removed"
// [data-state="cancel"] .gone { translate: 9u 0 }   [data-state="removed"] .gone { height: 0; opacity: 0 }
const steps = [
  [0, 'loading'], [1100, 'empty', 300], [2000, 'filled', 420], [2900, 'added', 420],
  [3650, 'cancel', 300], [4200, 'removed', 380], [4850, 'error', 340],
];
stateTrack(list, steps, { end: 6000 });    // rows carry data-morph; bones and text carry data-in
stateTrack(count, steps, { end: 6000 });   // "3 of 8 wheels" changes with the rows
// the skeleton breathes, each bone a little later than the one above it
document.querySelectorAll('.bone').forEach((b, i) => b.animate([{ opacity: 1 }, { opacity: 0.45 }, { opacity: 1 }], { duration: 900, delay: i * 60 - 900, iterations: 3 }));
```

Sound: no sound in the demo.

The skeleton bones sit where the text will be, in the same row boxes, so loading turns into content with no jump. The error keeps the old rows under its banner and says how old they are.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
