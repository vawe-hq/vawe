# Test pages

`canvas-all.html` draws every canvas 2d feature the engine supports (gradients, dashes, shadows, clip, composite, blur, text, drawImage). It uses no assets.

Chrome reference: `scripts/chrome-refs.sh <vawe-repo> tests/pages tests/pages/canvas-all.html 0,0.5 refs 960x540`, then `vawe-engine conformance tests/pages --chrome-ref refs`. The page needs the vawe `core/` and `assets/` folders beside it (symlink them). Last SSIM: 0.9943.

Add it to `verify/golden.txt` when that file lands on main.

`video/page.html` shows five `<video>` layers (trim, rate, object-fit, object-position, opacity) from `video/clip.mp4`, a 2 s testsrc clip made with ffmpeg. Needs ffmpeg and ffprobe. A page reads files in its own folder as well as under the root, so `verify tests/pages` needs no flags; the page's `<meta name="verify-size" content="640x360">` sets its frame size.

Last SSIM: 0.979 at 640x360, with the rotated rounded video. Pictures are filtered bilinear by the engine's own fixed-point resampler, so the bytes are the same for 1 and 3 workers. Most of the gap to Chrome is at the bar edges, where Chrome places the chroma samples differently.

`3d/` holds the 3D transform pages: `flip.html` (rotateY in perspective), `tilt.html` (rotateX about a moved perspective-origin), `translatez.html`, `backface.html` (two faces with backface-visibility hidden) and `together-card.html` (the card animation of the together-chat recreation, text replaced by bars so that font differences do not hide the 3D result). Last SSIM at 960x540: flip 0.995, tilt 0.989, translatez 0.9995, backface 0.994, together-card 0.996.

`3d/cube.html` (six faces in a preserve-3d context), `3d/individual.html` (the z parts of `translate`, `rotate` and `scale`) and `3d/origin-z.html` (`transform-origin` with a z offset) were checked by eye and for determinism only, without Chrome.

`layout/abs-containing-block.html` places absolutely positioned boxes with no positioned ancestor (against the viewport), inside a positioned box with a border, and with auto insets (the static position). Last SSIM: 0.9999.

`motion/webgpu.html` fails verify against a flat Chrome frame. Chrome draws the page (a `vawe dev --engine chrome` draft shows it), but `bin/vawe frame` captures with `--disable-gpu-compositing`, and that capture leaves a WebGPU canvas blank. A new ref from `scripts/chrome-refs.sh` is flat too, so the fix is in the vawe capture lane, not in the ref.
