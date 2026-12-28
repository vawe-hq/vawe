//! In-RAM reference parity scoring (`parity`) and coordinate-descent parameter tuning (`tune`).
//! Decodes the reference MP4 once into RAM, then renders candidate `page.html` frames directly via
//! `FrameRenderer` with zero MP4 encoding or disk PNG round-trips.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use regex::Regex;
use ve_encode::{Frame, PixelFormat};

use crate::exit::{CliError, ExitCode};
use crate::metrics::ssim;
use crate::render::{FrameRenderer, PageSource};
use crate::tools::motion::MotionAnalyzer;

pub struct RefBank {
    pub frames: Vec<Frame>,
    pub curve: Vec<f64>,
    pub flow_curve: Vec<f64>,
    pub fps: f64,
    pub start_s: f64,
    pub size: (u32, u32),
}

pub struct ParityReport {
    pub ssim_mean: f64,
    pub motion_corr: f64,
    pub color_score: f64,
    pub composite: f64,
    pub worst_ssim: Vec<(f64, f64)>,
    pub worst_motion: Vec<(usize, f64)>,
}

#[derive(Clone, Debug)]
pub struct ParamBound {
    pub key: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

/// Parses `--param key=min:max:step` into a `ParamBound`.
pub fn parse_bound(spec: &str) -> Result<ParamBound, CliError> {
    let (key, rest) = spec
        .split_once('=')
        .ok_or_else(|| CliError::new(ExitCode::Usage, format!("invalid --param {spec:?}"), "use --param key=min:max:step (e.g. t5=5.0:5.8:0.15)"))?;
    let parts: Vec<&str> = rest.split(':').collect();
    if parts.len() != 3 {
        return Err(CliError::new(ExitCode::Usage, format!("invalid bounds {rest:?}"), "use min:max:step"));
    }
    let parse = |s: &str| s.parse::<f64>().map_err(|_| CliError::new(ExitCode::Usage, format!("not a number: {s:?}"), "use numbers in min:max:step"));
    let (min, max, step) = (parse(parts[0])?, parse(parts[1])?, parse(parts[2])?);
    if !(max > min && step > 0.0) {
        return Err(CliError::new(ExitCode::Usage, format!("bad range in {spec:?}"), "require max > min and step > 0"));
    }
    Ok(ParamBound { key: key.trim().to_string(), min, max, step })
}

/// Decodes `ref_video` (optionally sliced to `from..to` seconds) in one single `ffmpeg` pipe into raw RGBA `Frame`s in RAM.
pub fn decode_ref_bank(ref_video: &Path, size: (u32, u32), fps: f64, from: Option<f64>, to: Option<f64>) -> Result<RefBank, CliError> {
    let (w, h) = size;
    let start_s = from.unwrap_or(0.0).max(0.0);
    let mut args = vec!["-v".to_string(), "error".to_string()];
    if start_s > 0.0 {
        args.push("-ss".to_string());
        args.push(format!("{start_s:.3}"));
    }
    if let Some(end_s) = to
        && end_s > start_s
    {
        args.push("-t".to_string());
        args.push(format!("{:.3}", end_s - start_s));
    }
    args.extend([
        "-i".to_string(),
        ref_video.to_string_lossy().into_owned(),
        "-an".to_string(),
        "-vf".to_string(),
        format!("fps={fps},scale={w}:{h}"),
        "-f".to_string(),
        "rawvideo".to_string(),
        "-pix_fmt".to_string(),
        "rgba".to_string(),
        "-".to_string(),
    ]);
    let out = Command::new("ffmpeg").args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).output().map_err(|e| CliError::io(ref_video, &e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(CliError::new(
            ExitCode::Io,
            format!("ffmpeg decode failed: {}", err.trim()),
            "check that ffmpeg is installed and the reference mp4 is readable",
        ));
    }
    let frame_bytes = (w as usize) * (h as usize) * 4;
    if frame_bytes == 0 || out.stdout.len() < frame_bytes {
        return Err(CliError::new(ExitCode::Io, "reference video produced 0 frames", "check the reference mp4"));
    }
    let frames: Vec<Frame> =
        out.stdout.chunks_exact(frame_bytes).map(|c| Frame { width: w, height: h, format: PixelFormat::Rgba8, data: c.to_vec() }).collect();
    let curve = motion_curve(&frames);
    let flow_curve = optical_flow_curve(&frames, fps);
    Ok(RefBank { frames, curve, flow_curve, fps, start_s, size })
}

/// Texture-independent directional optical-flow speed curve via 2-level pyramidal `MotionAnalyzer`.
pub fn optical_flow_curve(frames: &[Frame], fps: f64) -> Vec<f64> {
    if frames.is_empty() {
        return Vec::new();
    }
    let w = frames[0].width.max(1) as f64;
    let mut analyzer = MotionAnalyzer::new(fps, 0);
    for f in frames {
        analyzer.push(f);
    }
    analyzer
        .frames
        .iter()
        .map(|fm| {
            let pan = fm.camera.tx.hypot(fm.camera.ty) / w;
            let zoom = fm.camera.scale.abs();
            let obj = fm.groups.iter().map(|g| g.speed * g.area / w).sum::<f64>();
            pan + zoom * 0.8 + obj + fm.moving_share * 0.5
        })
        .collect()
}

/// Mean absolute luma difference between consecutive frames in [0, 1].
pub fn motion_curve(frames: &[Frame]) -> Vec<f64> {
    if frames.len() < 2 {
        return vec![0.0; frames.len()];
    }
    let mut curve = Vec::with_capacity(frames.len());
    curve.push(0.0);
    for pair in frames.windows(2) {
        let (a, b) = (&pair[0].data, &pair[1].data);
        let mut sum = 0.0f64;
        let mut count = 0u64;
        for (pa, pb) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).step_by(2) {
            let la = 0.299 * pa[0] as f64 + 0.587 * pa[1] as f64 + 0.114 * pa[2] as f64;
            let lb = 0.299 * pb[0] as f64 + 0.587 * pb[1] as f64 + 0.114 * pb[2] as f64;
            sum += (la - lb).abs();
            count += 1;
        }
        curve.push(if count > 0 { sum / (count as f64 * 255.0) } else { 0.0 });
    }
    curve
}

