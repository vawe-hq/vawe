use std::collections::{BTreeSet, VecDeque};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant};

use ve_encode::{Frame, FrameSink, ReorderBuffer};

use crate::blur::subframe_times;
use crate::exit::{CliError, ExitCode};
use crate::render::Renderer;
use crate::tools::timings::{ENCODE, StageTotals};

/// Slice borders never depend on the worker count.
pub const SLICE_FRAMES: u64 = 15;
pub const MAX_WORKERS: usize = 4;
/// Two workers keep one GPU busy unless the page needs much CPU: one builds a frame while the other's is drawn.
const GPU_WORKERS: usize = 2;
/// The most a worker held at 1080p over the templates, GPU memory and its waiting frames included.
const WORKER_BYTES: u64 = 1 << 30;
const BUFFER_BYTES: u64 = 512 << 20;

#[derive(Clone, Debug)]
pub struct RenderPlan {
    pub fps: f64,
    pub first_frame: u64,
    pub frames: u64,
    pub size: (u32, u32),
    pub blur: u32,
    pub workers: usize,
    /// Workers past `GPU_WORKERS` start only when the first slice shows that they would not just wait for the GPU.
    pub grow: bool,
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
    let pages = |label: &str| {
        text.lines().find(|l| l.starts_with(label)).and_then(|l| l.split(':').nth(1)).and_then(|v| v.trim().trim_end_matches('.').parse::<u64>().ok())
    };
    Some((pages("Pages free")? + pages("Pages inactive")? + pages("Pages purgeable").unwrap_or(0)) * page)
}

pub fn auto_workers(frames: u64) -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    worker_count(cores, free_memory_bytes().unwrap_or(WORKER_BYTES), frames)
}

/// How many workers keep one GPU busy, from the times of one worker that ran beside `running - 1` others. They share the GPU, so each
/// waits about `running` times as long as one alone would.
fn useful_workers(running: usize, (cpu_ms, gpu_ms): (f64, f64)) -> usize {
    let gpu_alone = (gpu_ms / running as f64).max(f64::EPSILON);
    (1.0 + cpu_ms / gpu_alone).round() as usize
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into())
}

pub type RendererFactory<'a> = dyn Fn() -> Result<Box<dyn Renderer>, CliError> + Sync + 'a;

struct Shared {
    next_slice: AtomicU64,
    written: AtomicU64,
    abort: AtomicBool,
    /// The workers this render uses; empty until worker 0 knows.
    crew: OnceLock<usize>,
    /// Frames that fit `BUFFER_BYTES`.
    buffer_frames: u64,
    gate: Mutex<()>,
    moved: Condvar,
    stages: Mutex<StageTotals>,
    warnings: Mutex<BTreeSet<String>>,
}

impl Shared {
    fn stop(&self) {
        self.abort.store(true, Ordering::SeqCst);
        let _g = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }

    fn hire(&self, crew: usize) {
        if self.crew.set(crew).is_ok() {
            let _g = self.gate.lock().unwrap_or_else(|e| e.into_inner());
            self.moved.notify_all();
        }
    }

