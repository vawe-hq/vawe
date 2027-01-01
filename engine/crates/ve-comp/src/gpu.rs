//! GPU compositor: vello renders a `ScenePlan` into a texture, css filters run as compute passes on filter layers,
//! and a resolve pass packs the result (or the running motion-blur sum) into a tight RGBA buffer that is read back once.

use crate::textures::{Held, Pictures, rgba_bytes, stale, write};
use crate::{CompError, Compositor, blur};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use ve_encode::{Frame, PixelFormat};
use ve_paint::DisplayList;
use ve_paint::reuse::same_scene;
use ve_paint::scene::{FilterOp, FilterPass, Pass, SceneBuilder, SvgOp, WarpPass, WarpSource};
use ve_style::ColorMatrix;
use vello::low_level::vello_encoding::{BumpAllocators, Encoding};
use vello::peniko::Color;
use vello::{AaConfig, AaSupport, RenderParams, Renderer, RendererOptions};
use wgpu::{BindGroup, BindGroupLayout, Buffer, ComputePipeline, Device, Queue, Texture, TextureFormat, TextureUsages, TextureView};

fn block_on<F: Future>(fut: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut fut = std::pin::pin!(fut);
    loop {
        match Pin::as_mut(&mut fut).poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::park(),
        }
    }
}

/// Area coverage sums the segments of a tile in the order that a GPU atomic hands them out, so the last bit of a pixel changes
/// from run to run. The MSAA mask only combines segments with bit operations, which do not depend on that order.
const AA: AaConfig = AaConfig::Msaa16;
const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const UNIFORM_STRIDE: u64 = 256;
const MAX_STAGES: u64 = 256;
/// The size of `P` in `filter.wgsl`.
const FILTER_UNIFORM: u64 = 112;

enum Stage {
    Blur(u8, u8, f32, u32),
    Box {
        src: u8,
        dst: u8,
        dir: u32,
        left: u32,
        right: u32,
    },
    Combine {
        src: u8,
        orig: u8,
        dst: u8,
        dx: f32,
        dy: f32,
        color: [f32; 4],
    },
    Unpremul(u8),
    Premul(u8, u8),
    Matrix {
        src: u8,
        dst: u8,
        m: ColorMatrix,
    },
    Mirror {
        src: u8,
        dst: u8,
        rect: [u32; 4],
    },
    /// An svg filter: the pixels of texture `src` go to the CPU, the result comes back in `dst`.
    Svg {
        src: u8,
        dst: u8,
        op: SvgOp,
    },
}

/// A blur of `sigma` as stages from `cur` into `d`, using `t` as the other scratch texture. Small sigma is one pass of
/// the direct kernel per axis, larger sigma is three box blurs per axis (the windows of `ve_comp::blur`).
fn blur_stages(stages: &mut Vec<Stage>, cur: u8, t: u8, d: u8, sigma: f32) {
    if sigma < blur::BOX_MIN_SIGMA {
        stages.push(Stage::Blur(cur, t, sigma, 0));
        stages.push(Stage::Blur(t, d, sigma, 1));
        return;
    }
    let path = [(cur, t), (t, d), (d, t), (t, d), (d, t), (t, d)];
    for (i, w) in blur::box_windows(sigma).iter().cycle().take(6).enumerate() {
        stages.push(Stage::Box { src: path[i].0, dst: path[i].1, dir: (i / 3) as u32, left: w.left, right: w.right });
    }
}

/// Pixels of a line one box blur invocation writes: at least the window, whose sum it starts from.
fn box_span(left: u32, right: u32) -> u32 {
    (left + right + 1).max(64)
}

/// The three textures filter stages write in turn, as large as the largest pass. A pass is done with them before the next one
/// starts, so all passes share them.
struct Scratch {
    tex: [Texture; 3],
    views: [TextureView; 3],
}

struct PassTextures {
    /// The result: `OUTPUT` in a stage.
    view: TextureView,
    image: vello::peniko::ImageData,
    held: Held,
    groups: HashMap<(u8, u8, u8), BindGroup>,
    /// The scene and stage uniforms the image texture holds the result of, and the frame that drew it.
    drawn: Option<(Encoding, Vec<u8>, u64)>,
}

/// The stage index of the texture that holds the result of a pass.
const OUTPUT: u8 = 3;

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Own,
    Picture(u64),
}

/// The textures of one warp output: the source it samples and the result vello draws.
struct WarpTextures {
    /// The pixels of a scene or a canvas. A picture is in `GpuCompositor::pictures`.
    src: Option<(Texture, TextureView)>,
    dst_view: TextureView,
    uniform: Buffer,
    bound: Option<(Source, BindGroup)>,
    image: vello::peniko::ImageData,
    /// The serial of the canvas in `src`.
    uploaded: Option<u64>,
    /// The scene in `src` when it came from a scene, and the frame that drew it.
    drawn_scene: Option<(Encoding, u64)>,
    /// The uniform of the last warp into the result texture.
    warped: Option<Vec<u8>>,
    held: Held,
}

/// Bytes of filter textures, and of warp textures, kept between frames.
const HELD_BUDGET: u64 = 64 << 20;

