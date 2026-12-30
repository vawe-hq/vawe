# Button states

**Use when** one action has to show every answer it can give: it waits, fails, is tried again and succeeds.
One button goes through rest, hover, press, loading, error, retry, success and disabled. It is one element the whole time, so each change morphs from the last. Clip:
[button-states.mp4](clips/button-states.mp4). Demo: [demo/button-states.html](demo/button-states.html).

```js
import { stateTrack } from '../../core/motion/states.js';
// one element, one data-state at a time; CSS styles each: #send[data-state="load"] { width: 13u; border-radius: 6.5u }
// <button id="send"><span data-in="rest hover press">Send to 12,480 readers</span><span data-in="load">...</span></button>
const steps = [            // [at ms, state, morph ms]
  [0, 'rest'], [650, 'hover', 220], [1050, 'press', 100], [1220, 'load', 380], [2250, 'error', 340],
  [3100, 'again', 200], [3380, 'again-press', 100], [3550, 'load', 360], [4350, 'done', 380], [5100, 'off', 360],
];
stateTrack(send, steps, { end: 6000 });
stateTrack(note, steps, { end: 6000 });   // the line under it changes on the same beats
// error: a short shake that dies out
send.animate([0, -1.6, 1.3, -0.9, 0.5, -0.2, 0].map((x) => ({ transform: `translateX(${x}vh)` })), { duration: 420, delay: 2330, easing: 'linear' });
```

Sound: no sound in the demo. In a film, one soft click on each press and one chime at 4.35 s.

`stateTrack` measures each state from your CSS, so a new state is one rule and one step. Text that is only in some states sits in `[data-in]`, and the old label is gone before the new one comes. Put the loading spinner inside the button: the eye stays on the thing that was pressed.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
