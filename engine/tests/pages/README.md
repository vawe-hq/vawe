# Test pages

`canvas-all.html` draws every canvas 2d feature the engine supports (gradients, dashes, shadows, clip, composite, blur, text, drawImage). It uses no assets.

Chrome reference: `scripts/chrome-refs.sh <vawe-repo> tests/pages tests/pages/canvas-all.html 0,0.5 refs 960x540`, then `vawe-engine conformance tests/pages --chrome-ref refs`. The page needs the vawe `core/` and `assets/` folders beside it (symlink them). Last SSIM: 0.9943.

Add it to `verify/golden.txt` when that file lands on main.

`video/page.html` shows five `<video>` layers (trim, rate, object-fit, object-position, opacity) from `video/clip.mp4`, a 2 s testsrc clip made with ffmpeg. Needs ffmpeg and ffprobe. The vawe `core/` folder must sit under `--root`, so copy it there (a symlink is refused):

`VAWE_REPO=<vawe-repo> vawe-engine verify <root>/pages/video/page.html --size 640x360 --root <root>`

Last SSIM: 0.988 at 640x360 (0.979 at 1280x720). A `rotate()` on a video is not deterministic across worker counts yet, so the page has none.
