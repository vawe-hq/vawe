# Test pages

`canvas-all.html` draws every canvas 2d feature the engine supports (gradients, dashes, shadows, clip, composite, blur, text, drawImage). It uses no assets.

Chrome reference: `scripts/chrome-refs.sh <vawe-repo> tests/pages tests/pages/canvas-all.html 0,0.5 refs 960x540`, then `vawe-engine conformance tests/pages --chrome-ref refs`. The page needs the vawe `core/` and `assets/` folders beside it (symlink them). Last SSIM: 0.9943.

Add it to `verify/golden.txt` when that file lands on main.
