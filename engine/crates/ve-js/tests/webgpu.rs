use std::path::PathBuf;
use ve_js::{JsPage, PageOptions};

fn temp_page(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ve-js-webgpu-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir.join("page.html")
}

#[test]
fn import_map_resolves_bare_specifiers() {
    let page = temp_page(
        "importmap",
        &[
            (
                "page.html",
                r#"<script type="importmap">{"imports":{"lib":"./lib.js","pkg/":"./pkg/"}}</script><script type="module">import { n } from 'lib'; import { m } from 'pkg/a.js'; window.out = n + m;</script>"#,
            ),
            ("lib.js", "export const n = 40;"),
        ],
    );
    std::fs::create_dir_all(page.parent().unwrap().join("pkg")).unwrap();
    std::fs::write(page.parent().unwrap().join("pkg/a.js"), "export const m = 2;").unwrap();
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert_eq!(p.errors(), Vec::<String>::new());
    assert_eq!(p.eval_json("window.out").unwrap(), "42");
}

const CLEAR: &str = r#"<body><script>
const canvas = document.createElement('canvas'); canvas.width = 8; canvas.height = 6; document.body.appendChild(canvas);
(async () => {
  const adapter = await navigator.gpu.requestAdapter();
  if (!adapter) { window.state = 'no-adapter'; return; }
  const device = await adapter.requestDevice();
  const ctx = canvas.getContext('webgpu');
  ctx.configure({ device, format: 'bgra8unorm', alphaMode: 'opaque' });
  window.draw = () => {
    const enc = device.createCommandEncoder();
    const pass = enc.beginRenderPass({ colorAttachments: [{ view: ctx.getCurrentTexture().createView(), clearValue: { r: 1, g: 0, b: 0, a: 1 }, loadOp: 'clear', storeOp: 'store' }] });
    pass.end();
    device.queue.submit([enc.finish()]);
  };
  window.state = 'ready';
})();
</script></body>"#;

#[test]
fn webgpu_canvas_clear_reads_back_as_rgba() {
    let mut p = JsPage::open(&temp_page("clear", &[("page.html", CLEAR)]), PageOptions::default()).unwrap();
    assert_eq!(p.errors(), Vec::<String>::new());
    p.eval_json("new Promise((r) => { const w = () => (window.state ? r(window.state) : setTimeout(w, 1)); w(); })").unwrap();
    let state = p.eval_json("window.state").unwrap();
    if state == "\"no-adapter\"" {
        eprintln!("no WebGPU adapter on this machine: skipped");
        return;
    }
    p.eval_json("window.draw()").unwrap();
    p.seek(0.0).unwrap();
    let frame = p.with_state(|s| s.canvas_frames.values().next().cloned()).expect("the canvas was read back");
    assert_eq!((frame.width, frame.height), (8, 6));
    assert_eq!(&frame.rgba[..4], &[255, 0, 0, 255], "bgra8unorm red must read back as rgba red");
}

#[test]
fn three_webgpu_renderer_runs_on_the_webgpu_backend() {
    let page = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/three-webgpu/page.html");
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    p.eval_json("window.seek(0.15).then(() => 0)").unwrap();
    // Without the vawe page clock, three's requestAnimationFrame polling is a real timer loop that never ends.
    let errors: Vec<String> = p.errors().into_iter().filter(|e| !e.contains("real timer loop never ended")).collect();
    assert_eq!(errors, Vec::<String>::new());
    assert_eq!(p.console().iter().filter(|(l, _)| l == "error").count(), 0, "{:?}", p.console());
    assert_eq!(p.eval_json("window.__backend").unwrap(), "\"webgpu\"", "three.js fell back to WebGL2");
    assert!(p.with_state(|s| s.canvas_frames.len()) == 0, "frames are read back at the end of a seek, not before");
    p.seek(0.15).unwrap();
    let frame = p.with_state(|s| s.canvas_frames.values().next().cloned()).expect("the canvas was read back");
    assert!(frame.rgba.chunks_exact(4).any(|px| px[0] > 100), "the star is drawn");
}