/// Clamped Pearson correlation in [0, 1] between two velocity curves.
pub fn pearson_corr(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 0.0;
    }
    let ma = a[..n].iter().sum::<f64>() / n as f64;
    let mb = b[..n].iter().sum::<f64>() / n as f64;
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (xa, xb) = (a[i] - ma, b[i] - mb);
        num += xa * xb;
        da += xa * xa;
        db += xb * xb;
    }
    let den = (da * db).sqrt();
    if den > 1e-9 { (num / den).clamp(0.0, 1.0) } else { 0.0 }
}

/// Mean RGB & luma similarity in [0, 1] between two frames.
pub fn color_similarity(a: &Frame, b: &Frame) -> f64 {
    let mean_rgb = |f: &Frame| -> [f64; 3] {
        let (mut r, mut g, mut bl, mut n) = (0.0, 0.0, 0.0, 0u64);
        for p in f.data.as_chunks::<4>().0.iter().step_by(4) {
            r += p[0] as f64;
            g += p[1] as f64;
            bl += p[2] as f64;
            n += 1;
        }
        let d = (n.max(1) as f64) * 255.0;
        [r / d, g / d, bl / d]
    };
    let (ca, cb) = (mean_rgb(a), mean_rgb(b));
    let dist = ((ca[0] - cb[0]).powi(2) + (ca[1] - cb[1]).powi(2) + (ca[2] - cb[2]).powi(2)).sqrt();
    (1.0 - dist * 1.8).clamp(0.0, 1.0)
}

