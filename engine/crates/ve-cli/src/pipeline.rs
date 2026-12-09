use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use ve_encode::{Frame, FrameSink, ReorderBuffer};

use crate::blur::frame_with_blur;
use crate::exit::CliError;
use crate::render::Renderer;

/// Fixed slice length of `SLICE_FRAMES` in render-page.mjs: slice borders never depend on the worker count.
pub const SLICE_FRAMES: u64 = 60;
pub const MAX_WORKERS: usize = 4;
const WORKER_BYTES: u64 = 600 << 20;
const BUFFER_BYTES: u64 = 512 << 20;

#[derive(Clone, Debug)]
pub struct RenderPlan {
    pub fps: f64,
    pub first_frame: u64,
    pub frames: u64,
    pub size: (u32, u32),
    pub blur: u32,
    pub workers: usize,
}

impl RenderPlan {
    pub fn t_ms(&self, index: u64) -> f64 {
        (self.first_frame + index) as f64 * 1000.0 / self.fps
    }
}

pub fn slices(frames: u64) -> Vec<Range<u64>> {
    (0..frames.div_ceil(SLICE_FRAMES)).map(|k| k * SLICE_FRAMES..((k + 1) * SLICE_FRAMES).min(frames)).collect()
}

/// Two cores per worker, one worker per `WORKER_BYTES` of free memory, never above `MAX_WORKERS` or the slice count.
pub fn worker_count(cores: usize, free_bytes: u64, frames: u64) -> usize {
    let by_memory = (free_bytes / WORKER_BYTES) as usize;
    (cores / 2).min(by_memory).min(MAX_WORKERS).min(slices(frames).len()).max(1)
}

pub fn free_memory_bytes() -> Option<u64> {
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        let kb = meminfo.lines().find_map(|l| l.strip_prefix("MemAvailable:"))?.trim().trim_end_matches("kB").trim().parse::<u64>().ok()?;
        return Some(kb * 1024);
    }
    let out = std::process::Command::new("vm_stat").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let page = text.split("page size of ").nth(1)?.split_whitespace().next()?.parse::<u64>().ok()?;
    let pages = |label: &str| text.lines().find(|l| l.starts_with(label)).and_then(|l| l.split(':').nth(1)).and_then(|v| v.trim().trim_end_matches('.').parse::<u64>().ok());
    Some((pages("Pages free")? + pages("Pages inactive")? + pages("Pages purgeable").unwrap_or(0)) * page)
}

pub fn auto_workers(frames: u64) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    worker_count(cores, free_memory_bytes().unwrap_or(WORKER_BYTES), frames)
}

pub type RendererFactory<'a> = dyn Fn() -> Result<Box<dyn Renderer>, CliError> + Sync + 'a;

struct Shared {
    next_slice: AtomicU64,
    written: AtomicU64,
    abort: AtomicBool,
    max_ahead: u64,
}