struct Pipes {
    warp_layout: BindGroupLayout,
    warp: ComputePipeline,
    filter_layout: BindGroupLayout,
    blur: ComputePipeline,
    box_blur: ComputePipeline,
    combine: ComputePipeline,
    unpremul: ComputePipeline,
    premul: ComputePipeline,
    matrix: ComputePipeline,
    mirror: ComputePipeline,
    resolve_layout: BindGroupLayout,
    accumulate: ComputePipeline,
    resolve_acc: ComputePipeline,
    resolve_tex: ComputePipeline,
}

struct Targets {
    width: u32,
    height: u32,
    _texture: Texture,
    view: TextureView,
    /// Four `u32` per pixel once a frame is blurred, one pixel before that.
    accum: Buffer,
    out: Buffer,
    /// Two, so one frame maps while the next renders.
    readback: [Buffer; 2],
    next_readback: usize,
    resolve_uniform: Buffer,
    resolve_group: BindGroup,
    accum_count: u32,
}

/// What one frame is drawn from, kept until its pixels are read: a frame vello had no room for is drawn again.
enum Drawing {
    Sharp(Rc<DisplayList>),
    Blurred(Vec<Rc<DisplayList>>),
}

type Mapped = std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>;

/// A frame whose resolve and copy are submitted; `collect` waits for its submission only, not for later ones.
struct InFlight {
    drawing: Drawing,
    buffer: Buffer,
    size: (u32, u32),
    submission: wgpu::SubmissionIndex,
    mapped: Mapped,
    /// One `BumpAllocators` per vello render of the frame.
    reports: Vec<(Buffer, Mapped)>,
}

fn map(buffer: &Buffer) -> Mapped {
    let (tx, mapped) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    mapped
}

/// The bytes of a buffer whose submission is done.
fn read<T>(buffer: &Buffer, mapped: &Mapped, take: impl FnOnce(&[u8]) -> T) -> Result<T, CompError> {
    let render = |e: &dyn std::fmt::Display| CompError::Render(e.to_string());
    mapped.recv().map_err(|e| render(&e))?.map_err(|e| render(&e))?;
    let taken = take(&buffer.slice(..).get_mapped_range().map_err(|e| render(&e))?);
    buffer.unmap();
    Ok(taken)
}

/// Each render of a frame can find the next stage short of room, and vello has five stages that allocate.
const MAX_REDRAWS: usize = 8;

/// Frames that may be in flight at once: one mapping while the next renders.
pub const MAX_IN_FLIGHT: usize = 2;

pub struct GpuCompositor {
    device: Device,
    queue: Queue,
    renderer: Renderer,
    pipes: Pipes,
    filter_uniform: Buffer,
    passes: HashMap<u64, PassTextures>,
    scratch: Option<Scratch>,
    warps: HashMap<u64, WarpTextures>,
    pictures: Pictures,
    /// Time svg filters took on the CPU since `take_filter_time`.
    filter_time: std::time::Duration,
    targets: Option<Targets>,
    builder: SceneBuilder,
    /// The frame each pass image was last drawn in; a pass that samples a newer one is drawn again.
    redrawn: HashMap<u64, u64>,
    frame: u64,
    /// The lists added since `begin_accumulation`.
    subframes: Vec<Rc<DisplayList>>,
    /// Frames submitted and not yet collected, oldest first.
    in_flight: std::collections::VecDeque<InFlight>,
    pub adapter_name: String,
    /// Time of the last `render_into`: scene and filters, then the resolve pass and readback.
    pub last_split: (std::time::Duration, std::time::Duration),
}

/// One adapter per process and one device per compositor: workers on one device spend a third of their time on its locks.
fn new_device() -> Result<(Device, Queue, String), CompError> {
    static ADAPTER: OnceLock<Result<wgpu::Adapter, String>> = OnceLock::new();
    let adapter = ADAPTER
        .get_or_init(|| {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() }))
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(|e| CompError::NoAdapter(e.clone()))?;
    let (device, queue) =
        block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("ve-comp"), required_limits: adapter.limits(), ..Default::default() }))
            .map_err(|e| CompError::NoAdapter(e.to_string()))?;
    Ok((device, queue, adapter.get_info().name))
}

/// Runs an svg filter between two textures of a pass: reads `src` back when the filter uses its pixels, runs it on the CPU and
/// writes the result to `dst`, premultiplied.
fn run_svg(device: &Device, queue: &Queue, tex: &[Texture; 3], (src, dst): (u8, u8), op: &SvgOp, (w, h): (u32, u32)) -> Result<std::time::Duration, CompError> {
    let err = |e: &dyn std::fmt::Display| CompError::Render(e.to_string());
    let (wz, hz) = (w as usize, h as usize);
    let mut px = vec![0u8; wz * hz * 4];
    if crate::fx::reads_source(&op.filter.filter) {
        let padded = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("svg filter readback"),
            size: padded as u64 * h as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture: &tex[src as usize], mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let submission = queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        device.poll(wgpu::PollType::Wait { submission_index: Some(submission), timeout: None }).map_err(|e| err(&e))?;
        rx.recv().map_err(|e| err(&e))?.map_err(|e| err(&e))?;
        {
            let view = buffer.slice(..).get_mapped_range().map_err(|e| err(&e))?;
            for y in 0..hz {
                px[y * wz * 4..(y + 1) * wz * 4].copy_from_slice(&view[y * padded as usize..y * padded as usize + wz * 4]);
            }
        }
        buffer.unmap();
    }
    let start = std::time::Instant::now();
    crate::fx::apply(&op.filter, op.to_texture, &mut px, wz, hz).map_err(CompError::Render)?;
    let took = start.elapsed();
    write(queue, &tex[dst as usize], (w, h), &px);
    Ok(took)
}