/// Evaluates `page` in RAM against `bank` in parallel across up to 4 worker threads (zero MP4 encode / disk I/O).
pub fn evaluate_in_ram(page: &PageSource, bank: &RefBank, ssim_stride: usize) -> Result<ParityReport, CliError> {
    let n = bank.frames.len();
    let workers = std::thread::available_parallelism().map_or(1, |c| (c.get() / 2).clamp(1, 4)).min(n.max(1));
    let chunk_size = n.div_ceil(workers);
    let results: Vec<Result<Vec<Frame>, CliError>> = std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(workers);
        for w in 0..workers {
            let lo = w * chunk_size;
            let hi = (lo + chunk_size).min(n);
            if lo >= hi {
                continue;
            }
            handles.push(s.spawn(move || -> Result<Vec<Frame>, CliError> {
                let mut renderer = FrameRenderer::new(page, bank.size)?;
                let mut part = Vec::with_capacity(hi - lo);
                for i in lo..hi {
                    part.push(renderer.frame_at((bank.start_s + (i as f64) / bank.fps) * 1000.0)?);
                }
                Ok(part)
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(CliError::new(ExitCode::Io, "worker panicked", "re-run parity")))).collect()
    });
    let mut ours = Vec::with_capacity(n);
    for r in results {
        ours.extend(r?);
    }
    let ours_curve = motion_curve(&ours);
    let ours_flow = optical_flow_curve(&ours, bank.fps);
    let luma_corr = pearson_corr(&ours_curve, &bank.curve);
    let flow_corr = pearson_corr(&ours_flow, &bank.flow_curve);
    let motion_corr = 0.65 * flow_corr + 0.35 * luma_corr;

    let stride = ssim_stride.max(1);
    let mut ssims = Vec::new();
    let mut colors = Vec::new();
    for i in (0..n).step_by(stride) {
        let s = ssim(&ours[i], &bank.frames[i]).unwrap_or(0.0);
        let c = color_similarity(&ours[i], &bank.frames[i]);
        ssims.push((bank.start_s + i as f64 / bank.fps, s));
        colors.push(c);
    }
    let ssim_mean = if ssims.is_empty() { 0.0 } else { ssims.iter().map(|x| x.1).sum::<f64>() / ssims.len() as f64 };
    let color_score = if colors.is_empty() { 0.0 } else { colors.iter().sum::<f64>() / colors.len() as f64 };
    let composite = (0.42 * ssim_mean + 0.42 * motion_corr + 0.16 * color_score) * 100.0;

    let mut worst_ssim = ssims;
    worst_ssim.sort_by(|a, b| a.1.total_cmp(&b.1));
    worst_ssim.truncate(3);

    // Per-second L1 motion error on normalized velocity curves.
    let max_o = ours_curve.iter().copied().fold(0.0f64, f64::max).max(1e-6);
    let max_r = bank.curve.iter().copied().fold(0.0f64, f64::max).max(1e-6);
    let secs = (n as f64 / bank.fps).ceil() as usize;
    let mut worst_motion = Vec::new();
    for sec in 0..secs {
        let lo = (sec as f64 * bank.fps) as usize;
        let hi = (((sec + 1) as f64 * bank.fps) as usize).min(n);
        if hi <= lo {
            continue;
        }
        let err = (lo..hi).map(|i| (ours_curve[i] / max_o - bank.curve[i] / max_r).abs()).sum::<f64>() / (hi - lo) as f64;
        worst_motion.push((sec, err));
    }
    worst_motion.sort_by(|a, b| b.1.total_cmp(&a.1));
    worst_motion.truncate(3);

    Ok(ParityReport { ssim_mean, motion_corr, color_score, composite, worst_ssim, worst_motion })
}

pub fn read_params(html: &str) -> Option<BTreeMap<String, f64>> {
    let block = Regex::new(r"const\s+PARAMS\s*=\s*\{([^}]+)\}").ok()?.captures(html)?;
    let pair_re = Regex::new(r"([A-Za-z0-9_]+)\s*:\s*(-?\d+(?:\.\d+)?)").ok()?;
    let mut map = BTreeMap::new();
    for cap in pair_re.captures_iter(&block[1]) {
        if let Ok(v) = cap[2].parse::<f64>() {
            map.insert(cap[1].to_string(), v);
        }
    }
    (!map.is_empty()).then_some(map)
}

pub fn write_params(html: &str, params: &BTreeMap<String, f64>) -> String {
    let Ok(block_re) = Regex::new(r"(const\s+PARAMS\s*=\s*\{)([^}]+)(\})") else { return html.to_string() };
    block_re
        .replace(html, |caps: &regex::Captures| {
            let mut body = caps[2].to_string();
            for (k, v) in params {
                if let Ok(re) = Regex::new(&format!(r"(\b{}\s*:\s*)-?\d+(?:\.\d+)?", regex::escape(k))) {
                    let formatted = format!("{v:.4}").trim_end_matches('0').trim_end_matches('.').to_string();
                    body = re.replace(&body, format!("${{1}}{formatted}")).into_owned();
                }
            }
            format!("{}{}{}", &caps[1], body, &caps[3])
        })
        .into_owned()
}

