//! WebGPU for page scripts: deno_webgpu (wgpu-core 29) behind `navigator.gpu`, and `canvas.getContext('webgpu')`
//! backed by an offscreen texture that is read back once per seek into `PageState::canvas_frames`.

use crate::deno_sources::embed;
use crate::state::{CanvasFrame, PageState};
use deno_core::{Extension, OpState, cppgc, op2, v8};
use deno_error::JsErrorBox;
use deno_image::image::{DynamicImage, GenericImageView, RgbaImage};
use deno_webgpu::canvas::{ContextData, GPUCanvasContext};
use deno_webgpu::texture::GPUTextureFormat;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use ve_dom::NodeId;

static FRAMES: AtomicU64 = AtomicU64::new(1);

struct Entry {
    node: NodeId,
    image: Rc<RefCell<DynamicImage>>,
}

#[derive(Default)]
struct Canvases(Vec<Entry>);

pub fn extensions() -> Vec<Extension> {
    let blobs = Arc::new(deno_web::BlobStore::default());
    let extensions = [
        deno_webidl::deno_webidl::init(),
        deno_web::deno_web::init(blobs, None, false, deno_web::InMemoryBroadcastChannel::default()),
        deno_webgpu::deno_webgpu::init(),
        ve_webgpu::init(),
    ];
    extensions.into_iter().map(embed).collect()
}

fn blank(w: u32, h: u32) -> DynamicImage {
    DynamicImage::from(RgbaImage::new(w.max(1), h.max(1)))
}

#[op2(fast)]
fn op_ve_gpu_canvas_alloc(state: &mut OpState, node: u32, w: u32, h: u32) -> u32 {
    if !state.has::<Canvases>() {
        state.put(Canvases::default());
    }
    let list = &mut state.borrow_mut::<Canvases>().0;
    list.push(Entry { node: NodeId(node), image: Rc::new(RefCell::new(blank(w, h))) });
    (list.len() - 1) as u32
}

#[op2]
fn op_ve_gpu_canvas_context(
    state: &mut OpState,
    scope: &mut v8::PinScope<'_, '_>,
    id: u32,
    canvas: v8::Local<v8::Object>,
) -> Result<v8::Global<v8::Value>, JsErrorBox> {
    let image = state.borrow::<Canvases>().0.get(id as usize).map(|e| e.image.clone()).ok_or_else(|| JsErrorBox::generic("unknown canvas"))?;
    let canvas = v8::Global::new(scope, canvas);
    let options: v8::Local<v8::Value> = v8::undefined(scope).into();
    deno_webgpu::canvas::create(None, canvas, ContextData::Canvas(image), scope, options, "getContext", "Argument 1")
}

#[op2(fast)]
fn op_ve_gpu_canvas_resize(state: &mut OpState, scope: &mut v8::PinScope<'_, '_>, id: u32, w: u32, h: u32, ctx: v8::Local<v8::Value>) {
    let Some(entry) = state.borrow::<Canvases>().0.get(id as usize) else { return };
    entry.image.replace(blank(w, h));
    if let Some(ctx) = cppgc::try_unwrap_cppgc_object::<GPUCanvasContext>(scope, ctx) {
        ctx.resize(scope);
    }
}

/// Copies the frame the page rendered into the canvas, if it rendered one since the last call.
#[op2(fast)]
fn op_ve_gpu_canvas_present(state: &mut OpState, scope: &mut v8::PinScope<'_, '_>, id: u32, ctx: v8::Local<v8::Value>) -> Result<(), JsErrorBox> {
    let Some(ctx) = cppgc::try_unwrap_cppgc_object::<GPUCanvasContext>(scope, ctx) else { return Ok(()) };
    if ctx.current_texture.borrow().is_none() {
        return Ok(());
    }
    ctx.copy_image_contents_to_canvas_data(scope)?;
    let (swap, opaque) = match ctx.configuration.borrow().as_ref() {
        Some(c) => (matches!(c.format, GPUTextureFormat::Bgra8unorm), matches!(c.alpha_mode, deno_webgpu::canvas::GPUCanvasAlphaMode::Opaque)),
        None => (false, false),
    };
    ctx.post_transfer_to_image_bitmap_hook(scope);
    let entry = state.borrow::<Canvases>().0.get(id as usize).ok_or_else(|| JsErrorBox::generic("unknown canvas"))?;
    let (node, image) = (entry.node, entry.image.clone());
    let image = image.borrow();
    let (width, height) = image.dimensions();
    let mut rgba = image.to_rgba8().into_raw();
    for px in rgba.chunks_exact_mut(4) {
        if swap {
            px.swap(0, 2);
        }
        if opaque {
            px[3] = 255;
        }
    }
    state
        .borrow_mut::<PageState>()
        .canvas_frames
        .insert(node, CanvasFrame { width, height, version: FRAMES.fetch_add(1, Ordering::Relaxed), rgba: rgba.into() });
    Ok(())
}

deno_core::extension!(ve_webgpu, ops = [op_ve_gpu_canvas_alloc, op_ve_gpu_canvas_context, op_ve_gpu_canvas_resize, op_ve_gpu_canvas_present]);