fn words(w: &[u32]) -> Vec<u8> {
    w.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn f(v: f32) -> u32 {
    v.to_bits()
}

/// Whether the image of a pass was not drawn again after frame `at`: `redrawn` holds the last frame each was drawn.
fn unchanged_since(redrawn: &HashMap<u64, u64>, at: u64) -> impl Fn(u64) -> bool + '_ {
    move |id| redrawn.get(&id).is_none_or(|&drawn| drawn <= at)
}

pub(crate) fn storage_texture(device: &Device, w: u32, h: u32, extra: TextureUsages) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING | extra,
        view_formats: &[],
    })
}

impl GpuCompositor {
    pub fn new() -> Result<Self, CompError> {
        let (device, queue, adapter_name) = new_device()?;
        let renderer =
            Renderer::new(&device, RendererOptions { antialiasing_support: AaSupport { area: false, msaa8: false, msaa16: true }, ..Default::default() })
                .map_err(|e| CompError::Render(e.to_string()))?;
        let pipes = Pipes::new(&device);
        let filter_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("filter uniforms"),
            size: UNIFORM_STRIDE * MAX_STAGES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(GpuCompositor {
            device,
            queue,
            renderer,
            pipes,
            filter_uniform,
            passes: HashMap::new(),
            scratch: None,
            warps: HashMap::new(),
            pictures: Pictures::default(),
            filter_time: std::time::Duration::ZERO,
            targets: None,
            builder: SceneBuilder::new(),
            redrawn: HashMap::new(),
            frame: 0,
            subframes: Vec::new(),
            in_flight: Default::default(),
            adapter_name,
            last_split: Default::default(),
        })
    }

    pub fn builder_mut(&mut self) -> &mut SceneBuilder {
        &mut self.builder
    }