#[allow(clippy::too_many_arguments, reason = "one argument for each flag of the verb")]
pub fn run_parity(
    page_path: &Path,
    ref_video: &Path,
    size: (u32, u32),
    fps: f64,
    from: Option<f64>,
    to: Option<f64>,
    min_worst_ssim: Option<f64>,
    min_motion: Option<f64>,
    root: Option<&Path>,
) -> Result<(), CliError> {
    let t0 = Instant::now();
    let page = PageSource::load(page_path)?.with_fps(fps).with_root(root);
    let bank = decode_ref_bank(ref_video, size, fps, from, to)?;
    let stride = if bank.frames.len() <= 45 { 2 } else { (fps.round() as usize).max(1) };
    let rep = evaluate_in_ram(&page, &bank, stride)?;
    let ms = t0.elapsed().as_secs_f64();
    println!("✓ in-RAM parity ({} frames @ {} fps, {}x{}) in {:.2} s: {:.1}/100", bank.frames.len(), fps, size.0, size.1, ms, rep.composite);
    let ws: Vec<String> = rep.worst_ssim.iter().map(|(t, s)| format!("{t:.2}s ({s:.2})")).collect();
    let wm: Vec<String> = rep.worst_motion.iter().map(|(s, e)| format!("{}s (err {e:.2})", *s + bank.start_s as usize)).collect();
    println!("  1. Stills SSIM:    {:.3} · worst: {}", rep.ssim_mean, ws.join(", "));
    println!("  2. Motion Parity:  corr {:.3} · worst: {}", rep.motion_corr, wm.join(", "));
    println!("  3. Color/Lighting: {:.3}", rep.color_score);
    let mut failures = Vec::new();
    if let Some(floor) = min_worst_ssim
        && let Some((wt, ws_val)) = rep.worst_ssim.first().copied()
        && ws_val < floor
    {
        failures.push(format!("worst shot SSIM {:.3} at {:.2}s is below --min-worst-ssim {:.2}", ws_val, wt, floor));
    }
    if let Some(m_floor) = min_motion
        && rep.motion_corr < m_floor
    {
        failures.push(format!("motion parity {:.3} is below --min-motion {:.2}", rep.motion_corr, m_floor));
    }
    if !failures.is_empty() {
        return Err(CliError::new(
            ExitCode::Contract,
            format!("parity gate failed: {}", failures.join("; ")),
            "fix the worst timestamps above and re-run parity / tune until every shot clears the floor",
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments, reason = "one argument for each flag of the verb")]
pub fn run_tune(
    page_path: &Path,
    ref_video: &Path,
    bounds: &[ParamBound],
    rounds: usize,
    size: (u32, u32),
    fps: f64,
    from: Option<f64>,
    to: Option<f64>,
    root: Option<&Path>,
) -> Result<(), CliError> {
    let t0 = Instant::now();
    let html = std::fs::read_to_string(page_path).map_err(|e| CliError::io(page_path, &e))?;
    let mut best = read_params(&html).ok_or_else(|| {
        CliError::new(ExitCode::Contract, "no `const PARAMS = { ... }` block found in page", "add `const PARAMS = { ... };` with numeric literals to tune")
    })?;
    let base_dir = page_path.parent().map(Path::to_path_buf).unwrap_or_default();
    let bank = decode_ref_bank(ref_video, size, fps, from, to)?;
    let stride = if bank.frames.len() <= 45 { 2 } else { (fps.round() as usize).max(1) };

    let eval = |params: &BTreeMap<String, f64>| -> Result<f64, CliError> {
        let mut p = PageSource::from_html(&write_params(&html, params), &base_dir).with_fps(fps).with_root(root);
        p.path = page_path.to_path_buf();
        let rep = evaluate_in_ram(&p, &bank, stride)?;
        Ok(1.0 - (0.45 * rep.ssim_mean + 0.55 * rep.motion_corr))
    };

    let mut best_loss = eval(&best)?;
    let start_loss = best_loss;
    let mut steps: BTreeMap<String, f64> = bounds.iter().map(|b| (b.key.clone(), b.step)).collect();
    let mut improvements = 0usize;

    for r in 1..=rounds.max(1) {
        let mut any = false;
        for b in bounds {
            let Some(&cur) = best.get(&b.key) else { continue };
            let step = steps[&b.key];
            let mut key_imp = false;
            for dir in [-1.0, 1.0] {
                let cand_val = (cur + dir * step).clamp(b.min, b.max);
                if (cand_val - cur).abs() < 1e-6 {
                    continue;
                }
                let mut cand = best.clone();
                cand.insert(b.key.clone(), cand_val);
                let loss = eval(&cand)?;
                if loss < best_loss - 1e-4 {
                    best = cand;
                    best_loss = loss;
                    any = true;
                    key_imp = true;
                    improvements += 1;
                    break;
                }
            }
            if !key_imp {
                steps.insert(b.key.clone(), step * 0.5);
            }
        }
        if !any && r > 1 {
            break;
        }
    }

    std::fs::write(page_path, write_params(&html, &best)).map_err(|e| CliError::io(page_path, &e))?;
    println!(
        "✓ in-RAM tune ({} param(s), {} improvement(s)) in {:.2} s: loss {:.4} -> {:.4}",
        bounds.len(),
        improvements,
        t0.elapsed().as_secs_f64(),
        start_loss,
        best_loss
    );
    let summary: Vec<String> = best.iter().map(|(k, v)| format!("{k}={v:.3}")).collect();
    println!("  params: {}", summary.join(", "));
    Ok(())
}

/// Runs pure-Rust 2-level pyramidal optical-flow camera & group tracking on any reference MP4.
pub fn run_track(ref_video: &Path, size: (u32, u32), fps: f64, out: &Path) -> Result<(), CliError> {
    let t0 = Instant::now();
    let bank = decode_ref_bank(ref_video, size, fps, None, None)?;
    let mut analyzer = MotionAnalyzer::new(fps, 0);
    for f in &bank.frames {
        analyzer.push(f);
    }
    if let Some(parent) = out.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| CliError::io(parent, &e))?;
    }
    std::fs::write(out, analyzer.to_json()).map_err(|e| CliError::io(out, &e))?;
    let max_pan = analyzer.frames.iter().map(|f| f.camera.tx.hypot(f.camera.ty)).fold(0.0f64, f64::max);
    let max_zoom = analyzer.frames.iter().map(|f| f.camera.scale.abs()).fold(0.0f64, f64::max);
    println!("✓ camera track ({} frames @ {} fps, {}x{}) in {:.2} s -> {}", bank.frames.len(), fps, size.0, size.1, t0.elapsed().as_secs_f64(), out.display());
    println!("  peak camera pan: {:.1} px/s · peak zoom rate: {:.2}/s", max_pan, max_zoom);
    Ok(())
}

