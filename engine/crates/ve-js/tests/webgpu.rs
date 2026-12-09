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
            ("page.html", r#"<script type="importmap">{"imports":{"lib":"./lib.js","pkg/":"./pkg/"}}</script><script type="module">import { n } from 'lib'; import { m } from 'pkg/a.js'; window.out = n + m;</script>"#),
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
