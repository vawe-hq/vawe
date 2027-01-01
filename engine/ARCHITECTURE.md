# vawe-engine architecture

vawe-engine renders a vawe `page.html` (HTML, CSS, SVG, JS with Web Animations) to mp4 with no browser. A frame is a pure function of the seek time `t`. The page contract is a set of scripts in the vawe repo (`core/engine/page-clock.js`, `page-seek.js`, `page-api.js`, `page-layer.js`), which the engine runs without change. The exit codes are those of `harness/lib/exit-codes.mjs`. "As Chrome does" in this file names the browser behaviour that a rule follows: the engine starts no browser.

## Data flow per frame

```
t_ms
 |  ve-js     page clock set(t) -> window.seek(t) -> page scripts mutate the DOM (.style, .animate, setAttribute ...)
 v
Document (ve-dom)  ---version bump--->  ve-style: cascade -> StyleMap (ComputedStyle per NodeId)
 |                                          |
 |  ve-anim: timeline.seek(t), sample() ----+--> animated values override computed values
 v
ve-layout: Taffy boxes + Parley text -> LayoutTree (rect per box, glyph runs)
 v
ve-paint: LayoutTree + StyleMap -> DisplayList (fills, strokes, shadows, text, svg, layers)
 v
ve-comp: DisplayList -> Vello Scene -> GPU render -> readback -> Frame
 |        (motion blur: render k subframes at t + j/k * shutter, accumulate)
 v
ve-encode: Frame -> FrameSink (ffmpeg rawvideo pipe -> mp4)
```

Today (M0) the chain is real but thin: `Document::parse`, `StyleEngine::resolve` (body/html background only), `ViewportOnlyLayout`, `build_display_list` (background only), `CpuSolidCompositor`, `FfmpegSink`. Each later stage replaces the body of one crate, not the interfaces.

## Crates and their interfaces

Dependency order (an arrow means "depends on"): `ve-cli` -> everything; `ve-layout`, `ve-paint`, `ve-comp` -> `ve-image`; `ve-js` -> `ve-anim`, `ve-dom`, `ve-canvas`, `ve-style`; `ve-canvas` -> `ve-style`; `ve-comp` -> `ve-paint`, `ve-encode`; `ve-paint` -> `ve-layout`; `ve-layout` -> `ve-style`; `ve-anim` -> `ve-style`; `ve-style` -> `ve-dom`. No crate depends on a sibling it is not listed with. Never add an edge without editing this file.