#[derive(Clone, Debug)]
pub struct DetectedBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub area: f64,
    pub hex: String,
}

/// Extracts dominant foreground element bounding boxes `[x, y, w, h]` (normalized 0..1) + mean hex color
/// via border-background differencing and 4-connected component labeling. Pure.
pub fn extract_frame_boxes(frame: &Frame, max_boxes: usize) -> Vec<DetectedBox> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w < 8 || h < 8 {
        return Vec::new();
    }
    let px = frame.data.as_chunks::<4>().0;
    // Estimate background color from the 4 screen borders.
    let (mut br, mut bg, mut bb, mut bn) = (0u64, 0u64, 0u64, 0u64);
    for x in 0..w {
        for y in [0, h - 1] {
            let p = px[y * w + x];
            br += p[0] as u64;
            bg += p[1] as u64;
            bb += p[2] as u64;
            bn += 1;
        }
    }
    for y in 1..h - 1 {
        for x in [0, w - 1] {
            let p = px[y * w + x];
            br += p[0] as u64;
            bg += p[1] as u64;
            bb += p[2] as u64;
            bn += 1;
        }
    }
    let (mr, mg, mb) = ((br / bn) as f64, (bg / bn) as f64, (bb / bn) as f64);
    let mut fg = vec![false; w * h];
    for i in 0..w * h {
        let p = px[i];
        let d = ((p[0] as f64 - mr).powi(2) + (p[1] as f64 - mg).powi(2) + (p[2] as f64 - mb).powi(2)).sqrt();
        if d > 48.0 {
            fg[i] = true;
        }
    }
    let mut seen = vec![false; w * h];
    let mut queue = Vec::new();
    let mut boxes = Vec::new();
    let total = (w * h) as f64;
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            if !fg[idx] || seen[idx] {
                continue;
            }
            seen[idx] = true;
            queue.clear();
            queue.push((x, y));
            let (mut x0, mut y0, mut x1, mut y1) = (x, y, x, y);
            let (mut sr, mut sg, mut sb, mut cnt) = (0u64, 0u64, 0u64, 0u64);
            let mut q = 0;
            while q < queue.len() {
                let (cx, cy) = queue[q];
                q += 1;
                let p = px[cy * w + cx];
                sr += p[0] as u64;
                sg += p[1] as u64;
                sb += p[2] as u64;
                cnt += 1;
                x0 = x0.min(cx);
                y0 = y0.min(cy);
                x1 = x1.max(cx);
                y1 = y1.max(cy);
                for (nx, ny) in [(cx.wrapping_sub(1), cy), (cx + 1, cy), (cx, cy.wrapping_sub(1)), (cx, cy + 1)] {
                    if nx < w && ny < h {
                        let ni = ny * w + nx;
                        if fg[ni] && !seen[ni] {
                            seen[ni] = true;
                            queue.push((nx, ny));
                        }
                    }
                }
            }
            let area = cnt as f64 / total;
            if (0.008..=0.92).contains(&area) {
                let hex = format!("#{:02x}{:02x}{:02x}", sr / cnt, sg / cnt, sb / cnt);
                boxes.push(DetectedBox {
                    x: x0 as f64 / w as f64,
                    y: y0 as f64 / h as f64,
                    w: (x1 - x0 + 1) as f64 / w as f64,
                    h: (y1 - y0 + 1) as f64 / h as f64,
                    area,
                    hex,
                });
            }
        }
    }
    boxes.sort_by(|a, b| b.area.total_cmp(&a.area));
    boxes.truncate(max_boxes);
    boxes
}

