use std::path::{Path, PathBuf};
use ve_js::{JsPage, PageOptions};

fn temp_page(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ve-js-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir.join("page.html")
}

fn open(name: &str, html: &str) -> JsPage {
    let page = temp_page(name, &[("page.html", html)]);
    JsPage::open(&page, PageOptions::default()).unwrap()
}

fn value(page: &mut JsPage, expr: &str) -> String {
    page.eval_json(expr).unwrap()
}

#[test]
fn a_relative_root_becomes_absolute() {
    let root = ve_js::contract_root(Path::new("/films/a/page.html"), Some(PathBuf::from("vawe")));
    assert_eq!(root, std::env::current_dir().unwrap().join("vawe"));
}

#[test]
fn dom_and_style_basics() {
    let mut p = open(
        "dom",
        r#"<body><div id="a" class="x y" style="color: red; --n: 3">hi<span>there</span></div>
        <script>
          const a = document.getElementById('a');
          a.classList.add('z'); a.classList.toggle('x');
          a.style.opacity = '0.5'; a.style.setProperty('--m', '7px'); a.style.letterSpacing = '2px';
          const b = document.createElement('p'); b.textContent = 'made'; document.body.appendChild(b);
          a.insertAdjacentHTML('beforeend', '<i data-k="v">i</i>');
          window.out = { cls: a.className, op: a.style.opacity, m: a.style.getPropertyValue('--m'), ls: a.style.getPropertyValue('letter-spacing'),
            text: a.textContent, kids: a.children.length, q: document.querySelectorAll('div > span, p').length, ds: a.querySelector('i').dataset.k,
            html: a.innerHTML, cs: getComputedStyle(a).getPropertyValue('--n'), closest: a.querySelector('span').closest('#a') === a };
        </script></body>"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let out: serde_json::Value = serde_json::from_str(&value(&mut p, "window.out")).unwrap();
    assert_eq!(out["cls"], "y z");
    assert_eq!(out["op"], "0.5");
    assert_eq!(out["m"], "7px");
    assert_eq!(out["ls"], "2px");
    assert_eq!(out["text"], "hitherei");
    assert_eq!(out["kids"], 2);
    assert_eq!(out["q"], 2);
    assert_eq!(out["ds"], "v");
    assert_eq!(out["html"], "hi<span>there</span><i data-k=\"v\">i</i>");
    assert_eq!(out["cs"], "3");
    assert_eq!(out["closest"], true);
}

#[test]
fn css_text_keeps_every_declaration() {
    let mut p = open(
        "css-text",
        r#"<body><p id="a" style="color: red !important; background: url('data:,a;b'); --N: 3"></p><p id="b"></p>
        <script>
          const [a, b] = [document.getElementById('a'), document.getElementById('b')];
          window.out = { first: a.style.cssText, empty: b.style.cssText };
          a.style.cssText += ';top:1px;';
          Object.assign(window.out, { added: a.style.cssText, top: a.style.top, priority: a.style.getPropertyPriority('color') });
        </script></body>"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let out: serde_json::Value = serde_json::from_str(&value(&mut p, "window.out")).unwrap();
    assert_eq!(out["first"], "color: red !important; background: url('data:,a;b'); --N: 3;");
    assert_eq!(out["empty"], "");
    assert_eq!(out["added"], "color: red !important; background: url('data:,a;b'); --N: 3; top: 1px;");
    assert_eq!(out["top"], "1px");
    assert_eq!(out["priority"], "important");
}

#[test]
fn meta_content_and_name_are_reflected() {
    let mut p = open(
        "meta",
        r#"<head><meta name="duration" content="5.5"><meta charset="utf-8"></head><body><script>
        const m = document.querySelector('meta[name="duration"]');
        window.out = [parseFloat(m.content), m.name, m instanceof HTMLMetaElement, document.querySelector('meta[charset]').charset];
    </script></body>"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.out"), r#"[5.5,"duration",true,"utf-8"]"#);
}

// A thread holds one live isolate at a time: a page is dropped before the next one opens.
fn samples(page: &Path, times: &[f64], options: PageOptions) -> Vec<Vec<ve_anim::AnimatedValue>> {
    let mut p = JsPage::open(page, options).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    times
        .iter()
        .map(|&t| {
            p.seek(t).unwrap();
            p.sample()
        })
        .collect()
}

#[test]
fn element_animate_is_seeked_and_deterministic() {
    let html = r#"<body><div id="a"></div><script>
        window.__pageSeek = (t) => { for (const a of document.getAnimations()) { a.pause(); a.currentTime = t * 1000; } };
        window.anim = document.getElementById('a').animate([{ opacity: 0, translate: '0px 0px' }, { opacity: 1, translate: '100px 0px' }], { duration: 1000, fill: 'both', easing: 'linear' });
    </script></body>"#;
    let page = temp_page("anim", &[("page.html", html)]);
    let times = [0.0, 250.0, 500.0, 1000.0, 1500.0, 250.0];
    let first = samples(&page, &times, PageOptions::default());
    let second = samples(&page, &times, PageOptions::default());
    assert_eq!(first, second);
    assert_eq!(first[1], first[5]);
    let opacity = first[1].iter().find(|v| v.property == "opacity").unwrap();
    assert_eq!(opacity.value.css(), "0.25");

    let mut a = JsPage::open(&page, PageOptions::default()).unwrap();
    a.seek(250.0).unwrap();
    assert_eq!(value(&mut a, "document.getAnimations().length"), "1");
    assert_eq!(value(&mut a, "window.anim.playState"), "\"paused\"");
    a.seek(1500.0).unwrap();
    assert_eq!(value(&mut a, "document.getAnimations()[0].effect.getComputedTiming().progress"), "1");
}

#[test]
fn css_keyframes_make_animations() {
    let mut p = open(
        "css",
        r#"<head><style>
          @keyframes grow { from { width: 0px } to { width: 200px } }
          .g { animation: grow 2s linear both }
        </style></head><body><div class="g" id="g"></div></body>"#,
    );
    assert_eq!(value(&mut p, "document.getAnimations().length"), "1");
    assert_eq!(value(&mut p, "document.getAnimations()[0].animationName"), "\"grow\"");
    p.seek(1000.0).unwrap();
    assert_eq!(value(&mut p, "getComputedStyle(document.getElementById('g')).width"), "\"100px\"");
}

#[test]
fn modules_with_top_level_await_and_relative_imports() {
    let page = temp_page(
        "modules",
        &[
            (
                "page.html",
                r#"<body><script type="module">import { n } from './lib/n.js'; await Promise.resolve(); window.got = n + 1; await document.fonts.ready;</script></body>"#,
            ),
            ("lib/n.js", "export const n = 41;"),
        ],
    );
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.got"), "42");
}

#[test]
fn image_fetch_and_node_apis_that_check_allows_run() {
    let page = temp_page(
        "apis",
        &[
            ("img.gif", "GIF89a\x03\x00\x02\x00"),
            ("data.txt", "hello"),
            (
                "page.html",
                r#"<body><ul id="l"><li class="a">1</li></ul><script type="module">
                const img = new Image(); img.src = 'img.gif'; await img.decode();
                const text = await (await fetch('data.txt')).text();
                const l = document.getElementById('l');
                const copy = l.firstElementChild.cloneNode(true); copy.textContent = '0'; l.insertBefore(copy, l.firstElementChild);
                const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
                l.insertAdjacentHTML('afterend', '<p class="a">p</p>');
                window.out = [img.naturalWidth, img.naturalHeight, text, l.textContent, svg.tagName, document.getElementsByClassName('a').length, document.getElementsByTagName('li').length];
                </script></body>"#,
            ),
        ],
    );
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.out"), r#"[3,2,"hello","01","svg",3,2]"#);
}

#[test]
fn page_errors_are_collected_not_fatal() {
    let mut p = open("errors", "<body><script>throw new Error('boom')</script><script>window.after = 1</script></body>");
    assert_eq!(p.errors().len(), 1);
    assert!(p.errors()[0].contains("boom"));
    assert_eq!(value(&mut p, "window.after"), "1");
}

#[test]
fn a_page_outside_a_checkout_runs_the_page_contract() {
    let mut p = open(
        "timers",
        "<body><script>window.order = []; setTimeout(() => order.push('b'), 20); setTimeout(() => order.push('a'), 10); window.seek = (t) => order.push(t); vawe.onFrame((t) => order.push(`hook ${t}`));</script></body>",
    );
    assert_eq!(value(&mut p, "window.order"), "[]");
    p.seek(15.0).unwrap();
    assert_eq!(value(&mut p, "window.order"), r#"["a",0.015,"hook 0.015"]"#);
    p.seek(20.0).unwrap();
    assert_eq!(value(&mut p, "window.order.slice(3)"), r#"["b",0.02,"hook 0.02"]"#);
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn html_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            html_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "html") {
            out.push(p);
        }
    }
}

#[test]
fn vawe_fixture_pages_run() {
    let root = repo();
    let mut files = Vec::new();
    html_files(&root.join("tests/fixtures/pages"), &mut files);
    files.sort();
    let mut report = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap().display().to_string();
        match JsPage::open(f, PageOptions { root_dir: Some(root.clone()), ..Default::default() }) {
            Ok(mut p) => {
                let mut errors = p.errors();
                for t in [0.0, 400.0, 1250.0] {
                    if let Err(e) = p.seek(t) {
                        errors.push(format!("seek {t}: {e}"));
                        break;
                    }
                }
                errors.extend(p.errors().into_iter().skip(errors.len()));
                report.push((rel, errors));
            }
            Err(e) => report.push((rel, vec![e.to_string()])),
        }
    }
    // Pages that must fail: a negative fixture, one that renders html into an svg image (the lens), a missing module, a bare
    // `three` import, or one that measures glyph boxes (BasicHost lays nothing out).
    let expected_to_fail = ["invariant-script-bad", "invariant-throw-bad", "lens-html-changing", "lens.html", "lens-grain", "split-kerning"];
    let mut unexpected = Vec::new();
    for (f, errors) in &report {
        let allowed = expected_to_fail.iter().any(|n| f.contains(n));
        if errors.iter().any(|e| e.contains("no ANGLE build")) {
            eprintln!("SKIP {f}: no ANGLE build on this machine");
            continue;
        }
        eprintln!("{} {}", if errors.is_empty() { "OK  " } else { "FAIL" }, f);
        if errors.is_empty() == allowed {
            unexpected.push(format!("{f}: {:?}", errors.first()));
        }
    }
    assert!(unexpected.is_empty(), "{unexpected:#?}");
}

#[test]
fn bench_film_runs_and_seeks_deterministically() {
    let root = repo();
    let page = root.join("films/bench-kinetic-type-mwkobjk4/page.html");
    if !page.is_file() {
        return;
    }
    let options = || PageOptions { root_dir: Some(root.clone()), ..Default::default() };
    let times = [0.0, 600.0, 1800.0, 600.0, 4000.0];
    let first = samples(&page, &times, options());
    let second = samples(&page, &times, options());
    for (i, (a, b)) in first.iter().zip(&second).enumerate() {
        let diff: Vec<_> = a.iter().zip(b).filter(|(x, y)| x != y).take(3).collect();
        assert!(a.len() == b.len() && diff.is_empty(), "t index {i}: len {} vs {}, first diffs {diff:?}", a.len(), b.len());
    }
    assert_eq!(first[1], first[3]);
    assert!(first.iter().map(Vec::len).sum::<usize>() > 0, "the film animates nothing");
}

#[test]
fn canvas_2d_draws_and_reads_back() {
    let mut p = open(
        "canvas",
        r#"<body><canvas id="c" width="40" height="20"></canvas><script>
        const c = document.getElementById('c'), g = c.getContext('2d');
        window.__pageSeek = (t) => {
          g.fillStyle = '#ff0000'; g.fillRect(0, 0, 10, 10);
          const lg = g.createLinearGradient(0, 0, 40, 0); lg.addColorStop(0, '#000'); lg.addColorStop(1, '#fff');
          g.fillStyle = lg; g.fillRect(0, 10, 40, 10);
        };
        </script></body>"#,
    );
    p.seek(0.0).unwrap();
    assert_eq!(value(&mut p, "Array.from(document.getElementById('c').getContext('2d').getImageData(2, 2, 1, 1).data)"), "[255,0,0,255]");
    let v: Vec<u8> = ve_json(&value(&mut p, "Array.from(document.getElementById('c').getContext('2d').getImageData(38, 15, 1, 1).data)"));
    assert!(v[0] > 230 && v[3] == 255, "{v:?}");
    assert_eq!(value(&mut p, "document.getElementById('c').width"), "40");
    assert_eq!(value(&mut p, "document.getElementById('c').getContext('2d').measureText('x').width >= 0"), "true");
    assert!(value(&mut p, "document.getElementById('c').toDataURL()").starts_with("\"data:image/png;base64,"));
    let drawn = p.with_state(|s| s.canvases.len());
    assert_eq!(drawn, 1);
}

const PIXEL: &str = "const px = (c, x) => [...c.getContext('2d').getImageData(x, 0, 1, 1).data.slice(0, 3)].join();
    const fill = (c, colour) => { const g = c.getContext('2d'); g.fillStyle = colour; g.fillRect(0, 0, c.width, c.height); };
    const make = (w) => Object.assign(document.createElement('canvas'), { width: w, height: 1 });";

#[test]
fn a_canvas_drawn_elsewhere_keeps_the_pixels_it_had_then() {
    for (name, copy) in [
        ("draw_image", "(tile, g, x) => g.drawImage(tile, x, 0)"),
        ("pattern", "(tile, g, x) => { const p = g.createPattern(tile, 'repeat'); later.push(() => { g.fillStyle = p; g.fillRect(x, 0, 2, 1); }); }"),
        ("bitmap", "async (tile, g, x) => { const b = await createImageBitmap(tile); later.push(() => g.drawImage(b, x, 0)); }"),
    ] {
        let mut p = open(
            &format!("stamp_{name}"),
            &format!(
                "<body><script>{PIXEL}
                window.run = async () => {{
                  const later = [], sheet = make(4), tile = make(2), copy = {copy};
                  fill(tile, 'red'); await copy(tile, sheet.getContext('2d'), 0);
                  fill(tile, 'blue'); await copy(tile, sheet.getContext('2d'), 2);
                  fill(tile, 'white');
                  for (const f of later) f();
                  return px(sheet, 0) + ' ' + px(sheet, 2);
                }};</script></body>"
            ),
        );
        assert_eq!(value(&mut p, "run()"), "\"255,0,0 0,0,255\"", "{name}");
    }
}

#[test]
fn a_canvas_wiped_by_its_size_is_new_at_each_seek() {
    let mut p = open(
        "canvas_resize_wipe",
        &format!(
            "<body><canvas id=c width=4 height=1></canvas><script>{PIXEL}
            const c = document.getElementById('c');
            window.__pageSeek = (t) => {{ c.width = 4; fill(c, t < 1 ? 'red' : 'blue'); }};</script></body>"
        ),
    );
    let mut at = |t: f64| {
        p.seek(t).unwrap();
        p.with_state(|s| s.canvases.iter().map(|(id, c)| (*id, c.version)).collect::<Vec<_>>())
    };
    assert_ne!(at(0.0), at(2000.0), "a reader of the pixels sees that they changed");
}

fn ve_json(text: &str) -> Vec<u8> {
    text.trim_matches(['[', ']']).split(',').map(|n| n.trim().parse().unwrap()).collect()
}

#[test]
fn video_element_reports_the_stream_and_follows_current_time() {
    let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/pages/video/clip.mp4");
    let page = temp_page("video", &[("page.html", r#"<body><video id="v" src="clip.mp4" muted></video><video id="m" src="missing.mp4"></video></body>"#)]);
    std::fs::copy(clip, page.with_file_name("clip.mp4")).unwrap();
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    let json = value(
        &mut p,
        r#"(async () => {
          const v = document.getElementById('v');
          const seeked = new Promise((r) => v.addEventListener('seeked', () => r(true), { once: true }));
          v.currentTime = 1.5;
          const during = v.seeking;
          await seeked;
          const frames = await new Promise((r) => v.requestVideoFrameCallback((_, meta) => r(meta.width)));
          const at = v.currentTime;
          const after = v.seeking;
          v.currentTime = 99;
          return { w: v.videoWidth, h: v.videoHeight, d: Math.round(v.duration * 10), ready: v.readyState, during, after, at, clamped: Math.round(v.currentTime * 10), frames,
            err: document.getElementById('m').error !== null, mReady: document.getElementById('m').readyState, paused: v.paused };
        })()"#,
    );
    assert_eq!(
        json,
        r#"{"w":320,"h":180,"d":20,"ready":4,"during":true,"after":false,"at":1.5,"clamped":20,"frames":320,"err":true,"mReady":0,"paused":true}"#
    );
}

#[test]
fn xml_serializer_writes_xml_as_chrome_does() {
    let mut p = open(
        "xmlser",
        r#"<body><div id="a" title='a "q" & <b>'>x &lt; y<br><img src="i.png"><svg viewBox="0 0 2 2"><rect width="1"/><foreignObject><p>in</p></foreignObject></svg><!--c--></div></body>"#,
    );
    let out = value(&mut p, "new XMLSerializer().serializeToString(document.getElementById('a'))");
    assert_eq!(
        out,
        r#""<div xmlns=\"http://www.w3.org/1999/xhtml\" id=\"a\" title=\"a &quot;q&quot; &amp; &lt;b&gt;\">x &lt; y<br /><img src=\"i.png\" /><svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 2 2\"><rect width=\"1\"/><foreignObject><p xmlns=\"http://www.w3.org/1999/xhtml\">in</p></foreignObject></svg><!--c--></div>""#
    );
}

#[test]
fn file_reader_reads_blobs_and_fetched_files_byte_for_byte() {
    let page = temp_page(
        "filereader",
        &[
            ("f.woff2", "wOF2\u{1}"),
            (
                "page.html",
                r#"<body><script type="module">
                const read = (blob, how) => new Promise((resolve, reject) => {
                  const r = new FileReader(); const seen = [];
                  r.addEventListener('loadstart', () => seen.push(r.readyState));
                  r.onload = () => resolve([r.result, seen, r.readyState]); r.onerror = reject; r[how](blob);
                });
                const font = await (await fetch('f.woff2')).blob();
                const bin = new Blob([new Uint8Array([0, 255, 128]), 'é'], { type: 'App/X' });
                const buf = (await read(bin, 'readAsArrayBuffer'))[0];
                window.out = [await read(font, 'readAsDataURL'), (await read(bin, 'readAsDataURL'))[0], bin.size, [...new Uint8Array(buf)],
                  (await read(new Blob(['hé']), 'readAsText'))[0], await bin.slice(1, 2).arrayBuffer().then((b) => new Uint8Array(b)[0])];
                </script></body>"#,
            ),
        ],
    );
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.out"), r#"[["data:font/woff2;base64,d09GMgE=",[1],2],"data:app/x;base64,AP+Aw6k=",5,[0,255,128,195,169],"hé",255]"#);
}

#[test]
fn style_sheets_are_readable_and_computed_style_indexes() {
    let page = temp_page(
        "cssom",
        &[
            ("css/site.css", "@font-face { font-family: 'Site Sans'; src: url(../f.woff2) format('woff2'); font-weight: 300 700 } .x { color: red }"),
            (
                "page.html",
                r#"<head><link rel="stylesheet" href="css/site.css"><link rel="stylesheet" href="missing.css"><style>@media (min-width: 1px) { p { margin: 0 } }</style></head>
                <body><p id="p">t</p><script>
                const [link, inline] = document.styleSheets;
                const face = link.cssRules[0];
                const cs = getComputedStyle(document.getElementById('p'));
                let names = 0; for (let i = 0; i < cs.length; i++) if (cs[i] === cs.item(i) && cs[i]) names++;
                let refused = ''; try { link.insertRule('a{}'); } catch (e) { refused = e.name; }
                window.out = [document.styleSheets.length, link.href.endsWith('/css/site.css'), inline.href, face.type === CSSRule.FONT_FACE_RULE,
                  face.style.getPropertyValue('font-family'), face.style.getPropertyValue('font-weight'), link.cssRules[1].selectorText,
                  link.cssRules[1].style.color, inline.cssRules[0].cssRules[0].selectorText, document.querySelector('style').sheet === null,
                  names === cs.length && names > 50, getComputedStyle(document.getElementById('p'), '::before').content, refused];
                </script></body>"#,
            ),
        ],
    );
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.out"), r#"[2,true,null,true,"Site Sans","300 700",".x","red","p",false,true,"none","NotSupportedError"]"#);
}

#[test]
fn an_iframe_has_a_document_of_its_own() {
    let page = temp_page(
        "iframe",
        &[
            ("inner.html", "<p id=x>from a file</p>"),
            (
                "page.html",
                r#"<body><p class=k>outer</p><script type="module">
        const f = document.createElement('iframe');
        const before = f.contentDocument;
        document.body.appendChild(f);
        const d = f.contentDocument;
        const el = d.createElementNS('http://www.w3.org/1999/xhtml', 'p');
        d.body.appendChild(el);
        const s = document.createElement('iframe'); s.srcdoc = '<style>p{color:red}</style><p id=a>in srcdoc</p>'; document.body.appendChild(s);
        const u = document.createElement('iframe'); u.src = 'inner.html'; document.body.appendChild(u);
        const bad = document.createElement('iframe'); bad.srcdoc = '<script>1<\/script>'; document.body.appendChild(bad);
        let refused = ''; try { bad.contentDocument; } catch (e) { refused = e.name + ': ' + e.message; }
        window.out = [before, d === document, d.documentElement.tagName, el.ownerDocument === d, el.isConnected, d.defaultView.document === d, f.contentWindow === d.defaultView,
          d.querySelectorAll('p').length, document.querySelectorAll('p').length, s.contentDocument.getElementById('a').textContent, u.contentDocument.getElementById('x').textContent,
          document.getElementById('a'), d.documentElement.matches(':root'), refused];
        </script></body>"#,
            ),
        ],
    );
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert_eq!(
        value(&mut p, "window.out"),
        r#"[null,false,"HTML",true,true,true,true,1,1,"in srcdoc","from a file",null,true,"NotSupportedError: scripts in an <iframe> document are not run by vawe-engine yet"]"#
    );
}

#[test]
fn a_css_font_face_reads_loaded_after_ready_only_when_text_uses_it() {
    let page = temp_page(
        "font-status",
        &[(
            "page.html",
            r#"<style>@font-face{font-family:Used;src:url(f.ttf)} @font-face{font-family:Idle;src:url(f.ttf)} p{font-family:"Used",serif}</style><body><p>hi</p><script type="module">
            const before = [...document.fonts].map((f) => f.status);
            await document.fonts.ready;
            window.out = [before, [...document.fonts].map((f) => f.family + ' ' + f.status)];
            </script></body>"#,
        )],
    );
    std::fs::write(page.with_file_name("f.ttf"), b"font bytes").unwrap();
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert_eq!(value(&mut p, "window.out"), r#"[["unloaded","unloaded"],["Used loaded","Idle unloaded"]]"#);
}

#[test]
fn fonts_check_is_true_for_a_face_the_text_uses_without_ready() {
    let page = temp_page(
        "font-check",
        &[(
            "page.html",
            r#"<style>@font-face{font-family:Used;src:url(f.ttf)} @font-face{font-family:Idle;src:url(f.ttf)} p{font-family:"Used",serif}</style><body><p>hi</p><script>
            window.out = ['700 18px Used', '18px Idle', '18px sans-serif'].map((f) => document.fonts.check(f));
            </script></body>"#,
        )],
    );
    std::fs::write(page.with_file_name("f.ttf"), b"font bytes").unwrap();
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert_eq!(value(&mut p, "window.out"), "[true,false,true]");
}

#[test]
fn attribute_names_keep_their_case_on_svg_elements_only() {
    let mut p = open(
        "attr-case",
        r#"<body><p id=p></p><svg id=s viewBox="0 0 1 1"><filter><feGaussianBlur id=b stdDeviation="0 0"/></filter></svg><script type="module">
    const [p, s, b] = ['p', 's', 'b'].map((i) => document.getElementById(i));
    p.setAttribute('dataFoo', '1'); s.setAttribute('viewBox', '0 0 9 9'); b.setAttribute('stdDeviation', '3 0');
    const made = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); made.setAttribute('viewBox', '0 0 2 2');
    window.out = [p.getAttribute('DATAFOO'), s.getAttribute('viewBox'), s.getAttribute('viewbox'), b.attributes.length, b.outerHTML, made.outerHTML];
    s.removeAttribute('viewBox'); window.out.push(s.hasAttribute('viewBox'));
    </script></body>"#,
    );
    assert_eq!(
        value(&mut p, "window.out"),
        r#"["1","0 0 9 9",null,2,"<feGaussianBlur id=\"b\" stdDeviation=\"3 0\"></feGaussianBlur>","<svg viewBox=\"0 0 2 2\"></svg>",false]"#
    );
}

#[test]
fn text_and_comment_nodes_have_before_after_and_replace_with() {
    let mut p = open(
        "child-node",
        r#"<body><p id=p>b</p><script type="module">
    const t = document.getElementById('p').firstChild;
    t.before('a'); t.after(document.createElement('i')); t.replaceWith('B');
    window.out = document.getElementById('p').innerHTML;
    </script></body>"#,
    );
    assert_eq!(value(&mut p, "window.out"), r#""aB<i></i>""#);
}

#[test]
fn a_pseudo_element_is_read_through_computed_style_and_is_not_in_the_dom() {
    let page = temp_page(
        "pseudo",
        &[(
            "page.html",
            r#"<style>p::before { content: "a" attr(id); color: rgb(1, 2, 3) }</style><body><p id="p">t</p><script>
            const p = document.getElementById('p');
            const made = document.body.appendChild(document.createElement('p'));
            made.id = 'q';
            const read = (el, pseudo) => getComputedStyle(el, pseudo).content;
            window.out = [read(p, '::before'), getComputedStyle(p, ':before').color, read(made, '::before'), read(p, '::after'),
              p.childNodes.length, p.textContent, p.firstChild.nodeType, document.querySelectorAll('p *').length];
            </script></body>"#,
        )],
    );
    let mut p = JsPage::open(&page, PageOptions::default()).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.out"), r#"["\"a\" \"p\"","rgb(1, 2, 3)","\"a\" \"q\"","none",1,"t",3,0]"#);
}

#[test]
fn template_content_is_a_fragment_that_scripts_clone_and_move() {
    let mut p = open(
        "template",
        r#"<body><div id="screen"></div><template id="tpl"><p class="a">one</p><p>two</p></template><script>
          const tpl = document.getElementById('tpl');
          const screen = document.getElementById('screen');
          const hidden = document.querySelector('p') === null && tpl.children.length === 0;
          screen.appendChild(tpl.content.cloneNode(true));
          screen.appendChild(document.importNode(tpl.content, true));
          const copied = [screen.children.length, tpl.content.children.length];
          const deep = tpl.cloneNode(true).content.querySelector('.a').textContent;
          const made = document.createElement('template');
          made.innerHTML = '<b>new</b>';
          screen.replaceChildren(made.content);
          const moved = [screen.innerHTML, made.content.childNodes.length, made.childNodes.length];
          const f = document.createDocumentFragment();
          f.append('x', document.createElement('i'));
          f.replaceChildren('y', document.createElement('u'));
          screen.prepend(f);
          window.out = [hidden, copied, deep, moved, screen.innerHTML, tpl.content.nodeType, tpl.innerHTML];
        </script></body>"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(value(&mut p, "window.out"), r#"[true,[4,2],"one",["<b>new</b>",0,0],"y<u></u><b>new</b>",11,"<p class=\"a\">one</p><p>two</p>"]"#);
}

#[test]
fn html_set_inside_an_svg_element_makes_svg_elements() {
    let mut p = open(
        "svg-inner-html",
        r#"<body><svg><g id="g"></g></svg><div id="d"></div>
        <script>
          const g = document.getElementById('g');
          g.innerHTML = '<path d="M0 0H1"/><circle r="2"/>';
          g.insertAdjacentHTML('beforeend', '<linearGradient/>');
          g.firstChild.insertAdjacentHTML('afterend', '<rect/>');
          document.getElementById('d').innerHTML = '<p></p><svg><path/></svg>';
          const svg = (e) => e.namespaceURI.endsWith('svg') ? 1 : 0;
          window.out = { tags: [...g.children].map((e) => e.localName + svg(e)).join(' '),
            html: [...document.querySelectorAll('#d *')].map((e) => e.localName + svg(e)).join(' ') };
        </script></body>"#,
    );
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let out: serde_json::Value = serde_json::from_str(&value(&mut p, "window.out")).unwrap();
    assert_eq!(out["tags"], "path1 rect1 circle1 linearGradient1");
    assert_eq!(out["html"], "p0 svg1 path1");
}
