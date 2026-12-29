# WebGL in vawe-engine: the approach

Chrome on macOS runs WebGL as a WebGL-compatibility ANGLE context on Metal (measured: renderer
`ANGLE Metal Renderer: Apple M4`, 4 MSAA samples, `WebGL 2.0 (OpenGL ES 3.0 Chromium)`). Blink passes
the page's GLSL to ANGLE unchanged; ANGLE validates it against the WebGL spec and translates it to MSL.

| | fidelity to Chrome | determinism | build time, size | effort | risk |
|---|---|---|---|---|---|
| (a) ANGLE, loaded at run time | same translator, same Metal backend, same MSAA resolve | Metal on one GPU gives the same bytes per run and per context | none at build; 6 MB of dylibs at run time, built once | a thin GLES binding per WebGL call | an ANGLE build must be on the machine |
| (b) WebGL on wgpu, GLSL ES via naga | our own translator: precision, derivatives, sampler and MSAA rules differ | same as (a) | naga already linked | the whole GL state machine on pipelines, plus a GLSL ES 1.00/3.00 rewrite; three.js shaders use many corners naga's glsl front end does not take | high: every three.js chunk is a new translation bug |
| (c) macOS OpenGL 4.1 (CGL) | a third translator (Apple's GL over Metal), deprecated | same | none | GLSL ES to GLSL 410 rewrite plus WebGL validation by hand | medium, and Apple can drop it |
| (d) ANGLE on SwiftShader (Vulkan) | CPU float paths differ from the Metal refs | same bytes on every machine | 13 MB | same binding as (a) | slow for three.js scenes |

## Pick: (a)

Chrome links ANGLE into its framework (the headless shell's `libEGL.dylib` and `libGLESv2.dylib` are
736-byte stubs), so `engine/scripts/build-angle.sh` builds the two dylibs from `ANGLE_REVISION` (in `crates/ve-js/src/webgl.rs`, from
Chrome's DEPS; Metal backend only, 6 MB, about 10 minutes) into `~/.cache/vawe-engine/angle`. The engine
`dlopen`s them, so the cargo build does not change. ANGLE is BSD-3: a release can ship the dylibs next to
the binary. Search order: `VE_ANGLE_DIR` alone when set, else the binary's folder, then the cache.
With none found, or a `REVISION` file that names another revision, `getContext('webgl*')` is
refused (exit 3) with an error that names `engine/scripts/build-angle.sh`.

- Context: `EGL_PLATFORM_ANGLE_TYPE_METAL_ANGLE`, surfaceless, `EGL_CONTEXT_WEBGL_COMPATIBILITY_ANGLE`
  and robust resource init, as Chrome's passthrough decoder asks. One EGL context per canvas.
- Drawing buffer: an FBO as Blink's `DrawingBuffer` (RGBA8 or RGB8, depth/stencil, 4x MSAA renderbuffer
  when `antialias`, resolved by blit). `bindFramebuffer(null)` binds it.
- Present: at the end of a seek, a canvas drawn since the last present is resolved, read back, flipped,
  and stored as premultiplied RGBA in `PageState::canvas_frames`. Without `preserveDrawingBuffer` the
  buffer is cleared after the read, as Chrome clears after compositing.
- Unknown WebGL calls and unsupported sources (`texImage2D` of a video) throw a page error, so the render
  exits 3; nothing draws wrong silently.

(d) stays open for a later CPU-only build: the same binding over ANGLE's Vulkan backend.
