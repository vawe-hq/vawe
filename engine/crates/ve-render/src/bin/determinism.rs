//! `determinism <page.html> [step_ms]`: frames rendered in order by one renderer must equal the same frames rendered cold, one renderer each.

use std::path::Path;

use ve_render::{FrameSource, PageRenderer};

fn hash(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf29ce484222325, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: determinism <page.html> [step_ms]");
        std::process::exit(2);
    }
    let page = Path::new(&args[1]);
    let step: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(250.0);
    let size = (960, 540);
    let times: Vec<f64> = (0..).map(|i| i as f64 * step).take_while(|t| *t < 6000.0).collect();
    let mut seq = PageRenderer::open(page, size)?;
    let in_order: Vec<u64> = times.iter().map(|t| seq.frame_at(*t).map(|f| hash(&f.data))).collect::<Result<_, _>>()?;
    let mut bad = 0;
    for (t, h) in times.iter().zip(&in_order) {
        let cold = hash(&PageRenderer::open(page, size)?.frame_at(*t)?.data);
        if cold != *h {
            bad += 1;
            println!("t={t} ms differs: in order {h:016x}, cold {cold:016x}");
        }
    }
    println!("{} of {} frames differ", bad, times.len());
    if bad > 0 {
        std::process::exit(1);
    }
    Ok(())
}
