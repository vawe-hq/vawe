//! WebGL over ANGLE: these tests skip when no ANGLE build is found (see docs/webgl-approach.md).
use std::path::PathBuf;
use ve_js::{JsPage, PageOptions};

fn temp_page(name: &str, html: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ve-js-webgl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("page.html"), html).unwrap();
    dir.join("page.html")
}

fn open(name: &str, html: &str) -> Option<JsPage> {
    let mut p = JsPage::open(&temp_page(name, html), PageOptions::default()).unwrap();
    if p.errors().iter().any(|e| e.contains("WebGL needs ANGLE")) {
        eprintln!("no ANGLE build on this machine: skipped");
        return None;
    }
    assert_eq!(p.errors(), Vec::<String>::new());
    Some(p)
}

const FIELD: &str = r#"<body><script>
const canvas = document.createElement('canvas'); canvas.width = 4; canvas.height = 2; document.body.appendChild(canvas);
const gl = canvas.getContext('webgl', { preserveDrawingBuffer: true, antialias: false });
const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); return s; };
const p = gl.createProgram();
gl.attachShader(p, sh(gl.VERTEX_SHADER, 'attribute vec2 a; void main() { gl_Position = vec4(a, 0.0, 1.0); }'));
gl.attachShader(p, sh(gl.FRAGMENT_SHADER, 'precision highp float; uniform vec2 u_res; uniform float u_g; void main() { gl_FragColor = vec4(gl_FragCoord.x / u_res.x, u_g, gl_FragCoord.y / u_res.y, 1.0); }'));
gl.linkProgram(p);
if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p));
gl.useProgram(p);
gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
const at = gl.getAttribLocation(p, 'a');
gl.enableVertexAttribArray(at);
gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
gl.uniform2fv(gl.getUniformLocation(p, 'u_res'), [4, 2]);
const ug = gl.getUniformLocation(p, 'u_g');
window.draw = (v) => { gl.uniform1f(ug, v); gl.drawArrays(gl.TRIANGLES, 0, 3); };
window.read = () => { const px = new Uint8Array(4 * 2 * 4); gl.readPixels(0, 0, 4, 2, gl.RGBA, gl.UNSIGNED_BYTE, px); return Array.from(px); };
</script></body>"#;

#[test]
fn webgl1_draw_reads_back_and_presents_top_down() {
    let Some(mut p) = open("field", FIELD) else { return };
    p.eval_json("window.draw(0.5)").unwrap();
    assert_eq!(p.errors(), Vec::<String>::new());
    let px: Vec<u8> = serde_json::from_str(&p.eval_json("window.read()").unwrap()).unwrap();
    // Bottom row first: x = 0.5 / 4 and y = 0.5 / 2.
    assert_eq!(&px[..4], &[32, 128, 64, 255]);
    assert_eq!(&px[16..20], &[32, 128, 191, 255]);
    p.seek(0.0).unwrap();
    let frame = p.with_state(|s| s.canvas_frames.values().next().cloned()).expect("the canvas was presented");
    assert_eq!((frame.width, frame.height), (4, 2));
    assert_eq!(&frame.rgba[..4], &[32, 128, 191, 255], "the frame is top-down");
}

#[test]
fn webgl_frames_are_equal_across_pages() {
    let frame = |name: &str| -> Option<Vec<u8>> {
        let mut p = open(name, FIELD)?;
        p.eval_json("window.draw(0.25)").unwrap();
        p.seek(0.0).unwrap();
        Some(p.with_state(|s| s.canvas_frames.values().next().unwrap().rgba.to_vec()))
    };
    let (Some(a), Some(b)) = (frame("det-a"), frame("det-b")) else { return };
    assert_eq!(a, b);
}

#[test]
fn a_frame_drawn_while_only_boxes_were_read_shows_at_the_next_look() {
    let once = FIELD.replace("preserveDrawingBuffer: true", "preserveDrawingBuffer: false");
    let Some(mut p) = open("unread", &once) else { return };
    let green = |p: &mut JsPage| p.with_state(|s| s.canvas_frames.values().next().map(|f| f.rgba[1]));
    p.eval_json("window.draw(0.5)").unwrap();
    p.seek_as(0.0, true).unwrap();
    assert_eq!(green(&mut p), None, "a seek for boxes reads no pixels back");
    p.seek(40.0).unwrap();
    assert_eq!(green(&mut p), Some(128), "the page did not draw again, so its last frame stays");
    p.eval_json("window.draw(0.25)").unwrap();
    p.seek_as(80.0, true).unwrap();
    p.flush_canvases().unwrap();
    assert_eq!(green(&mut p), Some(64));
}