/// A full-canvas triangle whose fragment shader is `fragment`; `window.draw()` submits it, `window.state` says when it is ready.
fn shader_page(decls: &str, fragment: &str) -> String {
    format!(
        r#"<body><script>
const canvas = document.createElement('canvas'); canvas.width = 40; canvas.height = 40; document.body.appendChild(canvas);
const code = `{decls}
struct VOut {{ @builtin(position) pos: vec4f, @location(0) uv: vec2f }};
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {{
  var p = array<vec2f, 3>(vec2f(-1.0, -1.0), vec2f(3.0, -1.0), vec2f(-1.0, 3.0));
  var o: VOut; o.pos = vec4f(p[i], 0.0, 1.0); o.uv = vec2f(p[i].x, -p[i].y) * 0.5 + 0.5; return o;
}}
@fragment fn fs(v: VOut) -> @location(0) vec4f {{ {fragment} }}`;
(async () => {{
  const adapter = await navigator.gpu.requestAdapter();
  if (!adapter) {{ window.state = 'no-adapter'; return; }}
  const device = await adapter.requestDevice();
  const ctx = canvas.getContext('webgpu');
  ctx.configure({{ device, format: 'rgba8unorm', alphaMode: 'opaque' }});
  const module = device.createShaderModule({{ code }});
  const pipeline = device.createRenderPipeline({{ layout: 'auto', vertex: {{ module, entryPoint: 'vs' }}, fragment: {{ module, entryPoint: 'fs', targets: [{{ format: 'rgba8unorm' }}] }} }});
  window.draw = () => {{
    const enc = device.createCommandEncoder();
    const pass = enc.beginRenderPass({{ colorAttachments: [{{ view: ctx.getCurrentTexture().createView(), clearValue: {{ r: 0, g: 0, b: 1, a: 1 }}, loadOp: 'clear', storeOp: 'store' }}] }});
    pass.setPipeline(pipeline); pass.draw(3); pass.end();
    device.queue.submit([enc.finish()]);
  }};
  window.overrun = () => {{
    const b = device.createBuffer({{ size: 16, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST }});
    device.queue.writeBuffer(b, 0, new Float32Array(64));
  }};
  window.state = 'ready';
}})();
</script></body>"#
    )
}

/// Opens the page and waits for its device; `None` on a machine with no WebGPU adapter.
fn ready_page(name: &str, html: &str) -> Option<JsPage> {
    let mut p = JsPage::open(&temp_page(name, &[("page.html", html)]), PageOptions::default()).unwrap();
    p.eval_json("new Promise((r) => { const w = () => (window.state ? r(window.state) : setTimeout(w, 1)); w(); })").unwrap();
    if p.eval_json("window.state").unwrap() == "\"no-adapter\"" {
        eprintln!("no WebGPU adapter on this machine: skipped");
        return None;
    }
    Some(p)
}

fn pixel(p: &mut JsPage, x: usize, y: usize) -> [u8; 4] {
    let frame = p.with_state(|s| s.canvas_frames.values().next().cloned()).expect("the canvas was read back");
    let i = (y * frame.width as usize + x) * 4;
    frame.rgba[i..i + 4].try_into().unwrap()
}

/// The 39 points of a circle of radius 0.4 about the centre, in uv.
fn circle_points(constructor: &str) -> String {
    (0..39)
        .map(|i| {
            let a = i as f64 * std::f64::consts::TAU / 39.0;
            format!("{constructor}({:.4}, {:.4})", 0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

#[test]
fn a_module_scope_array_of_vec2f_indexed_in_a_fragment_shader_draws() {
    let lookup = "var d = 1e9; for (var k = 0u; k < 39u; k++) { d = min(d, distance(v.uv, PTS[k])); } return select(vec4f(0.0, 0.0, 0.0, 1.0), vec4f(1.0, 1.0, 0.0, 1.0), d < 0.05);";
    let decls = [
        format!("const PTS = array<vec2f, 39>({});", circle_points("vec2f")),
        format!("var<private> PTS: array<vec2f, 39> = array<vec2f, 39>({});", circle_points("vec2f")),
        format!("const PTS = array({});", circle_points("vec2")),
    ];
    for (i, decl) in decls.iter().enumerate() {
        let Some(mut p) = ready_page(&format!("pts{i}"), &shader_page(decl, lookup)) else { return };
        p.eval_json("window.draw()").unwrap();
        p.seek(0.0).unwrap();
        assert_eq!(p.errors(), Vec::<String>::new(), "{decl}");
        assert_eq!(pixel(&mut p, 20, 20), [0, 0, 0, 255], "centre, {decl}");
        assert_eq!(pixel(&mut p, 36, 20), [255, 255, 0, 255], "point 0 at uv (0.9, 0.5), {decl}");
    }
}

#[test]
fn an_invalid_shader_is_a_page_error() {
    let Some(mut p) = ready_page("bad-shader", &shader_page("", "return vec4f(missing, 1.0);")) else { return };
    p.eval_json("window.draw()").unwrap();
    p.seek(0.0).unwrap();
    let errors = p.errors();
    assert!(errors.iter().any(|e| e.contains("GPUValidationError") && e.contains("missing")), "{errors:?}");
}

#[test]
fn a_gpu_error_in_the_last_seek_is_a_page_error() {
    let Some(mut p) = ready_page("overrun", &shader_page("", "return vec4f(1.0);")) else { return };
    p.seek(0.0).unwrap();
    assert_eq!(p.errors(), Vec::<String>::new());
    p.eval_json("window.__pageSeek = () => window.overrun()").unwrap();
    p.seek(1.0).unwrap();
    let errors = p.errors();
    assert!(errors.iter().any(|e| e.contains("overrunning")), "{errors:?}");
}
