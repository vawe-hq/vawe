# Test pages

`canvas-all.html` draws every canvas 2d feature the engine supports (gradients, dashes, shadows, clip, composite, blur, text, drawImage). It uses no assets.

Chrome reference: `engine/scripts/chrome-refs.sh engine/tests/pages engine/tests/pages/canvas-all.html 0,0.5 out/refs 960x540`, then `vawe-engine conformance engine/tests/pages --chrome-ref out/refs`. Last SSIM: 0.9943.

`video/page.html` shows five `<video>` layers (trim, rate, object-fit, object-position, opacity) from `video/clip.mp4`, a 2 s testsrc clip made with ffmpeg. Needs ffmpeg and ffprobe. A page reads files in its own folder as well as under the root, so `verify tests/pages` needs no flags; the page's `<meta name="verify-size" content="640x360">` sets its frame size.

Last SSIM: 0.979 at 640x360, with the rotated rounded video. Pictures are filtered bilinear by the engine's own fixed-point resampler, so the bytes are the same for 1 and 3 workers. Most of the gap to Chrome is at the bar edges, where Chrome places the chroma samples differently.

`3d/` holds the 3D transform pages: `flip.html` (rotateY in perspective), `tilt.html` (rotateX about a moved perspective-origin), `translatez.html`, `backface.html` (two faces with backface-visibility hidden) and `together-card.html` (the card animation of the together-chat recreation, text replaced by bars so that font differences do not hide the 3D result). Last SSIM at 960x540: flip 0.995, tilt 0.989, translatez 0.9995, backface 0.994, together-card 0.996.

`3d/cube.html` (six faces in a preserve-3d context), `3d/individual.html` (the z parts of `translate`, `rotate` and `scale`) and `3d/origin-z.html` (`transform-origin` with a z offset) were checked by eye and for determinism only, without Chrome. `3d/crossing.html` has two planes that cut through each other: the engine splits them where they meet, as Chrome does. `3d/nested.html` has a `preserve-3d` box with no transform inside another one: its children stay in the same 3D scene.

`layout/abs-containing-block.html` places absolutely positioned boxes with no positioned ancestor (against the viewport), inside a positioned box with a border, and with auto insets (the static position). Last SSIM: 0.9999.

`layout/inline-baseline.html` puts 24 kinds of inline box (flex, grid, block, clipped, empty, nested) beside a word, so a wrong baseline moves the word. `filters/scripted-svg-blur.html` sets the attributes of an svg filter from a script; their names keep their capital letters.

`layout/inline-boxes.html` puts absolutely positioned boxes, padding, borders and wrapped highlights in plain inline boxes. `layout/svg-edges.html` gives an `<svg>` that has only a `viewBox` margins, padding, borders and insets. `effects/blend-in-clip.html` blends an element inside a clip that no 16 px tile fits: the blend sees the page under the clip up to its edge.

`layout/svg-size.html` sizes `<svg>` boxes from a `viewBox`, a CSS size or a size attribute. `text/line-break-ascii.html` shows where Chrome breaks a line between two ASCII signs (`+$3,200` stays whole). `filters/blur-limit.html` asks for a blur of 900 px: Chrome stops at 532 device pixels.

`motion/webgpu.html` needs a Chrome frame with GPU compositing. `bin/vawe frame` turns it on for a page that uses WebGPU (`usesWebGpu` in `harness/media/render-page.mjs`).
