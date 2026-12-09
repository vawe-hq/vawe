//! `determinism <page.html> [step_ms] [runs] [workers]`: hashes of frames at `step_ms` spacing must be equal
//! (1) between a renderer that renders in order and one renderer per frame,
//! (2) between `runs` repeats, and (3) between one worker and `workers` threads that each own a renderer.

use std::path::Path;

use ve_render::{FrameSource, PageRenderer};

const SIZE: (u32, u32) = (960, 540);

fn hash(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

fn render_set(page: &Path, times: &[f64], workers: usize) -> Result<Vec<u64>, String> {
    let mut out = vec![0u64; times.len()];
    std::thread::scope(|scope| -> Result<(), String> {
        let handles: Vec<_> = (0..workers)
            .map(|w| {
                scope.spawn(move || -> Result<Vec<(usize, u64)>, String> {
                    let mut r = PageRenderer::open(page, SIZE).map_err(|e| e.to_string())?;
                    let mut mine = Vec::new();
                    for (i, t) in times.iter().enumerate().filter(|(i, _)| (i / 4) % workers == w) {
                        mine.push((i, hash(&r.frame_at(*t).map_err(|e| e.to_string())?.data)));
                    }
                    Ok(mine)
                })
            })
            .collect();
        for h in handles {
            for (i, v) in h.join().map_err(|_| "worker panicked".to_string())?? {
                out[i] = v;
            }
        }
        Ok(())
    })?;
    Ok(out)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: determinism <page.html> [step_ms] [runs] [workers]");
        std::process::exit(2);
    }
    let page = Path::new(&args[1]);
    let step: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(250.0);
    let runs: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let workers: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
    let times: Vec<f64> = (0..).map(|i| i as f64 * step).take_while(|t| *t < 6000.0).collect();
    let e = |x: ve_render::RenderError| x.to_string();
    let mut bad = 0;

    let mut seq = PageRenderer::open(page, SIZE).map_err(e)?;
    let dump = std::env::var("VE_DUMP_DIR").ok();
    let mut in_order = Vec::new();
    for t in &times {
        let f = seq.frame_at(*t).map_err(e)?;
        let h = hash(&f.data);
        let cold_frame = PageRenderer::open(page, SIZE).map_err(e)?.frame_at(*t).map_err(e)?;
        if hash(&cold_frame.data) != h {
            bad += 1;
            println!("t={t} ms: in order {h:016x}, cold {:016x}", hash(&cold_frame.data));
            if let Some(dir) = &dump {
                ve_encode::write_png(&f, &Path::new(dir).join(format!("{t}-in-order.png"))).map_err(|x| x.to_string())?;
                ve_encode::write_png(&cold_frame, &Path::new(dir).join(format!("{t}-cold.png"))).map_err(|x| x.to_string())?;
            }
        }
        in_order.push(h);
    }
    println!("in order vs cold: {bad} of {} frames differ", times.len());

    for n_workers in [1, workers] {
        for run in 1..=runs {
            let again = render_set(page, &times, n_workers)?;
            let n = again.iter().zip(&in_order).filter(|(a, b)| a != b).count();
            bad += n;
            println!("run {run}, {n_workers} worker(s): {n} of {} frames differ from the first pass", times.len());
        }
    }
    if bad > 0 {
        std::process::exit(1);
    }
    println!("deterministic");
    Ok(())
}