| crate | owns | public interface |
|---|---|---|
| ve-dom | html5ever parse into an arena | `NodeId(u32)`, `Document` (`parse`, `node`, `children`, `parent`, `get_attribute`, `set_attribute`, `get_element_by_id`, `create_element`, `append_child`, `remove_child`, `text_content`, `set_text_content`, `set_inner_html`, `meta_content`, `descendants`, `version()`), `api::{SUPPORTED_DOM_APIS, UNSUPPORTED_DOM_APIS}`, `intrinsic_size` / `set_intrinsic_size` (natural size of a `<video>`, read by layout) |
| ve-style | lightningcss parse, selectors match, typed cascade. Reads CSS nesting, `@layer`, `@media` and `@supports`; a selector or at-rule it cannot read is an `Unsupported`, never a rule left out in silence | `typed::{StyleEngine, StyleMap, ComputedStyle, Longhand, Unsupported}` (see `crates/ve-style/API.md`; re-exported nowhere else), `ComputedStyle::{longhand_text, computed_text, computed_names}` (values as `getComputedStyle` prints them), `StyleEngine::{font_faces, keyframes}`, `inline::{set_property, remove_property, get_property, get_priority, property_names, set_css_text}` (the `el.style` hooks), `SelectorList`, `query_selector_all`, `collect_style_sources` |
| ve-anim | WAAPI and CSS keyframes timing | `AnimationTimeline` (`seek(ms)`, `add`, `register_css_keyframes`, `start_css_animation`, `animations_of(node)`, `sample() -> Vec<AnimatedValue>`), `Timing::progress_at`, `Easing`, `Keyframe`, `interpolate` |
| ve-layout | Taffy and Parley | `LayoutEngine::layout(doc, styles, fonts, viewport) -> LayoutTree` (impl `TaffyLayout`; `TaffyLayout::layout_changed` takes the animated properties too, keeps the tree and restyles in place when only sizes or text spacing changed), `LayoutTree::{bounding_rect, font_bytes}`, `Rect`, `GlyphRun` (with synthetic `skew` and `embolden`), `FontRegistry`, `load_font_registry(faces, base_dir)`, `outline::{GlyphCache, glyph_path, smoothing_dilation, PathEl}` (glyph paths both compositors fill) |
| ve-paint | display list, svg | `DisplayList`, `DisplayItem`, `Brush`, `LayerParams` (`projection: Option<Projection>` for a 3D layer), `build_display_list`, `transform3d::{Mat4, Homography, Warp, warp, plan_layer}`; feature `vello`: `scene::build_scene -> vello::Scene`, `ScenePlan::passes: Vec<Pass>` (`Pass::Filter`, `Pass::Warp`) |
| ve-comp | GPU and CPU compositors, readback, blur | `Compositor::render(&DisplayList) -> Frame`, `Shutter::sample_times`, `accumulate(&[Frame])`, `blur::{gaussian, box_windows}`, `warp::resample`; feature `gpu` (`GpuCompositor`), feature `cpu` (`CpuCompositor`: same display lists, no GPU, byte-identical on every machine) |
| ve-image | image decode and per-worker cache | `ImageCache::{new, without_files, load, fit, svg_options, decode_blob}`, `Image::{Raster, Svg}`, `RasterImage`, `svg_at_size`; feature `svg-sink`: `sink::append_tree` (raster `<image>` callback and pattern fills over `vello_svg::RenderSink`) |
| ve-canvas | canvas 2d on tiny-skia: pixels, state, paths, gradients, text outlines, filters | `Canvas::{new, reset, exec (one json command), get_image_data, put_image_data, pixmap, version}`, `Env` (`image`, `TextShaper::shape`), `FontSpec`, `ShapedText`, `parse_font`, `decode_image` |
| ve-js | deno_core isolate and ops (feature `webgpu` adds `navigator.gpu` and `getContext('webgpu')`, feature `webgl` adds `getContext('webgl'\|'webgl2')` over ANGLE; both put frames in `PageState::canvas_frames`; page import maps) | `JsPage::{new, run_script, seek, with_state}`, `PageHost` (selectors, computed values, keyframes, fonts, boxes; `BasicHost` answers from the typed cascade), `PageState { document, timeline, video_times }`, `video::{probe, VideoInfo}` (ffprobe), `module_path` (the file an import loads, as the module loader resolves it; `check` follows imports with it), `js/bootstrap.js` |
| ve-encode | frames out | `Frame`, `PixelFormat`, `FrameSink` (`write_frame`, `finish`), `FfmpegSink`, `NullSink`, `MemorySink`, `write_png`, `Frame::mean_abs_diff` |
| ve-cli | binary `vawe-engine` | `render` (`--motion <json>`: `tools::motion::{MotionAnalyzer, MotionSink}` measure the final frames in the ordered sink), `still`, `check`, `conformance`, `bench`; `FrameRenderer::frame_at(t_ms)`; `exit::ExitCode` |

Rules that keep four agents apart:

1. A crate changes its own files only. A change to a public type above needs a line in this file first.
2. Shared data types live where they are produced: node ids in ve-dom, colours and values in ve-style, rects in ve-layout, pixels in ve-encode.
3. Unfinished code returns an error value (`StyleError::NotImplemented`), never `todo!()` or a panic, so `check` and `conformance` keep running.
4. Heavy dependencies sit behind features (`ve-layout/engine`, `ve-paint/vello`, `ve-comp/gpu`) so `cargo check` of the other crates stays fast. Turn the feature on in the crate that needs it.

## Threading model

- Each worker thread owns one V8 isolate (`JsPage`), one `Document`, one `StyleEngine`, one `AnimationTimeline`, one layout engine and one compositor. Nothing is shared between workers except the read-only `PageSource` (parsed html, css text, font bytes).
- `JsRuntime` is not `Send`: create it on the worker thread, never move it.
- A render of N frames at fps F splits into W contiguous slices. Worker k renders frames `[kN/W, (k+1)N/W)` in order, with its own page load and its own seeks. Frame order at the sink is restored by index (an ordered channel into the single `FrameSink`).
- Because a frame is a pure function of `t`, a slice may start at any frame: the worker loads the page, seeks to its first `t`, and renders. Page scripts that accumulate state between seeks break this rule and are a contract failure.
- The GPU adapter is one per process; each `GpuCompositor` opens its own device and queue on it, so workers do not wait on each other's wgpu locks. Workers take 15-frame slices in order. They run at most one slice for each worker, and one more, ahead of the writer, and never more than 512 MB of frames.
- A render on the GPU starts two workers. After its first slice, the first worker compares its own CPU time with the time it waited for the GPU and for WebGL, and starts more workers only when the CPU is the slow part (`ve-cli/src/pipeline.rs`, `useful_workers`). `--workers` sets a fixed number.
- One worker keeps at most 128 MB of picture textures, 64 MB of filter results and 64 MB of warp results between frames (`ve-comp/src/textures.rs`). The filter stages of all layers share three scratch textures.

## Canvas size

A page lays out at the canvas of its `<meta name="aspect">` (1920x1080 for 16:9, the table of `core/layout/aspects.js`), whatever the frame size. `PageRenderer` scales the display list into the frame (`ve-render/src/design.rs`), as Chrome scales a capture, so a page in px looks the same at `--size 480x270`. The canvas is white under a transparent root, so frames are opaque.