    /// Blocks until the crew is known; whether `worker` is in it.
    fn is_hired(&self, worker: usize) -> bool {
        let mut g = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if self.abort.load(Ordering::SeqCst) {
                return false;
            }
            if let Some(crew) = self.crew.get() {
                return worker < *crew;
            }
            g = self.moved.wait_timeout(g, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }

    /// Frames a worker may run past the writer: a slice per worker and one more, so that uneven slices do not stall anyone.
    fn max_ahead(&self) -> u64 {
        let slices = self.crew.get().map_or(GPU_WORKERS, |n| *n) as u64 + 1;
        (slices * SLICE_FRAMES).min(self.buffer_frames)
    }

    fn advance(&self, written: u64) {
        self.written.store(written, Ordering::SeqCst);
        let _g = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        self.moved.notify_all();
    }

    /// Blocks while `index` is too far ahead of the writer; false when the render was aborted.
    fn wait_turn(&self, index: u64) -> bool {
        let mut g = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        while index >= self.written.load(Ordering::SeqCst) + self.max_ahead() {
            if self.abort.load(Ordering::SeqCst) {
                return false;
            }
            g = self.moved.wait_timeout(g, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
        }
        !self.abort.load(Ordering::SeqCst)
    }
}

/// Sends a frame the renderer handed back under the index it was submitted with; false when the writer is gone.
fn hand_back(
    frame: Frame,
    waiting: &mut VecDeque<(u64, usize)>,
    r: &dyn Renderer,
    stages: &mut StageTotals,
    tx: &mpsc::Sender<Result<(u64, Frame), CliError>>,
) -> bool {
    let (index, subframes) = waiting.pop_front().expect("a returned frame was submitted");
    stages.add_subframes(&r.timings(), subframes as u64);
    stages.count_frame();
    tx.send(Ok((index, frame))).is_ok()
}

fn run_worker(
    worker: usize,
    plan: &RenderPlan,
    slices: &[Range<u64>],
    factory: &RendererFactory,
    shared: &Shared,
    tx: &mpsc::Sender<Result<(u64, Frame), CliError>>,
) -> Result<(), CliError> {
    if worker >= GPU_WORKERS && !shared.is_hired(worker) {
        return Ok(());
    }
    let mut renderer = factory()?;
    if worker == 0 && !renderer.on_gpu() {
        shared.hire(plan.workers);
    }
    let mut stages = StageTotals::default();
    let run = (|| loop {
        let k = shared.next_slice.fetch_add(1, Ordering::SeqCst) as usize;
        let Some(slice) = slices.get(k) else { return Ok(()) };
        // (frame index, subframes) of each submitted frame not yet handed back, oldest first.
        let mut waiting = VecDeque::new();
        for index in slice.clone() {
            if !shared.wait_turn(index) {
                return Ok(());
            }
            let times = subframe_times(renderer.as_mut(), plan.t_ms(index), plan.fps, plan.blur, &mut stages)?;
            waiting.push_back((index, times.len()));
            if let Some(frame) = renderer.submit(&times)?
                && !hand_back(frame, &mut waiting, renderer.as_ref(), &mut stages, tx)
            {
                return Ok(());
            }
        }
        while let Some(frame) = renderer.flush()? {
            if !hand_back(frame, &mut waiting, renderer.as_ref(), &mut stages, tx) {
                return Ok(());
            }
        }
        if worker == 0 && shared.crew.get().is_none() {
            shared.hire(useful_workers(GPU_WORKERS.min(plan.workers), stages.cpu_and_gpu()));
        }
    })();
    shared.stages.lock().unwrap_or_else(|e| e.into_inner()).merge(&stages);
    shared.warnings.lock().unwrap_or_else(|e| e.into_inner()).extend(renderer.warnings());
    run
}

#[derive(Debug)]
pub struct Rendered {
    pub frames: u64,
    /// Summed over workers: the mean per frame is the time one worker spends on one frame.
    pub stages: StageTotals,
    /// What the workers were warned about, each once.
    pub warnings: BTreeSet<String>,
}

/// Renders every frame of the plan on `plan.workers` threads and writes them to `sink` in frame order, whatever the worker count.
/// Each worker builds one renderer on its own thread (a V8 isolate cannot move between threads).
pub fn render_frames(plan: &RenderPlan, factory: &RendererFactory, sink: &mut dyn FrameSink) -> Result<Rendered, CliError> {
    let slices = slices(plan.frames);
    let frame_bytes = plan.size.0 as u64 * plan.size.1 as u64 * 4;
    let workers = plan.workers.clamp(1, MAX_WORKERS);
    let shared = Shared {
        next_slice: AtomicU64::new(0),
        written: AtomicU64::new(0),
        abort: AtomicBool::new(false),
        crew: if plan.grow { OnceLock::new() } else { OnceLock::from(workers) },
        buffer_frames: (BUFFER_BYTES / frame_bytes.max(1)).max(SLICE_FRAMES),
        gate: Mutex::new(()),
        moved: Condvar::new(),
        stages: Mutex::new(StageTotals::default()),
        warnings: Mutex::new(BTreeSet::new()),
    };
    let (tx, rx) = mpsc::channel();
    let mut failure: Option<CliError> = None;
    let mut buffer = ReorderBuffer::new();
    let mut encode = Duration::ZERO;
    std::thread::scope(|scope| {
        for worker in 0..workers {
            let (tx, slices, shared) = (tx.clone(), &slices, &shared);
            scope.spawn(move || {
                let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_worker(worker, plan, slices, factory, shared, &tx)));
                let failed = match run {
                    Ok(Ok(())) => None,
                    Ok(Err(e)) => Some(e),
                    Err(p) => Some(CliError::new(
                        ExitCode::Engine,
                        format!("a render worker panicked: {}", panic_text(p.as_ref())),
                        "run again; if it repeats, report it with the page",
                    )),
                };
                if let Some(e) = failed {
                    shared.stop();
                    let _ = tx.send(Err(e));
                }
            });
        }
        drop(tx);
        for message in rx {
            let step = message.and_then(|(index, frame)| {
                for ready in buffer.push(index, frame) {
                    let start = Instant::now();
                    sink.write_frame(&ready)?;
                    encode += start.elapsed();
                }
                shared.advance(buffer.next_index());
                Ok(())
            });
            if let Err(e) = step {
                shared.stop();
                failure.get_or_insert(e);
            }
        }
    });
    if let Some(e) = failure {
        sink.abort();
        return Err(e);
    }
    if buffer.next_index() != plan.frames {
        sink.abort();
        return Err(CliError::new(
            ExitCode::Engine,
            format!("only {} of {} frames were rendered", buffer.next_index(), plan.frames),
            "run again; if it repeats, report it with the page",
        ));
    }
    let start = Instant::now();
    sink.finish()?;
    let mut stages = shared.stages.into_inner().unwrap_or_else(|e| e.into_inner());
    stages.add_stage(ENCODE, encode + start.elapsed());
    let warnings = shared.warnings.into_inner().unwrap_or_else(|e| e.into_inner());
    Ok(Rendered { frames: buffer.next_index(), stages, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeRenderer;
    use ve_encode::MemorySink;

    fn plan(frames: u64, workers: usize, blur: u32) -> RenderPlan {
        RenderPlan { fps: 30.0, first_frame: 3, frames, size: (64, 36), blur, workers, grow: false }
    }

    fn fake_factory() -> Result<Box<dyn Renderer>, CliError> {
        Ok(Box::new(FakeRenderer::new((64, 36))))
    }

    fn render(p: &RenderPlan) -> Vec<Frame> {
        let mut sink = MemorySink::default();
        assert_eq!(render_frames(p, &fake_factory, &mut sink).unwrap().frames, p.frames);
        sink.frames
    }

    #[test]
    fn slices_are_fixed_and_cover_every_frame() {
        assert_eq!(slices(0), Vec::<Range<u64>>::new());
        assert_eq!(slices(15), vec![0..15]);
        assert_eq!(slices(16), vec![0..15, 15..16]);
        assert_eq!(slices(40), vec![0..15, 15..30, 30..40]);
    }

    #[test]
    fn worker_count_follows_cores_memory_and_slices() {
        let gb = 1u64 << 30;
        assert_eq!(worker_count(16, 64 * gb, 6000), 4);
        assert_eq!(worker_count(4, 64 * gb, 6000), 2);
        assert_eq!(worker_count(16, 3 * gb, 6000), 3);
        assert_eq!(worker_count(16, gb, 6000), 1);
        assert_eq!(worker_count(16, 64 * gb, 16), 2);
        assert_eq!(worker_count(1, 0, 0), 1);
    }

    #[test]
    fn workers_that_only_wait_for_the_gpu_are_not_useful() {
        assert_eq!(useful_workers(4, (42.0, 305.0)), 2);
        assert_eq!(useful_workers(4, (1.0, 300.0)), 1);
        assert_eq!(useful_workers(2, (15.0, 10.0)), 4);
        assert_eq!(useful_workers(3, (0.0, 0.0)), 1);
    }

    /// A page that takes `cpu` and `gpu` ms per frame.
    struct OnGpu(FakeRenderer, u64, u64);
    impl Renderer for OnGpu {
        fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
            self.0.frame_at(t_ms)
        }
        fn on_gpu(&self) -> bool {
            true
        }
        fn timings(&self) -> ve_render::Timings {
            ve_render::Timings { style: Duration::from_millis(self.1), gpu: Duration::from_millis(self.2), ..Default::default() }
        }
    }

    #[test]
    fn more_workers_start_only_when_the_page_keeps_the_cpu_busy_and_the_frames_stay_the_same() {
        let whole = render(&plan(300, 1, 1));
        for (cpu, gpu, most) in [(1, 30, 2), (30, 4, 4)] {
            let built = AtomicU64::new(0);
            let factory = || -> Result<Box<dyn Renderer>, CliError> {
                built.fetch_add(1, Ordering::SeqCst);
                Ok(Box::new(OnGpu(FakeRenderer::new((64, 36)), cpu, gpu)))
            };
            let mut sink = MemorySink::default();
            render_frames(&RenderPlan { grow: true, ..plan(300, 4, 1) }, &factory, &mut sink).unwrap();
            assert_eq!(built.load(Ordering::SeqCst), most, "{cpu} ms of CPU, {gpu} ms of GPU");
            assert_eq!(sink.frames, whole);
        }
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

    #[test]
    fn a_panicking_worker_fails_the_render_and_never_hangs() {
        struct Panics;
        impl Renderer for Panics {
            fn frame_at(&mut self, t_ms: f64) -> Result<Frame, CliError> {
                if t_ms > 1000.0 {
                    panic!("kaboom");
                }
                Ok(Frame::solid(2, 2, [0; 4]))
            }
        }
        let factory = || -> Result<Box<dyn Renderer>, CliError> { Ok(Box::new(Panics)) };
        let mut sink = MemorySink::default();
        let p = RenderPlan { size: (2, 2), ..plan(600, 3, 1) };
        let err = render_frames(&p, &factory, &mut sink).unwrap_err();
        assert!(err.error.contains("kaboom"), "{}", err.error);
    }

    #[test]
    fn the_sink_is_aborted_on_failure() {
        #[derive(Default)]
        struct Spy {
            aborted: bool,
        }
        impl FrameSink for Spy {
            fn write_frame(&mut self, _: &Frame) -> Result<(), ve_encode::EncodeError> {
                Ok(())
            }
            fn finish(&mut self) -> Result<ve_encode::EncodeSummary, ve_encode::EncodeError> {
                Ok(Default::default())
            }
            fn abort(&mut self) {
                self.aborted = true;
            }
        }
        let factory = || -> Result<Box<dyn Renderer>, CliError> { Err(CliError::new(ExitCode::Engine, "no renderer", "none")) };
        let mut sink = Spy::default();
        assert!(render_frames(&plan(10, 1, 1), &factory, &mut sink).is_err());
        assert!(sink.aborted);
    }
}