    fn ensure_targets(&mut self, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.width == w && t.height == h) {
            return;
        }
        let texture = storage_texture(&self.device, w, h, TextureUsages::COPY_SRC);
        let view = texture.create_view(&Default::default());
        let px = w as u64 * h as u64;
        let buf = |label, size, usage| self.device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage, mapped_at_creation: false });
        let accum = buf("accum", 16, wgpu::BufferUsages::STORAGE);
        let out = buf("out", px * 4, wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        let readback = [0, 1].map(|_| buf("readback", px * 4, wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST));
        let resolve_uniform = buf("resolve uniform", 16, wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let resolve_group = self.pipes.resolve_group(&self.device, &view, [&accum, &out, &resolve_uniform]);
        self.targets = Some(Targets {
            width: w,
            height: h,
            _texture: texture,
            view,
            accum,
            out,
            readback,
            next_readback: 0,
            resolve_uniform,
            resolve_group,
            accum_count: 0,
        });
    }

    fn ensure_accum(&mut self) {
        let Some(t) = self.targets.as_mut() else { return };
        let size = u64::from(t.width) * u64::from(t.height) * 16;
        if t.accum.size() < size {
            t.accum = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("accum"),
                size,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            });
            t.resolve_group = self.pipes.resolve_group(&self.device, &t.view, [&t.accum, &t.out, &t.resolve_uniform]);
        }
    }

    pub fn take_filter_time(&mut self) -> std::time::Duration {
        std::mem::take(&mut self.filter_time)
    }

    /// Drops textures that this frame did not draw while they hold more than their budget.
    fn trim(&mut self) {
        for key in stale(self.passes.iter().map(|(&k, p)| (k, p.held)), self.frame, HELD_BUDGET) {
            if let Some(old) = self.passes.remove(&key) {
                self.renderer.override_image(&old.image, None);
            }
        }
        for key in stale(self.warps.iter().map(|(&k, w)| (k, w.held)), self.frame, HELD_BUDGET) {
            if let Some(old) = self.warps.remove(&key) {
                self.renderer.override_image(&old.image, None);
            }
        }
        for id in self.pictures.trim(self.frame) {
            for w in self.warps.values_mut().filter(|w| w.bound.as_ref().is_some_and(|b| b.0 == Source::Picture(id))) {
                w.bound = None;
            }
        }
    }

    /// Renders the filter passes, then the main scene, into the target texture.
    fn draw(&mut self, list: &DisplayList) -> Result<(), CompError> {
        self.ensure_targets(list.width, list.height);
        let plan = self.builder.build(list);
        if !plan.problems.is_empty() {
            let mut p = plan.problems.clone();
            p.sort();
            p.dedup();
            return Err(CompError::Render(p.join("; ")));
        }
        if plan.missing_fonts > 0 {
            return Err(CompError::Render(format!("{} text runs use a font that was never loaded", plan.missing_fonts)));
        }
        self.frame += 1;
        for pass in &plan.passes {
            match pass {
                Pass::Filter(f) => self.run_pass(f)?,
                Pass::Warp(w) => self.run_warp(w)?,
            }
        }
        let base = Color::from_rgba8(list.background.r, list.background.g, list.background.b, list.background.a);
        let t = self.targets.as_ref().ok_or_else(|| CompError::Render("render targets were not created".into()))?;
        self.renderer
            .render_to_texture(
                &self.device,
                &self.queue,
                &plan.scene,
                &t.view,
                &RenderParams { base_color: base, width: list.width, height: list.height, antialiasing_method: AA },
            )
            .map_err(|e| CompError::Render(e.to_string()))?;
        self.trim();
        Ok(())
    }

    fn ensure_scratch(&mut self, w: u32, h: u32) {
        let (had_w, had_h) = self.scratch.as_ref().map_or((0, 0), |s| (s.tex[0].width(), s.tex[0].height()));
        if w <= had_w && h <= had_h {
            return;
        }
        let (w, h) = (w.max(had_w), h.max(had_h));
        // A bind group keeps the textures it names alive.
        self.passes.values_mut().for_each(|p| p.groups.clear());
        self.scratch = None;
        let tex = [0, 1, 2].map(|_| storage_texture(&self.device, w, h, TextureUsages::COPY_SRC | TextureUsages::COPY_DST));
        let views = [0, 1, 2].map(|i: usize| tex[i].create_view(&Default::default()));
        self.scratch = Some(Scratch { tex, views });
    }

    fn ensure_pass(&mut self, pass: &FilterPass) {
        let key = pass.image.data.id();
        if !self.passes.contains_key(&key) {
            let result = storage_texture(&self.device, pass.width, pass.height, TextureUsages::COPY_SRC);
            let view = result.create_view(&Default::default());
            self.bind_image(&pass.image, result);
            let held = Held { used: 0, bytes: rgba_bytes(pass.width, pass.height) };
            self.passes.insert(key, PassTextures { view, image: pass.image.clone(), held, groups: HashMap::new(), drawn: None });
        }
        if let Some(p) = self.passes.get_mut(&key) {
            p.held.used = self.frame;
        }
    }

    /// vello draws `texture` where a scene has `image`.
    fn bind_image(&mut self, image: &vello::peniko::ImageData, texture: Texture) {
        let whole = wgpu::TexelCopyTextureInfoBase { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All };
        self.renderer.override_image(image, Some(whole));
    }

    fn run_pass(&mut self, pass: &FilterPass) -> Result<(), CompError> {
        let (w, h) = (pass.width, pass.height);
        let key = pass.image.data.id();
        self.ensure_pass(pass);
        // vello writes straight alpha; every filter works on premultiplied pixels
        let mut stages = vec![Stage::Premul(0, 1)];
        let mut cur = 1u8;
        for op in &pass.ops {
            let (t, d) = ((cur + 1) % 3, (cur + 2) % 3);
            match *op {
                FilterOp::Svg(ref svg) => {
                    stages.push(Stage::Svg { src: cur, dst: t, op: svg.clone() });
                    cur = t;
                }
                FilterOp::Matrix(m) => {
                    stages.push(Stage::Matrix { src: cur, dst: t, m });
                    cur = t;
                }
                FilterOp::Mirror(rect) => {
                    stages.push(Stage::Mirror { src: cur, dst: t, rect });
                    cur = t;
                }
                FilterOp::Blur { sigma } => {
                    blur_stages(&mut stages, cur, t, d, sigma);
                    cur = d;
                }
                FilterOp::DropShadow { dx, dy, sigma, color } => {
                    blur_stages(&mut stages, cur, t, d, sigma);
                    stages.push(Stage::Combine { src: d, orig: cur, dst: t, dx, dy, color });
                    cur = t;
                }
            }
        }
        stages.push(Stage::Unpremul(cur));
        if stages.len() as u64 > MAX_STAGES {
            return Err(CompError::Render("too many filter stages".into()));
        }
        let uniforms: Vec<Vec<u8>> = stages
            .iter()
            .map(|s| match s {
                Stage::Blur(_, _, sigma, dir) => words(&[w, h, *dir, 0, f(*sigma), 0, 0, 0, 0, 0, 0, 0]),
                Stage::Box { dir, left, right, .. } => words(&[w, h, *dir, box_span(*left, *right), 0, f(*left as f32), f(*right as f32), 0, 0, 0, 0, 0]),
                Stage::Combine { dx, dy, color, .. } => words(&[w, h, 0, 1, 0, f(*dx), f(*dy), 0, f(color[0]), f(color[1]), f(color[2]), f(color[3])]),
                Stage::Unpremul(_) | Stage::Premul(..) => words(&[w, h, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]),
                Stage::Mirror { rect, .. } => words(&[[w, h, 0, 0, 0, 0, 0, 0].as_slice(), &rect.map(|v| f(v as f32))].concat()),
                Stage::Matrix { m, .. } => {
                    // the offset goes in `color`, the four columns of the factors in `matrix`
                    let column = |j: usize| [0, 1, 2, 3].map(|row| f(m[row * 5 + j]));
                    words(&[[w, h, 0, 0, 0, 0, 0, 0].as_slice(), &column(4), &column(0), &column(1), &column(2), &column(3)].concat())
                }
                Stage::Svg { .. } => Vec::new(),
            })
            .collect();
        let mut params = uniforms.concat();
        for s in &stages {
            params.extend(match s {
                Stage::Blur(a, b, ..) | Stage::Box { src: a, dst: b, .. } => [0, *a, *b, 0],
                Stage::Combine { src, orig, dst, .. } => [1, *src, *orig, *dst],
                Stage::Unpremul(a) => [2, *a, 0, 0],
                Stage::Premul(a, b) => [4, *a, *b, 0],
                Stage::Matrix { src, dst, .. } => [5, *src, *dst, 0],
                Stage::Svg { src, dst, .. } => [3, *src, *dst, 0],
                Stage::Mirror { src, dst, .. } => [6, *src, *dst, 0],
            });
        }
        for s in &stages {
            if let Stage::Svg { op, .. } = s {
                params.extend(op.filter.key.to_le_bytes());
                for v in op.to_texture {
                    params.extend(v.to_bits().to_le_bytes());
                }
            }
        }
        let same = self.passes[&key]
            .drawn
            .as_ref()
            .is_some_and(|(scene, p, at)| *p == params && same_scene(scene, pass.scene.encoding(), unchanged_since(&self.redrawn, *at)));
        if same {
            self.renderer.mark_override_image_dirty(&pass.image);
            return Ok(());
        }
        self.passes.get_mut(&key).expect("created above").drawn = None;
        self.ensure_scratch(w, h);
        let scratch = self.scratch.as_ref().ok_or_else(|| CompError::Render("filter textures were not created".into()))?;
        self.renderer
            .render_to_texture(
                &self.device,
                &self.queue,
                &pass.scene,
                &scratch.views[0],
                &RenderParams { base_color: Color::TRANSPARENT, width: w, height: h, antialiasing_method: AA },
            )
            .map_err(|e| CompError::Render(e.to_string()))?;
        let mut offsets = Vec::new();
        for (i, u) in uniforms.iter().enumerate() {
            let off = i as u64 * UNIFORM_STRIDE;
            if !u.is_empty() {
                self.queue.write_buffer(&self.filter_uniform, off, u);
            }
            offsets.push(off as u32);
        }
        let layout = self.pipes.filter_layout.clone();
        let uniform = &self.filter_uniform;
        let device = &self.device;
        let pt = self.passes.get_mut(&key).ok_or_else(|| CompError::Render("filter pass textures were not created".into()))?;
        let view = |index: u8, output: &TextureView| if index == OUTPUT { output.clone() } else { scratch.views[index as usize].clone() };
        let mut groups_needed = Vec::new();
        for s in &stages {
            groups_needed.push(match s {
                Stage::Blur(src, dst, ..)
                | Stage::Box { src, dst, .. }
                | Stage::Premul(src, dst)
                | Stage::Matrix { src, dst, .. }
                | Stage::Mirror { src, dst, .. } => (*src, *src, *dst),
                Stage::Combine { src, orig, dst, .. } => (*src, *orig, *dst),
                Stage::Unpremul(src) => (*src, *src, OUTPUT),
                Stage::Svg { src, dst, .. } => (*src, *src, *dst),
            });
        }
        for k in &groups_needed {
            if !pt.groups.contains_key(k) {
                let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view(k.0, &pt.view)) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view(k.1, &pt.view)) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&view(k.2, &pt.view)) },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: uniform,
                                offset: 0,
                                size: wgpu::BufferSize::new(FILTER_UNIFORM),
                            }),
                        },
                    ],
                });
                pt.groups.insert(*k, g);
            }
        }
        let mut enc = device.create_command_encoder(&Default::default());
        let mut i = 0;
        while i < stages.len() {
            if let Stage::Svg { src, dst, op } = &stages[i] {
                self.queue.submit([enc.finish()]);
                self.filter_time += run_svg(device, &self.queue, &scratch.tex, (*src, *dst), op, (w, h))?;
                enc = device.create_command_encoder(&Default::default());
                i += 1;
                continue;
            }
            let mut cp = enc.begin_compute_pass(&Default::default());
            while i < stages.len() && !matches!(stages[i], Stage::Svg { .. }) {
                let s = &stages[i];
                let pipe = match s {
                    Stage::Blur(..) => &self.pipes.blur,
                    Stage::Box { .. } => &self.pipes.box_blur,
                    Stage::Combine { .. } => &self.pipes.combine,
                    Stage::Unpremul(_) => &self.pipes.unpremul,
                    Stage::Premul(..) => &self.pipes.premul,
                    Stage::Matrix { .. } => &self.pipes.matrix,
                    Stage::Mirror { .. } => &self.pipes.mirror,
                    Stage::Svg { .. } => break,
                };
                cp.set_pipeline(pipe);
                cp.set_bind_group(0, &pt.groups[&groups_needed[i]], &[offsets[i]]);
                match s {
                    Stage::Box { dir, left, right, .. } => {
                        let (lines, len) = if *dir == 0 { (h, w) } else { (w, h) };
                        cp.dispatch_workgroups(lines.div_ceil(64), len.div_ceil(box_span(*left, *right)), 1);
                    }
                    _ => cp.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1),
                }
                i += 1;
            }
        }
        self.queue.submit([enc.finish()]);
        self.renderer.mark_override_image_dirty(&pass.image);
        pt.drawn = Some((pass.scene.encoding().clone(), params, self.frame));
        self.redrawn.insert(key, self.frame);
        Ok(())
    }

    fn ensure_warp(&mut self, pass: &WarpPass) {
        let key = pass.image.data.id();
        if !self.warps.contains_key(&key) {
            let (w, h) = (pass.image.width, pass.image.height);
            let dst = storage_texture(&self.device, w, h, TextureUsages::COPY_SRC);
            let dst_view = dst.create_view(&Default::default());
            self.bind_image(&pass.image, dst);
            let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("warp uniform"),
                size: 80,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let made = WarpTextures {
                src: None,
                dst_view,
                uniform,
                bound: None,
                image: pass.image.clone(),
                uploaded: None,
                drawn_scene: None,
                warped: None,
                held: Held { used: 0, bytes: rgba_bytes(w, h) },
            };
            self.warps.insert(key, made);
        }
        if let Some(t) = self.warps.get_mut(&key) {
            t.held.used = self.frame;
        }
    }

    fn run_warp(&mut self, pass: &WarpPass) -> Result<(), CompError> {
        let key = pass.image.data.id();
        self.ensure_warp(pass);
        let t = self.warps.get_mut(&key).ok_or_else(|| CompError::Render("warp textures were not created".into()))?;
        let (sw, sh) = pass.source_size;
        let (source, picture) = match &pass.source {
            WarpSource::Picture(image) => (Source::Picture(image.id), Some(self.pictures.view((&self.device, &self.queue), image, self.frame))),
            _ => (Source::Own, None),
        };
        if picture.is_none() && t.src.as_ref().is_none_or(|(tex, _)| (tex.width(), tex.height()) != (sw.max(1), sh.max(1))) {
            let src = storage_texture(&self.device, sw, sh, TextureUsages::COPY_DST);
            let view = src.create_view(&Default::default());
            t.src = Some((src, view));
            t.held.bytes = rgba_bytes(pass.image.width, pass.image.height) + rgba_bytes(sw, sh);
            (t.bound, t.uploaded, t.drawn_scene) = (None, None, None);
        }
        let mut source_changed = t.bound.as_ref().is_none_or(|b| b.0 != source);
        match (&pass.source, &t.src) {
            (WarpSource::Scene(scene), Some((_, view))) => {
                if !t.drawn_scene.as_ref().is_some_and(|(d, at)| same_scene(d, scene.encoding(), unchanged_since(&self.redrawn, *at))) {
                    source_changed = true;
                    t.drawn_scene = None;
                    self.renderer
                        .render_to_texture(
                            &self.device,
                            &self.queue,
                            scene,
                            view,
                            &RenderParams { base_color: Color::TRANSPARENT, width: sw, height: sh, antialiasing_method: AA },
                        )
                        .map_err(|e| CompError::Render(e.to_string()))?;
                    t.uploaded = None;
                    t.drawn_scene = Some((scene.encoding().clone(), self.frame));
                }
            }
            (WarpSource::Canvas(image), Some((texture, _))) if t.uploaded != Some(image.serial) => {
                source_changed = true;
                t.drawn_scene = None;
                write(&self.queue, texture, (sw, sh), &image.rgba);
                t.uploaded = Some(image.serial);
            }
            _ => {}
        }
        let sampled = picture.as_ref().or(t.src.as_ref().map(|s| &s.1)).ok_or_else(|| CompError::Render("a warp has no source".into()))?;
        if t.bound.as_ref().is_none_or(|b| b.0 != source) {
            t.bound = Some((source, self.pipes.warp_group(&self.device, sampled, &t.dst_view, &t.uniform)));
        }
        let m = pass.warp.inv;
        let [rx, ry, rw, rh] = pass.warp.region;
        let straight = matches!(pass.source, WarpSource::Scene(_));
        let u = words(&[
            f(m[0]),
            f(m[1]),
            f(m[2]),
            f(if straight { 1.0 } else { 0.0 }),
            f(m[3]),
            f(m[4]),
            f(m[5]),
            pass.nearest as u32,
            f(m[6]),
            f(m[7]),
            f(m[8]),
            0,
            rx,
            ry,
            rw,
            rh,
            sw,
            sh,
            pass.repeat.0 as u32,
            pass.repeat.1 as u32,
        ]);
        if !source_changed && t.warped.as_ref() == Some(&u) {
            self.renderer.mark_override_image_dirty(&pass.image);
            return Ok(());
        }
        self.queue.write_buffer(&t.uniform, 0, &u);
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.pipes.warp);
            cp.set_bind_group(0, t.bound.as_ref().map(|b| &b.1), &[]);
            cp.dispatch_workgroups(rw.div_ceil(8), rh.div_ceil(8), 1);
        }
        self.queue.submit([enc.finish()]);
        self.renderer.mark_override_image_dirty(&pass.image);
        t.warped = Some(u);
        self.redrawn.insert(key, self.frame);
        Ok(())
    }

    fn resolve_and_submit(&mut self, drawing: Drawing) -> Result<(), CompError> {
        let from_accum = matches!(drawing, Drawing::Blurred(_));
        if self.in_flight.len() >= MAX_IN_FLIGHT {
            return Err(CompError::Render(format!("{MAX_IN_FLIGHT} frames are in flight: collect one first")));
        }
        let t = self.targets.as_mut().ok_or_else(|| CompError::Render("render targets were not created".into()))?;
        let (w, h) = (t.width, t.height);
        self.queue.write_buffer(&t.resolve_uniform, 0, &words(&[w, h, t.accum_count.max(1), 0]));
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(if from_accum { &self.pipes.resolve_acc } else { &self.pipes.resolve_tex });
            cp.set_bind_group(0, &t.resolve_group, &[]);
            cp.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        let buffer = t.readback[t.next_readback].clone();
        t.next_readback = (t.next_readback + 1) % MAX_IN_FLIGHT;
        enc.copy_buffer_to_buffer(&t.out, 0, &buffer, 0, w as u64 * h as u64 * 4);
        let submission = self.queue.submit([enc.finish()]);
        let mapped = map(&buffer);
        let reports = self.renderer.take_reports().into_iter().map(|b| {
            let mapped = map(&b);
            (b, mapped)
        });
        self.in_flight.push_back(InFlight { drawing, size: (w, h), submission, mapped, reports: reports.collect(), buffer });
        Ok(())
    }

    fn nothing_in_flight(&self) -> Result<(), CompError> {
        match self.in_flight.len() {
            0 => Ok(()),
            n => Err(CompError::Render(format!("{n} submitted frames were not collected"))),
        }
    }

    /// Waits for the oldest submitted frame and copies it into `out`.
    pub fn collect(&mut self, out: &mut Frame) -> Result<(), CompError> {
        for _ in 0..MAX_REDRAWS {
            let f = self.in_flight.pop_front().ok_or_else(|| CompError::Render("no frame was submitted".into()))?;
            self.wait(&f)?;
            let overflowed = self.overflowed(&f)?;
            let Some(used) = overflowed else {
                (out.width, out.height, out.format) = (f.size.0, f.size.1, PixelFormat::Rgba8);
                return read(&f.buffer, &f.mapped, |bytes| {
                    out.data.resize(bytes.len(), 0);
                    out.data.copy_from_slice(bytes);
                });
            };
            self.grow(&used)?;
            self.redraw(f)?;
        }
        Err(CompError::Render(format!("the GPU ran out of room {MAX_REDRAWS} times for one frame")))
    }

    fn wait(&self, f: &InFlight) -> Result<(), CompError> {
        let wait = wgpu::PollType::Wait { submission_index: Some(f.submission.clone()), timeout: None };
        self.device.poll(wait).map(|_| ()).map_err(|e| CompError::Render(e.to_string()))
    }

    /// The most that the renders of `f` asked for, when one of them failed and drew nothing.
    fn overflowed(&self, f: &InFlight) -> Result<Option<BumpAllocators>, CompError> {
        let mut most = BumpAllocators::default();
        for (buffer, mapped) in &f.reports {
            let b: BumpAllocators = read(buffer, mapped, BumpAllocators::from_bytes)?;
            most.failed |= b.failed;
            most.binning = most.binning.max(b.binning);
            most.ptcl = most.ptcl.max(b.ptcl);
            most.tile = most.tile.max(b.tile);
            most.seg_counts = most.seg_counts.max(b.seg_counts);
            most.segments = most.segments.max(b.segments);
            most.blend = most.blend.max(b.blend);
            most.lines = most.lines.max(b.lines);
        }
        Ok((most.failed != 0).then_some(most))
    }

    fn grow(&mut self, used: &BumpAllocators) -> Result<(), CompError> {
        let limits = self.device.limits();
        let most = limits.max_storage_buffer_binding_size.min(limits.max_buffer_size);
        self.renderer.work_sizes =
            self.renderer.work_sizes.grown(used, most).ok_or_else(|| CompError::Render(format!("the frame is too complex for this GPU: {used:?}")))?;
        Ok(())
    }

    /// Draws `first` and every later frame in flight again: a later frame can sample a filter result that `first` failed to draw.
    fn redraw(&mut self, first: InFlight) -> Result<(), CompError> {
        let mut again = vec![first];
        again.extend(std::mem::take(&mut self.in_flight));
        for f in &again {
            self.wait(f)?;
            f.buffer.unmap();
        }
        self.passes.values_mut().for_each(|p| p.drawn = None);
        self.warps.values_mut().for_each(|w| (w.drawn_scene, w.warped) = (None, None));
        for f in again {
            match f.drawing {
                Drawing::Sharp(list) => self.submit_frame(&list)?,
                Drawing::Blurred(lists) => {
                    self.begin_accumulation();
                    lists.iter().try_for_each(|l| self.add_subframe(l))?;
                    self.submit_accumulation()?;
                }
            }
        }
        Ok(())
    }

    /// Draws one frame, no motion blur, and submits its readback; `collect` returns it.
    pub fn submit_frame(&mut self, list: &Rc<DisplayList>) -> Result<(), CompError> {
        self.draw(list)?;
        self.resolve_and_submit(Drawing::Sharp(list.clone()))
    }

    /// Submits the readback of the subframes added since `begin_accumulation`; `collect` returns their mean.
    pub fn submit_accumulation(&mut self) -> Result<(), CompError> {
        let lists = std::mem::take(&mut self.subframes);
        self.resolve_and_submit(Drawing::Blurred(lists))
    }

    /// One frame, no motion blur. `out` is reused when it already has the right size.
    pub fn render_into(&mut self, list: &DisplayList, out: &mut Frame) -> Result<(), CompError> {
        self.nothing_in_flight()?;
        let t = std::time::Instant::now();
        self.submit_frame(&Rc::new(list.clone()))?;
        let drawn = t.elapsed();
        self.collect(out)?;
        self.last_split = (drawn, t.elapsed() - drawn);
        Ok(())
    }

    pub fn begin_accumulation(&mut self) {
        self.subframes.clear();
        if let Some(t) = self.targets.as_mut() {
            t.accum_count = 0;
        }
    }

    /// Renders one subframe and adds its 8-bit straight pixels to the running integer sum. Nothing waits for the GPU.
    pub fn add_subframe(&mut self, list: &Rc<DisplayList>) -> Result<(), CompError> {
        self.draw(list)?;
        self.subframes.push(list.clone());
        self.ensure_accum();
        let t = self.targets.as_mut().ok_or_else(|| CompError::Render("render targets were not created".into()))?;
        let first = (t.accum_count == 0) as u32;
        self.queue.write_buffer(&t.resolve_uniform, 0, &words(&[t.width, t.height, 0, first]));
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.pipes.accumulate);
            cp.set_bind_group(0, &t.resolve_group, &[]);
            cp.dispatch_workgroups(t.width.div_ceil(8), t.height.div_ceil(8), 1);
        }
        self.queue.submit([enc.finish()]);
        t.accum_count += 1;
        Ok(())
    }

    /// The rounded mean of the subframes added since `begin_accumulation`, byte for byte `ve_comp::accumulate` of their frames.
    pub fn finish_accumulation(&mut self, out: &mut Frame) -> Result<(), CompError> {
        self.nothing_in_flight()?;
        let t = std::time::Instant::now();
        self.submit_accumulation()?;
        self.collect(out)?;
        self.last_split = (std::time::Duration::ZERO, t.elapsed());
        Ok(())
    }

    /// Motion blur: the mean of the subframes, read back once.
    pub fn render_blurred(&mut self, subframes: &[DisplayList], out: &mut Frame) -> Result<(), CompError> {
        if subframes.len() <= 1 {
            return match subframes.first() {
                Some(l) => self.render_into(l, out),
                None => Err(CompError::Render("no subframes".into())),
            };
        }
        self.begin_accumulation();
        for l in subframes {
            self.add_subframe(&Rc::new(l.clone()))?;
        }
        self.finish_accumulation(out)
    }
}