## Determinism rules

- Time is the seek, never the clock. `page-clock.js` runs first in every isolate: `Date`, `performance.now`, `requestAnimationFrame`, `setTimeout` and `setInterval` follow the film time; callbacks flush once per `set(t)`.
- `Math.random` is mulberry32, reseeded from `t` on every `set(t)` (`seed = round(ms * 1000) * 2654435761 | 0`). The engine does not provide a second random source.
- No host clock, no thread id, no hash-map iteration order in output (use `BTreeMap` or sorted vectors), no float reduction order that depends on the thread count.
- Two renders of the same page with the same flags give byte-identical frames. A test for this belongs in the cli agent's slice.
- Motion blur samples are `t + j/k * shutter * frame_interval` with `shutter = angle/360` (0.5 for 180 degrees), as in `SHUTTER` of `render-page.mjs`; the same subframe rules (`subframesForTravel`) move to ve-comp later.
- A motion-blurred frame is the rounded integer mean of its subframes' 8-bit straight pixels (`ve_comp::accumulate`). `GpuCompositor::add_subframe` sums the same bytes on the GPU and reads back once per frame, so the GPU path gives the bytes of `accumulate` over `render_into` frames.

## MVP subset

DOM APIs (`ve_dom::api::SUPPORTED_DOM_APIS`): `.animate`, `.style`, `querySelector`, `querySelectorAll`, `document.fonts` and `fonts.ready`, `getBoundingClientRect`, `createElement`, `textContent`, `setAttribute`, `getElementById`, `appendChild`, `getContext('2d')` (real: `js/canvas.js` records the calls, `ve-canvas` draws, `DisplayItem::Image` puts the pixels in the page; `webgl`, `webgl2` and `webgpu` are real too, see below), `innerHTML`, `classList`, `children`, `parentElement`, `documentElement`, `getAnimations`. Companions the list implies: `getAttribute`, `hasAttribute`, `removeAttribute`, `removeChild`, `createTextNode`.

CSS (`ve_style::Property`): background (colour, linear and radial gradient), position, inset, top, left, right, bottom, width, height, min-height, margin, padding, box-sizing, display (block, flex, grid, inline, none), gap, align-items, justify-*, place-*, flex, font-family, font-size, font-weight, font-style, letter-spacing, line-height, white-space, color, opacity, transform, transform-origin, border, border-radius, overflow, z-index, isolation, clip-path, box-shadow, mix-blend-mode, filter (blur, drop-shadow, the colour functions, `url(#id)`), backdrop-filter (blur and the colour functions), image-rendering, stroke, fill, stroke-width, stroke-linecap, stroke-linejoin, custom properties with `var()`.

Known gaps seen in the vawe fixtures: the individual transform properties `translate`, `rotate`, `scale` (the starter page in AGENTS.md uses `translate`), `text-align`, the `font` shorthand, `pointer-events`, `align-content`, `font-variant-numeric` (30 of the 48 fixture pages and the kinetic-type bench film hit these), `min-width`, `max-width`, `max-height`, `inset-*`, `object-fit`, `mask-*`. `vawe-engine check` lists them. Adding one is one line in `property.rs` plus its cascade, layout or paint support.

## Pinned versions

Checked on crates.io and docs.rs on 2026-12-09. Pins are exact in the root `Cargo.toml`.

