# Test pages

`canvas-all.html` draws every canvas 2d feature the engine supports (gradients, dashes, shadows, clip, composite, blur, text, drawImage). It uses no assets.

Chrome reference: `scripts/chrome-refs.sh <vawe-repo> tests/pages tests/pages/canvas-all.html 0,0.5 refs 960x540`, then `vawe-engine conformance tests/pages --chrome-ref refs`. The page needs the vawe `core/` and `assets/` folders beside it (symlink them). Last SSIM: 0.9943.

Add it to `verify/golden.txt` when that file lands on main.

`video/page.html` shows five `<video>` layers (trim, rate, object-fit, object-position, opacity) from `video/clip.mp4`, a 2 s testsrc clip made with ffmpeg. Needs ffmpeg and ffprobe. The vawe `core/` folder must sit under `--root`, so copy it there (a symlink is refused):

`VAWE_REPO=<vawe-repo> vawe-engine verify <root>/pages/video/page.html --size 640x360 --root <root>`

Last SSIM: 0.979 at 640x360, with the rotated rounded video. Pictures are filtered bilinear by the engine's own fixed-point resampler, so the bytes are the same for 1 and 3 workers. Most of the gap to Chrome is at the bar edges, where Chrome places the chroma samples differently.

`3d/` holds the 3D transform pages: `flip.html` (rotateY in perspective), `tilt.html` (rotateX about a moved perspective-origin), `translatez.html`, `backface.html` (two faces with backface-visibility hidden) and `together-card.html` (the card animation of the together-chat recreation, text replaced by bars so that font differences do not hide the 3D result). Last SSIM at 960x540: flip 0.995, tilt 0.989, translatez 0.9995, backface 0.994, together-card 0.996.

`3d/cube.html` (six faces in a preserve-3d context), `3d/individual.html` (the z parts of `translate`, `rotate` and `scale`) and `3d/origin-z.html` (`transform-origin` with a z offset) were checked by eye and for determinism only, without Chrome.

`layout/abs-containing-block.html` places absolutely positioned boxes with no positioned ancestor (against the viewport), inside a positioned box with a border, and with auto insets (the static position). Last SSIM: 0.9999.
