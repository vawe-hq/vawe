use std::path::PathBuf;
use std::time::{Duration, Instant};
use ve_js::{JsPage, Limits, PageOptions};

/// `<tmp>/<name>/secret.txt` holds the secret; `<tmp>/<name>/site/` is the page folder.
fn site(name: &str, html: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let top = std::env::temp_dir().join(format!("ve-js-sec-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    std::fs::create_dir_all(top.join("site")).unwrap();
    std::fs::write(top.join("secret.txt"), "TOP-SECRET-CONTENT").unwrap();
    std::fs::write(top.join("site/page.html"), html).unwrap();
    for (f, t) in files {
        std::fs::write(top.join("site").join(f), t).unwrap();
    }
    (top.clone(), top.join("site/page.html"))
}

fn open(page: &std::path::Path, limits: Limits) -> JsPage {
    JsPage::open(page, PageOptions { limits, ..Default::default() }).unwrap()
}

fn quick() -> Limits {
    Limits { script_timeout: Duration::from_millis(300), seek_timeout: Duration::from_millis(300), heap_bytes: 128 << 20 }
}

#[test]
fn deno_is_not_visible_to_page_js() {
    let (_t, page) = site("deno", "<body><script>window.d = typeof Deno; window.g = typeof globalThis.Deno;</script></body>", &[]);
    let mut p = open(&page, Limits::default());
    assert_eq!(p.eval_json("[window.d, window.g]").unwrap(), r#"["undefined","undefined"]"#);
}

#[test]
fn file_ops_refuse_paths_outside_the_page_folder() {
    let (top, page) = site("ops", "<body></body>", &[("ok.txt", "fine")]);
    let mut p = open(&page, Limits::default());
    let abs = top.join("secret.txt").display().to_string();
    let probe = |url: &str| {
        format!(
            "(() => {{ try {{ return [__ve.ops.op_ve_read_file({url:?}).length, __ve.ops.op_ve_file_exists({url:?})]; }} catch (e) {{ return ['error', String(e), __ve.ops.op_ve_file_exists({url:?})]; }} }})()"
        )
    };
    assert_eq!(p.eval_json(&probe("ok.txt")).unwrap(), "[4,true]");
    for url in ["../secret.txt", "file:///etc/passwd", &abs, &format!("file://{abs}"), "/../secret.txt"] {
        let out = p.eval_json(&probe(url)).unwrap();
        assert!(out.starts_with(r#"["error""#) && out.ends_with("false]"), "{url}: {out}");
        assert!(!out.contains("TOP-SECRET") && !out.contains(&abs), "{url}: {out}");
    }
}

#[test]
fn script_src_and_module_import_cannot_leave_the_folder() {
    let html = r#"<body><script src="../secret.txt"></script><script type="module" src="file:///etc/hosts"></script>
        <script type="module">import '../secret.txt';</script></body>"#;
    let (_t, page) = site("loader", html, &[]);
    let mut p = open(&page, Limits::default());
    let errors = p.errors().join("\n");
    assert!(errors.contains("outside the page folder"), "{errors}");
    assert!(!errors.contains("TOP-SECRET"), "{errors}");
    assert!(!errors.contains("/etc/hosts") || !errors.contains("localhost"), "{errors}");
}

#[test]
fn a_page_outside_the_root_loads_core_by_relative_path_as_one_module() {
    let html = r#"<body><script type="module">
        import { count } from '../../core/counter.js';
        import { own } from './kit/own.js';
        import { count as again } from '/core/counter.js';
        window.seen = [count(), again(), own];
    </script></body>"#;
    let (top, page) = site("overlay", html, &[]);
    let dir = page.parent().unwrap();
    std::fs::create_dir_all(dir.join("kit")).unwrap();
    std::fs::write(dir.join("kit/own.js"), "import { count } from '../../../core/counter.js'; export const own = count();").unwrap();
    let root = top.join("package");
    std::fs::create_dir_all(root.join("core")).unwrap();
    std::fs::write(root.join("core/counter.js"), "let n = 0; export const count = () => ++n;").unwrap();
    let mut p = JsPage::open(&page, PageOptions { root_dir: Some(root), ..Default::default() }).unwrap();
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    assert_eq!(p.eval_json("window.seen").unwrap(), "[2,3,1]");
}

#[test]
fn linked_stylesheet_outside_the_folder_is_not_read() {
    let html = r#"<head><link rel="stylesheet" href="../secret.txt"></head><body><div id="a"></div></body>"#;
    let (_t, page) = site("css", html, &[]);
    let mut p = open(&page, Limits::default());
    assert!(p.errors().is_empty(), "{:?}", p.errors());
}

#[test]
fn endless_script_stops_with_a_clear_error() {
    let (_t, page) = site("loop", "<body><script>for (;;) {}</script><script>window.after = 1;</script></body>", &[]);
    let start = Instant::now();
    let mut p = open(&page, quick());
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(p.errors().iter().any(|e| e.contains("ran longer than")), "{:?}", p.errors());
    assert_eq!(p.eval_json("window.after").unwrap(), "1");
}

#[test]
fn endless_module_stops_with_a_clear_error() {
    let (_t, page) = site("modloop", "<body><script type=\"module\">while (true) {}</script></body>", &[]);
    let mut p = open(&page, quick());
    assert!(p.errors().iter().any(|e| e.contains("ran longer than")), "{:?}", p.errors());
}

#[test]
fn endless_seek_is_an_error_and_the_page_stays_usable() {
    let (_t, page) = site("seek", "<body><script>window.__pageSeek = () => { for (;;) {} };</script></body>", &[]);
    let mut p = open(&page, quick());
    let err = p.seek(100.0).unwrap_err().to_string();
    assert!(err.contains("ran longer than"), "{err}");
    assert_eq!(p.eval_json("1 + 1").unwrap(), "2");
}

#[test]
fn heap_bomb_is_an_error_not_a_crash() {
    let html = "<body><script>const keep = []; for (;;) keep.push(new Array(1e6).fill(1.5));</script></body>";
    let (_t, page) = site("heap", html, &[]);
    let limits = Limits { script_timeout: Duration::from_secs(30), seek_timeout: Duration::from_secs(30), heap_bytes: 64 << 20 };
    let mut p = open(&page, limits);
    assert!(p.errors().iter().any(|e| e.contains("heap limit")), "{:?}", p.errors());
}

#[test]
fn file_ops_read_the_root_and_the_page_folder_and_nothing_else() {
    let (top, page) = site("root-and-page", "<body></body>", &[("clip.txt", "page")]);
    let root = top.join("root");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("core.txt"), "root!").unwrap();
    let mut p = JsPage::open(&page, PageOptions { root_dir: Some(root), ..Default::default() }).unwrap();
    let mut len =
        |url: &str| p.eval_json(&format!("(() => {{ try {{ return __ve.ops.op_ve_read_file({url:?}).length; }} catch (e) {{ return -1; }} }})()")).unwrap();
    assert_eq!(len("clip.txt"), "4", "the page's own folder");
    assert_eq!(len("/core.txt"), "5", "the root");
    assert_eq!(len("../secret.txt"), "-1");
    let url = |p: &std::path::Path| format!("file://{}", p.canonicalize().unwrap().display()).replace(' ', "%20");
    assert_eq!(len(&url(&page.with_file_name("clip.txt"))), "4", "a file: url of the page folder, as new URL(x, location.href) makes");
    assert_eq!(len(&url(&top.join("secret.txt"))), "-1", "a file: url outside the root and the page folder");
}
