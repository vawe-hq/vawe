//! `still <page.html> <out.png> [WxH]`: one frame at t=0, with the stage timings on stderr.

use std::path::Path;

use ve_render::{FrameSource, PageRenderer};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: still <page.html> <out.png> [WIDTHxHEIGHT]");
        std::process::exit(2);
    }
    let size = args.get(3).and_then(|s| s.split_once('x')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1920, 1080));
    if let Err(e) = run(Path::new(&args[1]), Path::new(&args[2]), size) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(page: &Path, out: &Path, size: (u32, u32)) -> Result<(), Box<dyn std::error::Error>> {
    let mut r = PageRenderer::open(page, size)?;
    for f in &r.missing_fonts {
        eprintln!("warn: font not found: {f}");
    }
    let t_ms = std::env::var("T_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let frame = r.frame_at(t_ms)?;
    ve_encode::write_png(&frame, out)?;
    for e in r.page_errors() {
        eprintln!("page error: {e}");
    }
    let t = r.timings;
    eprintln!(
        "js {:.1} ms, style {:.1} ms, layout {:.1} ms, paint {:.1} ms, gpu {:.1} ms",
        t.js.as_secs_f64() * 1e3,
        t.style.as_secs_f64() * 1e3,
        t.layout.as_secs_f64() * 1e3,
        t.paint.as_secs_f64() * 1e3,
        t.gpu.as_secs_f64() * 1e3
    );
    Ok(())
}
