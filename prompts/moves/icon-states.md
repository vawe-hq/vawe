# Icon states

**Use when** a control's meaning changes on screen: menu to close, play to pause, a reminder that rings, a download that finishes.
Line icons draw themselves on, then change into each other stroke by stroke, so no icon is swapped. The demo shows the three modes: toggle, loop and once. Clip:
[icon-states.mp4](clips/icon-states.mp4). Demo: [demo/icon-states.html](demo/icon-states.html).

```js
import { ICONS, iconStates, ringAngle } from '../../core/motion/icons.js';
// <svg id="nav" viewBox="0 0 24 24"></svg>  stroke: currentColor; round caps and joins
iconStates(nav, { from: ICONS.menu, to: ICONS.close, mode: 'toggle', at: [1500, 3900], dur: 420 });
iconStates(play, { from: ICONS.play, to: ICONS.pause, closed: true, mode: 'loop', at: [1200], period: 2400 });
iconStates(save, { from: ICONS.download, to: ICONS.done, at: [3200], dur: 460 });   // mode 'once'
// draw on: pathLength="1", stroke-dasharray 1.01, one stroke 55 ms after the other
path.animate([{ strokeDashoffset: 1.01 }, { strokeDashoffset: 0 }], { duration: 560, delay: 250 + i * 55, fill: 'both' });
// the bell swings from its top; the clapper is 70 ms late
vawe.onFrame((s) => {
  const ms = s * 1000, swing = (late) => ringAngle(ms - late, { at: 2000 }) + ringAngle(ms - late, { at: 4200, amp: 16 });
  body.setAttribute('transform', `rotate(${swing(0)} 12 4.2)`);
  clapper.setAttribute('transform', `rotate(${swing(70) * 1.2} 12 4.2)`);
});
```

Sound: no sound in the demo. In a film, one small bell at 2.0 s and one click when the check lands at 3.6 s.

Two icons can change into each other only if they have the same strokes and points; to add a pair, add two entries to `ICONS`. A stroke that is not needed closes to one point under another stroke.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
