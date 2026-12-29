// Canvas 2d: the script half. Calls are recorded as `[name, ...args]` and go to ve-canvas (Rust) in one batch when an answer
// is needed (getImageData, measureText), after a drawImage of another canvas, and at the end of every seek.
(() => {
  'use strict';
  const ops = __ve.ops;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const live = new Set();
  const FLUSH_AT = 4000;

  class CanvasGradient {
    constructor(t, c) { this._t = t; this._c = c; this._s = []; this._v = 0; }
    addColorStop(offset, color) {
      offset = Number(offset);
      if (!(offset >= 0 && offset <= 1)) throw new DOMException('The offset provided is outside the range (0, 1).', 'IndexSizeError');
      this._s.push([offset, String(color)]);
      this._v++;
    }
    _json() { return { t: this._t, c: this._c, s: this._s }; }
  }
  const sourceRef = (src) => {
    if (src && src._canvasId !== undefined) return { c: src._canvasId };
    if (src && src._webgl) return { u: src._webgl._snapshot() };
    if (src && src._kept) return src._kept;
    if (src && src._src) return sourceRef(src._src);
    if (src && src.tagName === 'CANVAS') { src.getContext('2d'); src._ctx2d?._flush(); return { c: src._id }; }
    if (src && src.tagName === 'IMG') return { u: src.src };
    if (src && typeof src.src === 'string') return { u: src.src };
    return null;
  };
  const sizeOf = (src) => {
    if (src && src._src) return sizeOf(src._src);
    if (src && src.tagName === 'IMG') return [src.naturalWidth, src.naturalHeight];
    return [src.width, src.height];
  };
  const isCanvasRef = (ref) => ref.c !== undefined || ref.u?.startsWith('ve-gl:');
  const forget = new FinalizationRegistry((key) => ops.op_ve_canvas_forget(key));
  // The pixels of canvas `src` as they are now, for `holder` (a pattern or an ImageBitmap): later drawing on `src` does not change them.
  const keep = (src, holder) => {
    const ref = sourceRef(src);
    if (!ref || !isCanvasRef(ref)) return ref;
    const key = ops.op_ve_canvas_keep(ref.c ?? 0, src.width, src.height, ref.u ?? '');
    forget.register(holder, key);
    return { k: key };
  };
  class CanvasPattern {
    constructor(image, repetition) { this._i = keep(image, this); this._r = repetition ?? 'repeat'; this._v = 0; }
    setTransform() {}
    _json() { return { t: 'pat', i: this._i, r: this._r }; }
  }
  hide('CanvasGradient', CanvasGradient);
  hide('CanvasPattern', CanvasPattern);

  class ImageData {
    constructor(a, b, c) {
      if (typeof a === 'number') { this.width = a; this.height = b; this.data = new Uint8ClampedArray(a * b * 4); }
      else { this.data = a; this.width = b; this.height = c ?? a.length / 4 / b; }
      this.colorSpace = 'srgb';
    }
  }
  hide('ImageData', ImageData);

  // Path2D records path commands; the context replays them with the transform of the moment.
  const svgCommands = (d) => {
    const out = [];
    const tokens = String(d).match(/[a-zA-Z]|-?\d*\.?\d+(?:e[-+]?\d+)?/g) || [];
    let i = 0, cx = 0, cy = 0, sx = 0, sy = 0, cmd = '', lc = null, lq = null;
    const num = () => Number(tokens[i++]);
    while (i < tokens.length) {
      if (/[a-zA-Z]/.test(tokens[i])) cmd = tokens[i++];
      else if (cmd === 'M') cmd = 'L'; else if (cmd === 'm') cmd = 'l';
      const rel = cmd === cmd.toLowerCase();
      const ox = rel ? cx : 0, oy = rel ? cy : 0;
      switch (cmd.toUpperCase()) {
        case 'M': { cx = ox + num(); cy = oy + num(); sx = cx; sy = cy; out.push(['moveTo', cx, cy]); lc = lq = null; break; }
        case 'L': { cx = ox + num(); cy = oy + num(); out.push(['lineTo', cx, cy]); lc = lq = null; break; }
        case 'H': { cx = (rel ? cx : 0) + num(); out.push(['lineTo', cx, cy]); lc = lq = null; break; }
        case 'V': { cy = (rel ? cy : 0) + num(); out.push(['lineTo', cx, cy]); lc = lq = null; break; }
        case 'C': { const a = ox + num(), b = oy + num(), c = ox + num(), d2 = oy + num(); cx = ox + num(); cy = oy + num(); out.push(['bezierCurveTo', a, b, c, d2, cx, cy]); lc = [c, d2]; lq = null; break; }
        case 'S': { const a = lc ? 2 * cx - lc[0] : cx, b = lc ? 2 * cy - lc[1] : cy, c = ox + num(), d2 = oy + num(); cx = ox + num(); cy = oy + num(); out.push(['bezierCurveTo', a, b, c, d2, cx, cy]); lc = [c, d2]; lq = null; break; }
        case 'Q': { const a = ox + num(), b = oy + num(); cx = ox + num(); cy = oy + num(); out.push(['quadraticCurveTo', a, b, cx, cy]); lq = [a, b]; lc = null; break; }
        case 'T': { const a = lq ? 2 * cx - lq[0] : cx, b = lq ? 2 * cy - lq[1] : cy; cx = ox + num(); cy = oy + num(); out.push(['quadraticCurveTo', a, b, cx, cy]); lq = [a, b]; lc = null; break; }
        case 'A': { num(); num(); num(); num(); num(); cx = ox + num(); cy = oy + num(); out.push(['lineTo', cx, cy]); lc = lq = null; break; }
        case 'Z': { out.push(['closePath']); cx = sx; cy = sy; lc = lq = null; break; }
        default: return out;
      }
    }
    return out;
  };
  class Path2D {
    constructor(arg) {
      this._c = [];
      if (arg instanceof Path2D) this._c = arg._c.map((c) => c.slice());
      else if (typeof arg === 'string') this._c = svgCommands(arg);
    }
    addPath(p) { this._c.push(...p._c.map((c) => c.slice())); }
  }
  for (const name of ['moveTo', 'lineTo', 'closePath', 'quadraticCurveTo', 'bezierCurveTo', 'arc', 'ellipse', 'arcTo', 'rect', 'roundRect']) {
    Path2D.prototype[name] = function (...a) { this._c.push([name, ...a]); };
  }
  hide('Path2D', Path2D);

  const initial = () => ({
    fillStyle: '#000000', strokeStyle: '#000000', fillObj: null, strokeObj: null, fillSent: -1, strokeSent: -1,
    globalAlpha: 1, globalCompositeOperation: 'source-over', lineWidth: 1, lineCap: 'butt', lineJoin: 'miter', miterLimit: 10, lineDashOffset: 0, dash: [],
    shadowBlur: 0, shadowColor: 'rgba(0, 0, 0, 0)', shadowOffsetX: 0, shadowOffsetY: 0, font: '10px sans-serif', textAlign: 'start', textBaseline: 'alphabetic',
    direction: 'inherit', letterSpacing: '0px', fontKerning: 'auto', imageSmoothingEnabled: true, imageSmoothingQuality: 'low', filter: 'none',
  });

  class CanvasRenderingContext2D {
    constructor(canvas) {
      Object.defineProperty(this, '_k', { value: canvas });
      Object.defineProperty(this, '_buf', { value: [], writable: true });
      Object.defineProperty(this, '_s', { value: initial(), writable: true });
      Object.defineProperty(this, '_stack', { value: [] });
    }
    get canvas() { return this._k; }
    getContextAttributes() { return { alpha: true, desynchronized: false, colorSpace: 'srgb', willReadFrequently: false }; }
    _push(c) { this._buf.push(c); live.add(this); if (this._buf.length > FLUSH_AT) this._flush(); }
    _flush() {
      if (!this._buf.length) { live.delete(this); return null; }
      const batch = JSON.stringify(this._buf);
      this._buf.length = 0;
      live.delete(this);
      const r = ops.op_ve_canvas_exec(this._k._id, this._k.width, this._k.height, batch);
      return JSON.parse(r);
    }
    _ask(c) { this._buf.push(c); return this._flush(); }
    _sync() {
      const s = this._s;
      if (s.fillObj && s.fillObj._v !== s.fillSent) { this._push(['fillStyle', s.fillObj._json()]); s.fillSent = s.fillObj._v; }
      if (s.strokeObj && s.strokeObj._v !== s.strokeSent) { this._push(['strokeStyle', s.strokeObj._json()]); s.strokeSent = s.strokeObj._v; }
    }
    save() { this._stack.push({ ...this._s, dash: this._s.dash.slice() }); this._push(['save']); }
    restore() { if (this._stack.length) { this._s = this._stack.pop(); this._push(['restore']); } }
    reset() { this._buf.length = 0; this._stack.length = 0; this._s = initial(); ops.op_ve_canvas_reset(this._k._id, this._k.width, this._k.height); }
    beginPath() { this._push(['beginPath']); }
    createLinearGradient(x0, y0, x1, y1) { return new CanvasGradient('lin', [x0, y0, x1, y1]); }
    createRadialGradient(x0, y0, r0, x1, y1, r1) { return new CanvasGradient('rad', [x0, y0, r0, x1, y1, r1]); }
    createConicGradient(a, x, y) { return new CanvasGradient('con', [a, x, y]); }
    createPattern(image, rep) { return image ? new CanvasPattern(image, rep) : null; }
    createImageData(w, h) { if (w && w.data) return new ImageData(w.width, w.height); return new ImageData(Math.abs(w), Math.abs(h)); }
    getImageData(x, y, w, h) {
      this._flush();
      x = Math.trunc(x); y = Math.trunc(y); w = Math.trunc(w); h = Math.trunc(h);
      if (!w || !h) throw new DOMException('The source width or height is 0.', 'IndexSizeError');
      if (w < 0) { x += w; w = -w; }
      if (h < 0) { y += h; h = -h; }
      const bytes = ops.op_ve_canvas_get_image(this._k._id, x, y, w, h);
      return new ImageData(new Uint8ClampedArray(bytes.buffer, bytes.byteOffset, bytes.byteLength), w, h);
    }
    putImageData(img, dx, dy, sx = 0, sy = 0, sw = img.width, sh = img.height) {
      this._flush();
      dx = Math.trunc(dx); dy = Math.trunc(dy);
      let data = img.data, w = img.width, h = img.height;
      if (sx !== 0 || sy !== 0 || sw !== w || sh !== h) {
        if (sw < 0) { sx += sw; sw = -sw; }
        if (sh < 0) { sy += sh; sh = -sh; }
        const sub = new Uint8Array(sw * sh * 4);
        for (let y = 0; y < sh; y++) for (let x = 0; x < sw; x++) {
          const X = sx + x, Y = sy + y;
          if (X < 0 || Y < 0 || X >= w || Y >= h) continue;
          sub.set(data.subarray((Y * w + X) * 4, (Y * w + X) * 4 + 4), (y * sw + x) * 4);
        }
        data = sub; w = sw; h = sh; dx += sx; dy += sy;
      }
      ops.op_ve_canvas_put_image(this._k._id, this._k.width, this._k.height, new Uint8Array(data.buffer, data.byteOffset, data.byteLength), w, h, dx, dy);
    }
    drawImage(src, ...a) {
      const ref = sourceRef(src);
      if (!ref) throw new TypeError("Failed to execute 'drawImage' on 'CanvasRenderingContext2D': The provided value is not of a supported image type.");
      if (a.length !== 2 && a.length !== 4 && a.length !== 8) throw new TypeError('drawImage: bad argument count');
      this._sync();
      this._push(['drawImage', ref, ...a]);
      if (isCanvasRef(ref)) this._flush();
    }
    fill(a, b) { this._sync(); if (a instanceof Path2D) this._push(['fillPath', a._c, b || 'nonzero']); else this._push(['fill', a || 'nonzero']); }
    stroke(p) { this._sync(); if (p instanceof Path2D) this._push(['strokePath', p._c]); else this._push(['stroke']); }
    clip(a, b) { if (a instanceof Path2D) this._push(['clipPath', a._c, b || 'nonzero']); else this._push(['clip', a || 'nonzero']); }
    fillRect(x, y, w, h) { this._sync(); this._push(['fillRect', x, y, w, h]); }
    strokeRect(x, y, w, h) { this._sync(); this._push(['strokeRect', x, y, w, h]); }
    clearRect(x, y, w, h) { this._push(['clearRect', x, y, w, h]); }
    fillText(t, x, y, m) { this._sync(); this._push(m === undefined ? ['fillText', String(t), x, y] : ['fillText', String(t), x, y, m]); }
    strokeText(t, x, y, m) { this._sync(); this._push(m === undefined ? ['strokeText', String(t), x, y] : ['strokeText', String(t), x, y, m]); }
    measureText(t) {
      const m = this._ask(['measureText', String(t)]);
      const [width, l, r, a, d, fa, fd, ea, ed] = m || [0, 0, 0, 0, 0, 0, 0, 0, 0];
      return { width, actualBoundingBoxLeft: l, actualBoundingBoxRight: r, actualBoundingBoxAscent: a, actualBoundingBoxDescent: d, fontBoundingBoxAscent: fa, fontBoundingBoxDescent: fd, emHeightAscent: ea, emHeightDescent: ed, hangingBaseline: ea * 0.8, alphabeticBaseline: 0, ideographicBaseline: -ed };
    }
    setLineDash(d) { d = Array.from(d, Number); if (d.every((v) => Number.isFinite(v) && v >= 0)) { this._s.dash = d.length % 2 ? d.concat(d) : d; this._push(['setLineDash', d]); } }
    getLineDash() { return this._s.dash.slice(); }
    getTransform() {
      const [a, b, c, d, e, f] = this._ask(['getTransform']);
      const m = { a, b, c, d, e, f, m11: a, m12: b, m21: c, m22: d, m41: e, m42: f, is2D: true, isIdentity: a === 1 && b === 0 && c === 0 && d === 1 && e === 0 && f === 0 };
      return typeof DOMMatrix === 'function' ? new DOMMatrix([a, b, c, d, e, f]) : m;
    }
    isPointInPath(a, b, c, d) { return !!this._ask(a instanceof Path2D ? ['isPointInPath', b, c, d || 'nonzero', a._c] : ['isPointInPath', a, b, b === undefined ? 'nonzero' : (c || 'nonzero')]); }
    isPointInStroke() { return false; }
    drawFocusIfNeeded() {}
    scrollPathIntoView() {}
  }
  for (const name of ['moveTo', 'lineTo', 'closePath', 'quadraticCurveTo', 'bezierCurveTo', 'arc', 'ellipse', 'arcTo', 'rect', 'roundRect', 'translate', 'scale', 'rotate', 'transform', 'setTransform', 'resetTransform']) {
    CanvasRenderingContext2D.prototype[name] = function (...a) {
      if (name === 'setTransform' && a.length === 1 && a[0]) { const m = a[0]; a = [m.a, m.b, m.c, m.d, m.e, m.f]; }
      if (name === 'roundRect' && a.length > 4) a = [a[0], a[1], a[2], a[3], Array.isArray(a[4]) ? a[4].map((r) => (typeof r === 'object' ? r.x : r)) : (typeof a[4] === 'object' ? a[4].x : a[4])];
      this._push([name, ...a]);
    };
  }
  const NUMBER = ['globalAlpha', 'lineWidth', 'miterLimit', 'lineDashOffset', 'shadowBlur', 'shadowOffsetX', 'shadowOffsetY'];
  const TEXT = ['globalCompositeOperation', 'lineCap', 'lineJoin', 'shadowColor', 'font', 'textAlign', 'textBaseline', 'imageSmoothingQuality', 'filter', 'letterSpacing'];
  for (const p of NUMBER) {
    Object.defineProperty(CanvasRenderingContext2D.prototype, p, {
      get() { return this._s[p]; },
      set(v) { v = Number(v); if (!Number.isFinite(v)) return; if (p === 'globalAlpha' && (v < 0 || v > 1)) return; if ((p === 'lineWidth' || p === 'miterLimit') && v <= 0) return; if (p === 'shadowBlur' && v < 0) return; this._s[p] = v; this._push([p, v]); },
      configurable: true, enumerable: true,
    });
  }
  for (const p of TEXT) {
    Object.defineProperty(CanvasRenderingContext2D.prototype, p, {
      get() { return this._s[p]; },
      set(v) { v = String(v); this._s[p] = v; this._push([p, v]); },
      configurable: true, enumerable: true,
    });
  }
  for (const p of ['fillStyle', 'strokeStyle']) {
    const obj = p === 'fillStyle' ? 'fillObj' : 'strokeObj', sent = p === 'fillStyle' ? 'fillSent' : 'strokeSent';
    Object.defineProperty(CanvasRenderingContext2D.prototype, p, {
      get() { return this._s[obj] || this._s[p]; },
      set(v) {
        if (v instanceof CanvasGradient || v instanceof CanvasPattern) { this._s[obj] = v; this._s[sent] = -1; return; }
        this._s[obj] = null; this._s[p] = String(v); this._push([p, String(v)]);
      },
      configurable: true, enumerable: true,
    });
  }
  for (const p of ['direction', 'fontKerning']) {
    Object.defineProperty(CanvasRenderingContext2D.prototype, p, { get() { return this._s[p]; }, set(v) { this._s[p] = String(v); }, configurable: true, enumerable: true });
  }
  Object.defineProperty(CanvasRenderingContext2D.prototype, 'imageSmoothingEnabled', {
    get() { return this._s.imageSmoothingEnabled; },
    set(v) { v = !!v; this._s.imageSmoothingEnabled = v; this._push(['imageSmoothingEnabled', v]); },
    configurable: true, enumerable: true,
  });
  hide('CanvasRenderingContext2D', CanvasRenderingContext2D);

  const proto = g.HTMLCanvasElement.prototype;
  const sizeProp = (name, fallback) => {
    Object.defineProperty(proto, name, {
      get() { const v = parseInt(this.getAttribute(name), 10); return Number.isFinite(v) && v >= 0 ? v : fallback; },
      set(v) {
        this.setAttribute(name, String(Math.max(0, Math.trunc(Number(v)) || 0)));
        if (this._ctx2d) this._ctx2d.reset();
      },
      configurable: true, enumerable: true,
    });
  };
  sizeProp('width', 300);
  sizeProp('height', 150);
  proto.getContext = function getContext(kind) {
    if (kind !== '2d') return null;
    if (!this._ctx2d) Object.defineProperty(this, '_ctx2d', { value: new CanvasRenderingContext2D(this), configurable: true });
    return this._ctx2d;
  };
  proto.toDataURL = function toDataURL() {
    this._ctx2d?._flush();
    return ops.op_ve_canvas_data_url(this._id, this.width, this.height);
  };
  proto.toBlob = function toBlob(cb) { __ve.setTimeout(() => cb(null), 0); };
  hide('createImageBitmap', (src) => {
    const bitmap = { width: sizeOf(src)[0], height: sizeOf(src)[1], _src: src, close() {} };
    bitmap._kept = keep(src, bitmap);
    return Promise.resolve(bitmap);
  });

  __ve.flushCanvases = () => { for (const c of [...live]) c._flush(); };
})();
