# Paste in

**Use when** a chat or composer takes mixed content: a link, a picture and code are pasted, then sent together.
Each paste arrives as a large preview, so the viewer sees what it is. Then the same element shrinks to a chip and makes room for the next. On send the three chips fly up into the thread as one message. Clip:
[paste-in.mp4](clips/paste-in.mp4). Demo: [demo/paste-in.html](demo/paste-in.html).

```js
import { stateTrack } from '../../core/motion/states.js';
// three items, one composer box, one bubble, each data-morph; every state gives each its left, top, width, height
// [data-state="link"] #l { opacity: 1 }   [data-state="link-chip"] #l { left: 7u; top: 59u; width: 36u; height: 9u }
const steps = [
  [0, 'empty'], [550, 'link', 380], [1350, 'link-chip', 420], [1850, 'img', 420], [2600, 'img-chip', 420],
  [3100, 'code', 420], [3850, 'code-chip', 420], [4550, 'sent', 560],
];
stateTrack(chat, steps, { end: 6000 });
// inside an item: <div class="big" data-in="link">preview</div><div class="pchip" data-in="link-chip sent">name</div>
send.animate([{ scale: 1 }, { scale: 0.86, offset: 0.35 }, { scale: 1 }], { duration: 280, delay: 4480 });
```

Sound: no sound in the demo. In a film, one soft pop on each paste.

A paste key (`⌘ V`) shows only while a preview is large, so the cause is on screen. The composer grows from its bottom edge: the send button and the typing line do not move.

Looks (ground, type, radius, accent) live in `demo/demo.css`; this snippet keeps neutral tokens.