const MSAA: &str = r#"<body><script>
const canvas = document.createElement('canvas'); canvas.width = 16; canvas.height = 16; document.body.appendChild(canvas);
const gl = canvas.getContext('webgl2');
const sh = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s)); return s; };
const p = gl.createProgram();
gl.attachShader(p, sh(gl.VERTEX_SHADER, '#version 300 es\nin vec2 a; void main() { gl_Position = vec4(a, 0.0, 1.0); }'));
gl.attachShader(p, sh(gl.FRAGMENT_SHADER, '#version 300 es\nprecision highp float; out vec4 o; void main() { o = vec4(1.0); }'));
gl.linkProgram(p);
gl.useProgram(p);
const vao = gl.createVertexArray(); gl.bindVertexArray(vao);
gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1]), gl.STATIC_DRAW);
gl.enableVertexAttribArray(0);
gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
gl.clearColor(0, 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT);
gl.drawArrays(gl.TRIANGLES, 0, 3);
window.info = [gl.getParameter(gl.SAMPLES), gl.getParameter(gl.VERSION), gl.getContextAttributes().antialias, gl.getError()];
</script></body>"#;

#[test]
fn webgl2_antialias_resolves_four_samples_and_clears_after_present() {
    let Some(mut p) = open("msaa", MSAA) else { return };
    assert_eq!(p.eval_json("window.info").unwrap(), r#"[4,"WebGL 2.0 (OpenGL ES 3.0 Chromium)",true,0]"#);
    p.seek(0.0).unwrap();
    let frame = p.with_state(|s| s.canvas_frames.values().next().cloned()).unwrap();
    let px = |x: usize, y: usize| frame.rgba[(y * 16 + x) * 4];
    assert_eq!(px(0, 15), 255, "inside the triangle");
    assert_eq!(px(15, 0), 0, "outside the triangle");
    let edge: Vec<u8> = (0..16).map(|i| px(i, i)).collect();
    assert!(edge.iter().any(|v| *v != 0 && *v != 255), "the diagonal edge is antialiased: {edge:?}");
    let cleared: Vec<u8> = serde_json::from_str(
        &p.eval_json("(() => { const b = new Uint8Array(4); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, b); return Array.from(b); })()").unwrap(),
    )
    .unwrap();
    assert_eq!(cleared, [0, 0, 0, 0], "without preserveDrawingBuffer the buffer is cleared after the present");
}

#[test]
fn unsupported_calls_are_page_errors() {
    let Some(mut p) = open("refuse", "<body><script>window.gl = document.createElement('canvas').getContext('webgl2');</script></body>") else { return };
    let _ = p.eval_json("(() => { try { gl.createQuery(); } catch (e) { return 1; } })()");
    assert!(p.errors().iter().any(|e| e.contains("createQuery is not supported by the engine")), "{:?}", p.errors());
}

#[test]
#[ignore]
fn bench_calls() {
    let Some(mut p) = open("bench", FIELD) else { return };
    let t = std::time::Instant::now();
    p.eval_json("(() => { for (let i = 0; i < 20000; i++) window.draw(i / 20000); gl.finish(); })()").unwrap();
    eprintln!("20000 uniform + draw pairs: {:?}", t.elapsed());
}

#[test]
fn a_2d_draw_image_of_a_webgl_canvas_copies_its_drawing_buffer() {
    let Some(mut p) = open("copy", FIELD) else { return };
    let js = "(() => { window.draw(0.5); const c = document.createElement('canvas'); c.width = 4; c.height = 2; const g = c.getContext('2d'); g.drawImage(canvas, 0, 0); return Array.from(g.getImageData(0, 0, 1, 1).data); })()";
    let px: Vec<u8> = serde_json::from_str(&p.eval_json(js).unwrap()).unwrap();
    assert_eq!(p.errors(), Vec::<String>::new());
    assert_eq!(px, [32, 128, 191, 255], "the top-left pixel of the drawing buffer");
}
