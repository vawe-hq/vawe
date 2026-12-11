// navigator.gpu and canvas.getContext('webgpu'), when the engine is built with the webgpu feature.
(() => {
  'use strict';
  const core = Deno.core;
  const ops = core.ops;
  if (typeof ops.op_ve_gpu_canvas_alloc !== 'function') return;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const gpuModule = core.createLazyLoader('ext:deno_webgpu/01_webgpu.js')();
  gpuModule.initGPU();
  Object.defineProperty(g.navigator, 'gpu', { value: gpuModule.gpu, configurable: true, enumerable: true });
  for (const [name, value] of Object.entries(gpuModule)) {
    if (/^GPU|^WGSL/.test(name) && name !== 'gpu') hide(name, value);
  }

  // Chrome only logs an uncaptured GPU error and draws nothing for the failed call; the engine fails the page instead.
  const adapterProto = gpuModule.GPUAdapter.prototype;
  const requestDevice = adapterProto.requestDevice;
  adapterProto.requestDevice = async function (...args) {
    const device = await requestDevice.apply(this, args);
    device.addEventListener('uncapturederror', (e) => g.reportError(new Error(`WebGPU ${e.error.constructor.name}: ${e.error.message}`)));
    device.lost.then((info) => {
      if (info.reason !== 'destroyed') g.reportError(new Error(`WebGPU device lost: ${info.message}`));
    });
    return device;
  };

  const canvases = [];
  const gpuContext = (canvas, node) => {
    if (canvas._gpu) return canvas._gpu.ctx;
    const id = ops.op_ve_gpu_canvas_alloc(node, canvas.width, canvas.height);
    const ctx = ops.op_ve_gpu_canvas_context(id, canvas);
    Object.defineProperty(canvas, '_gpu', { value: { id, ctx, w: canvas.width, h: canvas.height } });
    canvases.push(canvas);
    return ctx;
  };
  const sync = (canvas) => {
    const s = canvas._gpu;
    if (s && (s.w !== canvas.width || s.h !== canvas.height)) {
      s.w = canvas.width;
      s.h = canvas.height;
      ops.op_ve_gpu_canvas_resize(s.id, s.w, s.h, s.ctx);
    }
  };

  const proto = g.HTMLCanvasElement.prototype;
  const plain = proto.getContext;
  const noWebGL = (kind) => {
    g.reportError(new Error(`getContext('${kind}'): WebGL is not available in the engine, render this page with Chrome`));
    return null;
  };
  proto.getContext = function getContext(kind, options) {
    if (kind === 'webgpu') return gpuContext(this, this._id);
    if (/^(experimental-)?webgl2?$/.test(kind)) return noWebGL(kind);
    return plain.call(this, kind, options);
  };
  for (const dim of ['width', 'height']) {
    const d = Object.getOwnPropertyDescriptor(proto, dim);
    Object.defineProperty(proto, dim, { ...d, set(v) { d.set.call(this, v); sync(this); } });
  }

  class OffscreenCanvas {
    constructor(width, height) { this.width = width; this.height = height; }
    getContext(kind) { return kind === 'webgpu' ? gpuContext(this, 0xffffffff) : null; }
  }
  hide('OffscreenCanvas', OffscreenCanvas);

  const flush2d = __ve.flushCanvases;
  __ve.flushCanvases = () => {
    if (flush2d) flush2d();
    for (const c of canvases) {
      sync(c);
      ops.op_ve_gpu_canvas_present(c._gpu.id, c._gpu.ctx);
    }
  };
})();