| crate | version | why this one |
|---|---|---|
| deno_core | 0.414.0 | latest; pulls v8 0.6 (prebuilt static lib download on first build) |
| html5ever, markup5ever_rcdom | 0.40.1 | rcdom is a test-grade DOM; ve-dom copies it into its own arena at parse |
| selectors | 0.43.0 | Servo selector matching; the `Element` impl is the style agent's job |
| cssparser | 0.38.0 | used by selectors |
| lightningcss | 1.0.0-alpha.72 | typed property parse, no default features |
| taffy | 0.16.1, vendored in `vendor/taffy` | block, flex, grid; one change, `px_plus_percent` in `src/tree/taffy_tree.rs`: `TaffyTree` resolves a `calc()` that mixes px and `%` (upstream answers 0). Drop the vendor copy when `TaffyTree` takes a calc resolver |
| parley, fontique | 0.14.0 | text layout and font fallback; both need peniko 0.6 |
| parley_engine | 0.14.0, vendored in `vendor/parley_engine` | one change, `blink_mac_ascent` in `src/shape/shaped_text.rs`: a font named Times, Helvetica or Courier gets Blink's macOS ascent (rounded ascent plus 15% of rounded ascent + descent, `FontMetrics::AscentDescentWithHacks`). The bundled sans and serif faces carry those names (`ve-layout/src/fonts.rs`). Drop the vendor copy when parley takes a metrics hook |
| fontique | 0.14.0, vendored in `vendor/fontique` | one change, `FontInfoOverride::weight_range` in `src/font.rs`: a page `@font-face` face keeps its `font-weight` range, and `synthesis` follows Blink with it: the `wght` axis takes the asked weight clamped to the range, and a face whose range ends below 600 is emboldened when 600 or more is asked; and `FontInfoOverride::width_range`: font matching takes the asked width clamped to a face's `font-stretch` range, and so does the `wdth` axis. Drop the vendor copy when fontique takes `@font-face` ranges |
| vello_encoding | 0.12.1, vendored in `vendor/vello_encoding` | two changes. (1) `WorkSizes` in `src/config.rs`: the sizes of the GPU work buffers are an input, and `grown` gives the sizes a failed render asked for; upstream fixes them in `BufferSizes::new`. (2) `resolve_pending_images` in `src/resolve.rs`: when an image does not fit the 8192x8192 image atlas, the atlas is emptied and packed again, and an image that still does not fit fails the render. vello drew nothing in its place, and which images fitted depended on the frames before. Drop the vendor copy when vello does this |
| vello_shaders | 0.12.1, vendored in `vendor/vello_shaders` | two changes in `shader/fine.wgsl`. (1) Gradients and blurred rects are sampled at pixel centres, as images already are; upstream samples the corner, so a hard stop lands half a pixel late. (2) A `workgroupBarrier` at the start of `fill_path_ms`, between two fills of a tile. Without it one or two rows of a tile changed between runs under load: 20 of 600 renders of one 960x540 frame on Apple silicon, 0 of 800 with it. Drop the vendor copy when vello has both |
| tiny-skia | 0.12.0, vendored in `vendor/tiny-skia` | one change, `splat` of the seven vector types in `src/wide`: on ARM it is one `vdup` instruction. Upstream fills an array, which LLVM turns into a `memset_pattern16` call on macOS, inside the pixel loop. Same bytes, and canvas films seek about 20% faster. Drop the vendor copy when tiny-skia does this |
| skrifa | 0.50.0 | the exact version vello 0.12.1 asks for |
| vello | 0.12.1, vendored in `vendor/vello` | requires wgpu ^30, peniko ^0.6.1, skrifa ^0.50. One change in `src/render.rs` and `src/lib.rs`: each render reports how much of the work buffers it used (`Renderer::take_reports`). A frame that needs more draws nothing and upstream gives no error, so `ve-comp` reads the report, grows the buffers and draws the frame again. Drop the vendor copy when vello reports it |
| wgpu | 30.0.2 | NOT 31: vello 0.12.1 asks for ^30.0.0 |
| vello_svg | 0.12.0 | requires vello ^0.12, usvg ^0.48, kurbo ^0.13.1, peniko ^0.6.1; the root pin has `default-features = false` so the cpu build does not pull vello, `ve-paint/vello` turns the `vello` feature on |
| usvg | 0.48.0 | NOT 0.51: vello_svg 0.12.0 asks for ^0.48 |
| vello_cpu | 0.5.0 | `CpuCompositor` (feature `cpu`), with its `multithreading` feature so the thread count can be tested |
| fearless_simd | 1.3.0 | the exact version vello_cpu 0.5.0 uses; feature `force_support_fallback` gives the scalar level that `CpuCompositor` runs at |
| kurbo, peniko | 0.13.1, 0.6.1 | shared by vello, vello_svg, parley |
| libloading | 0.8.9 | loads ANGLE at run time (ve-js feature `webgl`); the version wgpu-hal already pulls |
| clap 4.6.10, regex 1.13.2, png 0.18.1, thiserror 2.0.21 | | tooling |

`cargo check -p ve-comp --features gpu -p ve-layout --features engine` passes with these pins (vello, vello_svg, usvg, wgpu, taffy, parley compile together).

Docs used:
- Dependency requirements read from the crates.io sparse index (`https://index.crates.io/ve/ll/vello`, `.../vello_svg`, `.../de/no/deno_core`).
- https://docs.rs/vello/0.12.1/vello/ (Scene, Renderer, RenderParams)
- https://docs.rs/vello_svg/0.12.0/vello_svg/
- https://docs.rs/wgpu/30.0.2/wgpu/
- https://docs.rs/parley/0.14.0/parley/ and https://docs.rs/fontique/0.14.0/fontique/
- https://docs.rs/taffy/0.16.1/taffy/
- https://docs.rs/lightningcss/1.0.0-alpha.72/lightningcss/
- https://docs.rs/html5ever/0.40.1/html5ever/ and https://docs.rs/markup5ever_rcdom/0.40.1/
- https://docs.rs/deno_core/0.414.0/deno_core/ (`extension!`, `op2`, `JsRuntime`)
- Wiring model: https://github.com/DioxusLabs/blitz (html5ever DOM, style, Taffy, Parley, Vello).

## Images