fn run_worker(plan: &RenderPlan, slices: &[Range<u64>], factory: &RendererFactory, shared: &Shared, tx: &mpsc::Sender<Result<(u64, Frame), CliError>>) -> Result<(), CliError> {
    let mut renderer = factory()?;
    loop {
        let k = shared.next_slice.fetch_add(1, Ordering::SeqCst) as usize;
        let Some(slice) = slices.get(k) else { return Ok(()) };
        for index in slice.clone() {
            while index >= shared.written.load(Ordering::SeqCst) + shared.max_ahead {
                if shared.abort.load(Ordering::SeqCst) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            if shared.abort.load(Ordering::SeqCst) {
                return Ok(());
            }
            let frame = frame_with_blur(renderer.as_mut(), plan.t_ms(index), plan.fps, plan.blur)?;
            if tx.send(Ok((index, frame))).is_err() {
                return Ok(());
            }
        }
    }
}

/// Renders every frame of the plan on `plan.workers` threads and writes them to `sink` in frame order, whatever the worker count.
/// Each worker builds one renderer on its own thread (a V8 isolate cannot move between threads).
pub fn render_frames(plan: &RenderPlan, factory: &RendererFactory, sink: &mut dyn FrameSink) -> Result<u64, CliError> {
    let slices = slices(plan.frames);
    let frame_bytes = plan.size.0 as u64 * plan.size.1 as u64 * 4;
    let workers = plan.workers.clamp(1, MAX_WORKERS);
    let max_ahead = (BUFFER_BYTES / frame_bytes.max(1)).clamp(SLICE_FRAMES, workers as u64 * SLICE_FRAMES);
    let shared = Shared { next_slice: AtomicU64::new(0), written: AtomicU64::new(0), abort: AtomicBool::new(false), max_ahead };
    let (tx, rx) = mpsc::channel();
    let mut failure: Option<CliError> = None;
    let mut buffer = ReorderBuffer::new();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let (tx, slices, shared) = (tx.clone(), &slices, &shared);
            scope.spawn(move || {
                if let Err(e) = run_worker(plan, slices, factory, shared, &tx) {
                    shared.abort.store(true, Ordering::SeqCst);
                    let _ = tx.send(Err(e));
                }
            });
        }
        drop(tx);
        for message in rx {
            let step = message.and_then(|(index, frame)| {
                for ready in buffer.push(index, frame) {
                    sink.write_frame(&ready)?;
                }
                shared.written.store(buffer.next_index(), Ordering::SeqCst);
                Ok(())
            });
            if let Err(e) = step {
                shared.abort.store(true, Ordering::SeqCst);
                failure.get_or_insert(e);
            }
        }
    });
    if let Some(e) = failure {
        return Err(e);
    }
    sink.finish()?;
    Ok(buffer.next_index())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeRenderer;
    use ve_encode::MemorySink;

    fn plan(frames: u64, workers: usize, blur: u32) -> RenderPlan {
        RenderPlan { fps: 30.0, first_frame: 3, frames, size: (64, 36), blur, workers }
    }

    fn fake_factory() -> Result<Box<dyn Renderer>, CliError> {
        Ok(Box::new(FakeRenderer::new((64, 36))))
    }

    fn render(p: &RenderPlan) -> Vec<Frame> {
        let mut sink = MemorySink::default();
        assert_eq!(render_frames(p, &fake_factory, &mut sink).unwrap(), p.frames);
        sink.frames
    }

    #[test]
    fn slices_are_fixed_and_cover_every_frame() {
        assert_eq!(slices(0), Vec::<Range<u64>>::new());
        assert_eq!(slices(60), vec![0..60]);
        assert_eq!(slices(61), vec![0..60, 60..61]);
        assert_eq!(slices(150), vec![0..60, 60..120, 120..150]);
    }

    #[test]
    fn worker_count_follows_cores_memory_and_slices() {
        let gb = 1u64 << 30;
        assert_eq!(worker_count(16, 64 * gb, 6000), 4);
        assert_eq!(worker_count(4, 64 * gb, 6000), 2);
        assert_eq!(worker_count(16, gb, 6000), 1);
        assert_eq!(worker_count(16, 64 * gb, 61), 2);
        assert_eq!(worker_count(1, 0, 0), 1);
    }

    #[test]
    fn frames_are_identical_for_one_and_three_workers() {
        for blur in [1, 8] {
            let one = render(&plan(200, 1, blur));
            let three = render(&plan(200, 3, blur));
            assert_eq!(one, three, "blur {blur}");
        }
    }

    #[test]
    fn frame_i_is_the_frame_at_its_own_time() {
        let p = plan(130, 3, 1);
        let frames = render(&p);
        let mut fake = FakeRenderer::new((64, 36));
        for i in [0u64, 59, 60, 61, 129] {
            assert_eq!(frames[i as usize], fake.frame_at(p.t_ms(i)).unwrap(), "frame {i}");
        }
    }

    #[test]
    fn a_failing_renderer_stops_the_render_with_its_error() {
        struct Failing;
        impl Renderer for Failing {
            fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
                if t_ms > 1000.0 { Err(CliError::new(crate::exit::ExitCode::Engine, "boom", "none")) } else { Ok(Frame::solid(2, 2, [0; 4])) }
            }
        }
        let factory = || -> Result<Box<dyn Renderer>, CliError> { Ok(Box::new(Failing)) };
        let mut sink = MemorySink::default();
        let p = RenderPlan { size: (2, 2), ..plan(300, 3, 1) };
        let err = render_frames(&p, &factory, &mut sink).unwrap_err();
        assert_eq!(err.error, "boom");
    }
}