impl Compositor for GpuCompositor {
    fn render(&mut self, list: &DisplayList) -> Result<Frame, CompError> {
        let mut out = Frame { width: 0, height: 0, format: PixelFormat::Rgba8, data: Vec::new() };
        self.render_into(list, &mut out)?;
        Ok(out)
    }
}

impl Pipes {
    fn resolve_group(&self, device: &Device, view: &TextureView, [accum, out, uniform]: [&Buffer; 3]) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.resolve_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: accum.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: out.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: uniform.as_entire_binding() },
            ],
        })
    }

    fn warp_group(&self, device: &Device, src: &TextureView, dst: &TextureView, uniform: &Buffer) -> BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.warp_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(dst) },
                wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
            ],
        })
    }

    fn new(device: &Device) -> Pipes {
        let tex_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let filter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("filter"),
            entries: &[
                tex_entry(0),
                tex_entry(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(FILTER_UNIFORM),
                    },
                    count: None,
                },
            ],
        });
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("resolve"),
            entries: &[
                tex_entry(0),
                storage(1),
                storage(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });
        let warp_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("warp"),
            entries: &[
                tex_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(80),
                    },
                    count: None,
                },
            ],
        });
        let warp_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("warp"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/warp.wgsl").into()),
        });
        let filter_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("filter"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/filter.wgsl").into()),
        });
        let resolve_mod = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("resolve"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/resolve.wgsl").into()),
        });
        let pipe = |layout: &BindGroupLayout, module: &wgpu::ShaderModule, entry: &str| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(layout)], immediate_size: 0 });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Pipes {
            warp: pipe(&warp_layout, &warp_mod, "warp"),
            warp_layout,
            blur: pipe(&filter_layout, &filter_mod, "blur"),
            box_blur: pipe(&filter_layout, &filter_mod, "box_blur"),
            combine: pipe(&filter_layout, &filter_mod, "combine"),
            unpremul: pipe(&filter_layout, &filter_mod, "unpremul"),
            premul: pipe(&filter_layout, &filter_mod, "premul"),
            matrix: pipe(&filter_layout, &filter_mod, "color_matrix"),
            mirror: pipe(&filter_layout, &filter_mod, "mirror"),
            accumulate: pipe(&resolve_layout, &resolve_mod, "accumulate"),
            resolve_acc: pipe(&resolve_layout, &resolve_mod, "resolve_acc"),
            resolve_tex: pipe(&resolve_layout, &resolve_mod, "resolve_tex"),
            filter_layout,
            resolve_layout,
        }
    }
}