- `ve-image` decodes PNG, JPEG, WebP, GIF (first frame) and SVG from a file the page may name (`ve_dom::contain::resolve_page_file`: the page folder or the root, as for fonts and scripts) or a `data:` URL. A picture that does not load is a problem of the render (`ImageCache::failures`), so the frame fails with the reason. AVIF is not supported (it needs a C decoder).
- Layout reads the intrinsic size (`TaffyLayout::set_images`); an `<img>` with a missing file is 0 by 0. Paint emits `DisplayItem::Image` (a raster, tiled by the compositor with extend modes) or an `Svg` item for svg files. `DisplayItem::Resources` carries the cache so inline svg `<image href>` loads by the same rule.
- A `url()` in a linked stylesheet is relative to the stylesheet: `collect_style_sources` rewrites each relative url of the sheet to the page folder when it reads the sheet.
- An `<iframe>` has a document of its own (`iframe.contentDocument`), made from `srcdoc`, else the page file `src` names under the root, else `about:blank`. Its nodes share the page's `ve_dom::Document` arena under a second document node (`Document::create_frame_document`). Only the UA sheet and the frame's own sheets style it. The iframe is a replaced element: `Shared::frame_images` draws the frame document at the content box size in device pixels on the CPU compositor. Scripts in a frame document, and a remote or `data:` `src`, are refused by name.
- An SVG `data:` image whose drawing is HTML in `<foreignObject>` (`new Image()`, then `drawImage`) is drawn by the engine itself (`ve-render/src/snapshot.rs`): each `<foreignObject>` becomes a document of its own size with the image's `<style>` text, laid out and painted like a page, and drawn on the CPU compositor at the image's own pixel size, so the bytes do not depend on the GPU. Fonts load from `data:` urls. SVG drawing beside the `<foreignObject>` is refused by name.
- A raster drawn smaller than its size in device pixels is drawn from a mip level, as Chrome does: the smallest level still as large as the draw in both axes (cc `MipMapUtil::GetLevelForSize`), built with Skia's `SkMipmap` filters and cached (`ImageCache::mip`, `ve-image/src/mip.rs`). The compositor samples that level bilinearly. Canvas `drawImage` does the same at `imageSmoothingQuality` medium and high; at low (the default) Chrome uses no mips, so neither does the engine.
- vello_svg draws no svg filters. An svg picture (`<img>` or a background) whose one filtered element carries a `filter` attribute is drawn without the attribute under a filter layer, as inline svg is; more filtered elements, a filter set by a style or a filtered element with opacity are refused.

## Video

`<video>` is a replaced box that paints as `DisplayItem::Image`. The seek decides the frame: the page contract (`page-seek.js`) sets `currentTime` from `data-at`, `data-trim`, `data-trim-end` and `data-rate`, and a script may set it too. `currentTime` is clamped to the duration; `play`, `pause`, `loop`, `playbackRate` and `muted` change nothing. The setter fires `seeking` and a later `seeked`; `requestVideoFrameCallback` calls back once.

- `ve-js::video::probe` runs ffprobe once per file: size (times the sample aspect ratio), duration and every frame time.
- `ve-render/src/video.rs` keeps one ffmpeg process per element, decoding in order to rgba. The frame shown is the last one at or before the time. A window of 4 frames serves the travel probe and motion-blur subframes. A jump back or more than 120 frames ahead restarts ffmpeg at that frame (`-ss` is exact), so any worker count gives the same pixels.
- Colour follows Chrome, measured: the matrix comes from the frame height (601 below 720, 709 from 720) and the stream tag is ignored; `yuvj` streams are read as limited range.
- Layout: width and height attributes, then css, then the stream size; one side set keeps the stream ratio. `ve-paint` applies `object-fit` and `object-position`, clipping to the content box.
- Fails upfront (`ve_dom::diag`): unreadable file, alpha channel, `controls`. Not drawn: `poster` (the frame is always drawn), a video as a canvas `drawImage` source.

## CPU path (no GPU)

