# Input states

**Use when** a form field is the story: the value is typed, refused with a reason, fixed and accepted.
One field goes through empty, focus, typing, invalid with its message, valid and disabled. The message grows out from under the field, and the rest of the form moves down to make room. Clip:
[input-states.mp4](clips/input-states.mp4). Demo: [demo/input-states.html](demo/input-states.html).

```js
import { stateTrack } from '../../core/motion/states.js';
// #field[data-state="bad"] { border-color: accent }  #below[data-state="bad"] { height: 11u }
const steps = [[0, 'empty'], [800, 'focus', 160], [1150, 'typing', 120], [2050, 'bad', 280], [3200, 'fix', 160], [4200, 'good', 280], [5050, 'locked', 340]];
stateTrack(field, steps, { end: 6000 });
stateTrack(below, steps, { end: 6000 });   // the message line, one [data-in] span per state
// the check draws on one dash: <path pathLength="1" stroke-dasharray="1" d="M4 12.8 9.4 18 20 6.6"/>
tick.animate([{ strokeDashoffset: 1 }, { strokeDashoffset: 0 }], { duration: 420, delay: 4330, fill: 'both' });
field.animate([0, -1.4, 1.1, -0.8, 0.4, -0.2, 0].map((x) => ({ transform: `translateX(${x}vh)` })), { duration: 400, delay: 2150, easing: 'linear' });
```

Sound: no sound in the demo. In a film, key taps while the name is typed and one dull knock at 2.05 s.

The error names the fix (`Try maren-holt`), and the next thing the viewer sees is that fix being typed. Keep the letters that were right: only `-holt` is new. The outline changes colour and weight with each state, so the state reads without the message.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