/// Extracts foreground layout bounding boxes at `--at s1,s2,...` from a reference video into JSON.
pub fn run_boxes(ref_video: &Path, times: &[f64], size: (u32, u32), out: &Path) -> Result<(), CliError> {
    let t0 = Instant::now();
    let (w, h) = size;
    let frame_bytes = (w as usize) * (h as usize) * 4;
    let mut json = String::from("{\n  \"shots\": [\n");
    for (idx, &t) in times.iter().enumerate() {
        let res = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-ss",
                &format!("{t:.3}"),
                "-i",
                &ref_video.to_string_lossy(),
                "-frames:v",
                "1",
                "-vf",
                &format!("scale={w}:{h}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| CliError::io(ref_video, &e))?;
        let boxes = if res.status.success() && res.stdout.len() >= frame_bytes {
            let f = Frame { width: w, height: h, format: PixelFormat::Rgba8, data: res.stdout[..frame_bytes].to_vec() };
            extract_frame_boxes(&f, 6)
        } else {
            Vec::new()
        };
        let bs: Vec<String> = boxes
            .iter()
            .map(|b| format!("{{\"x\":{:.3},\"y\":{:.3},\"w\":{:.3},\"h\":{:.3},\"area\":{:.3},\"hex\":\"{}\"}}", b.x, b.y, b.w, b.h, b.area, b.hex))
            .collect();
        json.push_str(&format!("    {{\"t\":{t:.2},\"boxes\":[{}]}}{}\n", bs.join(","), if idx + 1 < times.len() { "," } else { "" }));
    }
    json.push_str("  ]\n}\n");
    if let Some(parent) = out.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| CliError::io(parent, &e))?;
    }
    std::fs::write(out, &json).map_err(|e| CliError::io(out, &e))?;
    println!("✓ layout boxes ({} shot(s) @ {}x{}) in {:.2} s -> {}", times.len(), w, h, t0.elapsed().as_secs_f64(), out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pearson_and_motion_curve_work() {
        assert!((pearson_corr(&[0.0, 0.5, 1.0, 0.2], &[0.0, 0.5, 1.0, 0.2]) - 1.0).abs() < 1e-9);
        let a = Frame::solid(8, 8, [0, 0, 0, 255]);
        let b = Frame::solid(8, 8, [255, 255, 255, 255]);
        let c = motion_curve(&[a.clone(), b.clone(), b.clone()]);
        assert_eq!(c.len(), 3);
        assert!(c[1] > 0.99 && c[2] < 1e-6);
        assert!(color_similarity(&a, &a) > 0.999);
        assert!(color_similarity(&a, &b) < 0.01);
    }

    #[test]
    fn params_round_trip() {
        let html = "<script>const PARAMS = { t5: 5.42, zoom: 1.8 };</script>";
        let mut p = read_params(html).unwrap();
        assert_eq!(p["t5"], 5.42);
        p.insert("t5".into(), 5.25);
        let updated = write_params(html, &p);
        assert_eq!(read_params(&updated).unwrap()["t5"], 5.25);
    }
}