- `CpuCompositor` (`ve-comp`, feature `cpu`) draws the same display lists as `GpuCompositor`: fills, strokes, gradients, outer and inset box-shadow, layers, transforms, clips, blend modes, text, inline svg (vello_svg `RenderSink` over vello_cpu), css `blur` and `drop-shadow`, and motion-blur accumulation (`render_blurred`).
- `backdrop-filter`: the compositor draws what is under the element (from the nearest backdrop root: an ancestor with `filter`, opacity below 1 or an opacity animation, a mask, `clip-path`, a blend mode or its own backdrop filter; else the page) into a second surface, filters the part under the element's box with mirrored edges, and draws it clipped to the border box as the layer's first content. It is refused on rotated, skewed or 3D elements and together with a `filter` other than `blur()`, a mask or a blend mode on the same element. Chrome draws nothing for `-webkit-backdrop-filter`, so the engine ignores it.
- The stored Chrome pictures of a `backdrop-filter` page below device scale 1 are wrong: at scale 0.5 Chrome mirrors each backdrop from the wrong edges (diamond patterns). On `tests/pages/filters/backdrop-filter.html` at 0 s, 960x540 (ffmpeg SSIM, rgb24): the engine against Chrome's 1920x1080 frame shrunk to 960x540 is 0.994, Chrome's own 960x540 frame against that shrunk frame is 0.869, and the engine against it is 0.870. The engine draws the same picture at both scales; compare such pages at full size.
- A filter layer draws into its own canvas-sized surface, is blurred in f32 on its alpha bounding box (`blur::gaussian`) and is drawn back as an image.
- Blur: sigma below 5 is a direct kernel, from 5 up three box blurs per axis with a running sum (`blur::box_windows`, Kovesi widths). The cost does not depend on sigma. The GPU filter shader (`box_blur` in `filter.wgsl`) uses the same windows.
- Determinism: vello_cpu runs at the scalar SIMD level with no worker threads by default. `tests/cpu.rs` checks that the bytes are equal across runs and across 0, 1, 3 and 8 threads. `with_native_simd()` is faster but not guaranteed equal across machines.
- Docker: the `Dockerfile` at the root builds the cpu feature only on `rust:1.99-slim-bookworm` and runs `render_png` in `debian:bookworm-slim` with ffmpeg installed. `ve-cli` cannot build without the GPU yet (it depends on `ve-comp` with no feature choice and on ve-js), so the image holds the `render_png` example until ve-cli grows a `cpu` feature.
- `render_png` of the fixed scene gives the same PNG bytes (sha256 59fc3158...) on macOS arm64 and in the Linux arm64 container. x86_64 Linux is not tested yet.
- Parity (`cargo test -p ve-comp --features gpu,cpu --test parity -- --nocapture`) prints max channel difference and PSNR per case; every case is above 44 dB.

## Text

Measured against Chrome on macOS, the reference for the Chrome frames.

- Generic families: Chrome draws `sans-serif`, `serif` and `monospace` in Helvetica, Times and Menlo. The pinned stand-ins (`crates/ve-layout/fonts`) are Liberation Sans (Helvetica's advance widths), Liberation Serif (Times' advance widths) and DejaVu Sans Mono (Menlo's widths and shapes). `fonts.rs` writes each macOS font's hhea ascent and descent into its stand-in, with Blink's extra 15% of ascent + descent on the ascent of Helvetica and Times. Chrome rounds ascent, descent and that 15% separately, so about one size in five is 1 px off.
- Web fonts: line heights and baselines of Archivo, Big Shoulders, Bricolage Grotesque, Instrument Serif and Geist Mono (hhea equal to OS/2 typo in each) match Chrome at 12 to 90 px, except where the ascent ends in exactly .5.
- Position: `TaffyLayout` puts each glyph baseline on a whole device pixel and each glyph origin on a quarter device pixel, as Skia does for unrotated text; `Viewport::scale` is the device pixels per page pixel (`PageRenderer` passes the frame scale).
- Raster: both compositors fill glyph paths from `outline::GlyphCache`. Core Text font smoothing widens each glyph by `smoothing_dilation(ppem)` device pixels on each side and raises its top edges by twice that, bottoms staying put; the paths carry the same offset (FreeType's emboldening).
- Synthesis: a face with no italic is skewed by tan 14 degrees; a face 200 or more lighter than asked for is emboldened by Skia's fake-bold width.
- Page faces follow Blink's `@font-face` weight range: the `wght` axis takes the asked weight clamped to the range, and a face whose range ends below 600 is emboldened when 600 or more is asked.
- Width: a page face's `font-stretch` descriptor (one value or a range) takes part in font matching, and the `wdth` axis takes the asked `font-stretch` clamped to it, as Blink does. A face without the descriptor matches by its own width and its `wdth` axis takes the asked value. A font with no `wdth` axis and no wider face draws at its own width, as in Chrome.
- `font-variation-settings` sets its axes after `font-weight`, `font-stretch` and the optical size (CSS Fonts 4), so its values win; an axis the font lacks changes nothing. Two lists that name the same axes in the same order blend axis by axis in an animation; other pairs are discrete.
- Optical size: the `opsz` axis of a variable font is the font size in px, as Blink does for `font-optical-sizing: auto` (the only value ve-style takes).
- `system-ui`, `-apple-system` and `BlinkMacSystemFont` are the installed system UI font (San Francisco on macOS, as in Chrome): no free font has its metrics. The page gets a warning, as for any system font; on a machine with none, the next family of the list is used.

## 3D transforms

- ve-style types `rotateX/Y`, `rotate3d`, `translateZ`, `translate3d`, `scale3d`, `perspective()`, `matrix3d()` and the properties `perspective`, `perspective-origin`, `transform-style`, `backface-visibility`. ve-anim blends them as 4x4 matrices like Chrome.
- ve-paint builds each element's plane: the parent's `perspective` about its `perspective-origin`, then `transform` about `transform-origin` (`transform3d::Mat4`, column-major like `matrix3d()`). The plane is flattened onto the parent (no `preserve-3d`, as Chrome draws a flat context). An affine result stays `LayerParams::transform`; a projective one becomes `LayerParams::projection` (a 3x3 homography and the layer's ink bounds). Clip and filters of a projected layer move to an inner layer, so they apply in the element's plane.
- `backface-visibility: hidden` drops an element whose back faces the viewer (Chrome's `IsBackFaceVisible`: the sign of the flattened determinant times the 4x4 determinant).
- The GPU compositor keeps the texture of a filter or warp pass when its scene is bit for bit the one it drew last frame, its stage uniforms are equal and no image it samples was drawn again since frame (`ve-comp/src/reuse.rs`); scenes with glyph runs always draw again.
- Both compositors draw a projected layer into its own texture at the largest magnification of the map over the layer (`plan_layer`, capped at 8x and 4096 px), with a transparent one-texel edge, then resample it onto the target per pixel through the inverse map. A pixel whose source `w` is at or below zero is empty, as Chrome clips quads at `w <= 0`.
- The resampler (`ve_comp::warp::resample`, and `shaders/warp.wgsl` on the GPU) uses 8-bit fixed-point bilinear weights and an integer blend. The GPU path also draws pictures (`<img>`, backgrounds, `<canvas>`, `<video>`) through it, so their filtering does not depend on where vello's image atlas puts them: the bytes are the same for 1 and 3 workers.
- A `preserve-3d` element (when no grouping property, such as `opacity` below 1, `filter` or an overflow clip, makes it flat) starts a 3D context. Each child with a transform is a plane under the accumulated 4x4 map, and its own `preserve-3d` adds its children to the same context. Planes that draw something are ordered like Chrome's BSP tree: the first plane in DOM order splits the rest into behind and in front.
- The `translate`, `rotate` and `scale` properties take their z parts, and `transform-origin` takes a z offset (lightningcss rejects it, so ve-style reads the three words itself).
- Not drawn exactly, recorded as unsupported: two planes of a 3D context that cross. Chrome splits them; this engine draws each whole, in BSP order.

## Faithful or fail

A render never writes a wrong film and exits 0. A stage that meets input it cannot draw as written calls `ve_dom::diag::unsupported(property, value, reason)` (or `problem(text)`); the list is per thread. `PageRenderer::problems()` joins that list with the `@font-face` sources that did not load (with the reason for each) and the uncaught page errors. `ve-cli` checks it after the page opens and after every frame, and exits 3 with `error:` and `fix:` lines. `check` also fails on an unreadable script, a missing module import, an empty page and every API in `NULL_FALLBACK_APIS`. A compositor that skips something (bad clip path, bad svg, a font that was never loaded) returns an error.

## WebGPU pages (three.js `WebGPURenderer`)

- `navigator.gpu` is Deno's WebGPU (`ve-js/src/webgpu.rs`, `js/webgpu.js`; deno_webgpu 0.228.0 pins wgpu-core 29, vello uses wgpu 30, so two copies live in the process and share no textures). `canvas.getContext('webgpu')` renders into an offscreen texture; at the end of each seek the frame is copied to `PageState::canvas_frames` and drawn as `DisplayItem::Image`.
- Bare imports resolve through the page's `<script type="importmap">` (`examples/three-webgpu`).
- A GPU error that the page does not catch with `pushErrorScope` (an invalid shader or pipeline, a bad buffer write) and a lost device are page errors, so the render exits 3; Chrome only logs them and draws nothing for the failed call. The event loop runs once after each seek, so an error of the last seek is reported too.
- three.js falls back to WebGL2 when it finds no adapter: check `renderer.backend.isWebGPUBackend` (class names are minified).

## WebGL pages (shaders, three.js `WebGLRenderer`)

Why ANGLE: `docs/webgl-approach.md`.

- `getContext('webgl'|'experimental-webgl'|'webgl2')` gives each canvas an ANGLE context (OpenGL ES 2 or 3 on Metal) created in WebGL compatibility mode with robust resource init, as Chrome's passthrough decoder does. ANGLE validates and translates the page's GLSL, so shaders compile as in Chrome.
- ANGLE is `dlopen`ed at the first WebGL context from `VE_ANGLE_DIR`, the binary's folder, then `~/.cache/vawe-engine/angle` (libEGL and libGLESv2 that `engine/scripts/build-angle.sh` builds from the ANGLE revision of the pinned Chrome, named in their `REVISION` file); `VE_ANGLE_DIR`, when set, is the only folder searched. With none, or another revision, `getContext` reports a page error that names `engine/scripts/build-angle.sh` (exit 3).
- `js/webgl.js` owns the WebGL objects, overloads, `pixelStorei` WebGL state, size checks of client buffers and the extension objects (constants and methods as Chrome 156 lists them). `src/webgl.rs` holds the GL entry points and the drawing buffer.
- Drawing buffer: an FBO stands for the default framebuffer, as Blink's `DrawingBuffer`: RGBA8 or RGB8 (`alpha: false`), depth and stencil, 4 MSAA samples with `antialias` resolved by a blit. At the end of every seek a canvas drawn since the last one is read back, flipped and premultiplied into `canvas_frames`; without `preserveDrawingBuffer` it is then cleared.
- A 2d `drawImage` of a WebGL canvas reads its drawing buffer at the call, as Chrome does.
- `devicePixelRatio` is the output scale (0.25 for a 1920x1080 page at 480x270) and `vawe.renderFps` the render fps (60 for a still), as `bin/vawe` sets them: pages size their canvases and seed their grain from these.
- Texture sources: a 2d or WebGL canvas, an `<img>`, `ImageData` and `createImageBitmap` of those, with `UNPACK_FLIP_Y_WEBGL` and `UNPACK_PREMULTIPLY_ALPHA_WEBGL`, to `RGBA`, `RGB`, `RED`, `RG`, `ALPHA`, `LUMINANCE` and `LUMINANCE_ALPHA` bytes.
- Threads: ANGLE's Metal backend draws black when contexts are current on two threads at once. A worker takes a process lock at its first GL call of a JS turn and releases its context at the end of the turn (`GlTurn` in `lib.rs`), so the workers' GL work runs one at a time, like Chrome's one GPU thread.
- Refused with a page error (exit 3): queries, transform feedback, `getUniform`, `toDataURL` of a WebGL canvas, a `<video>` texture source, a DOM source at another size than its own, `UNPACK_FLIP_Y_WEBGL` or premultiply with an `ArrayBufferView`, and every extension method not listed in `EXT_IMPL`.

## Exit codes

Same numbers as `harness/lib/exit-codes.mjs`; every failure prints `error:` lines and one `fix:` line.

| code | name | cause |
|---|---|---|
| 0 | ok | |
| 1 | error | other error |
| 2 | usage | bad flag or argument (clap also exits 2) |
| 3 | contract | the page breaks the contract or uses an unsupported feature (`check` finds one) |
| 4 | engine | GPU, ffmpeg or V8 lost |
| 5 | io | file or IO |
| 6 | refused | refused by a gate (approval or critique missing; unused here) |

## Commands

- `vawe-engine render <page> --fps 60 --duration 1 --out out.mp4 --size 1920x1080`: duration defaults to `<meta name="duration">` (`auto` is not supported yet).
- `vawe-engine still <page> --t 0.5 --out out.png`
- `vawe-engine check <page>`: static scan of the css (style tags, linked sheets that exist, `style=` attributes) and the scripts (inline and local `src`); exit 3 if anything is unsupported.
- `vawe-engine conformance <dir> [--strict] [--reference <dir>]`: lists pages and their check result; with `--reference` renders each page at the seconds of its reference pngs and prints SSIM and PSNR. Zero pages, a reference folder that cannot be read, a page with no reference and an unreadable png are errors.
- `vawe-engine verify <pages-or-dirs...> | --golden [--at 0,1.5] [--size WxH] [--timings]`: per page runs check, renders the frames at 0, 25%, 50%, 75% and the last frame (twice, and split over 3 workers, hashes must match) and prints one table; exit 3 if any page fails. Without `--size`, a page renders at its `<meta name="verify-size" content="WxH">`, else 480x270. `--golden` verifies `verify/golden.txt` (paths relative to the vawe repo). `--timings` prints mean ms per stage; a stage the renderer does not measure prints `n/a` (`ve-cli/src/tools/timings.rs` maps `Timings` fields to stages). `render --timings` prints the wall ms per frame and the mean ms per stage of every rendered frame (summed over its motion-blur subframes and over workers, so a stage reads as one worker's time per frame), plus encode on the writer thread.
- `vawe-engine bench <page> --frames 60`: ms per frame.

## Milestones and owners

- M1 style and layout (ve-style, ve-layout): selectors, cascade, var(), box model, flex and grid through Taffy, text through Parley, `getBoundingClientRect`.
- M2 paint and compositor (ve-paint, ve-comp): display list to Vello scene, gradients, shadows, layers, blend, filters, inline svg, GPU readback, motion-blur accumulation, `Compositor` on the GPU.
- M3 JS and animation (ve-js, ve-anim): DOM ops over the arena, page-contract scripts unchanged, `.animate`, `getAnimations`, CSS keyframes, fonts, `getContext` null.
- M4 cli, encode, conformance (ve-cli, ve-encode): slice workers, ordered sink, determinism test, bench.
