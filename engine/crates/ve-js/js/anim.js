// Web Animations, document.fonts and the window-level objects. The animation model lives in ve-anim; these classes are handles.
(() => {
  'use strict';
  const { ops, wrap, document, classes } = __ve;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const num = (v) => (v === null || v === undefined ? null : v === 'Infinity' ? Infinity : v === '-Infinity' ? -Infinity : v === 'NaN' ? NaN : v);
  const kebab = (p) => (p === 'cssFloat' ? 'float' : p.startsWith('--') ? p : p.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase()));
  const camel = (p) => (p === 'float' ? 'cssFloat' : p.startsWith('--') ? p : p.replace(/-([a-z])/g, (_, c) => c.toUpperCase()));
  const json = (v) => JSON.stringify(v, (_, x) => (x === Infinity ? 'Infinity' : x === -Infinity ? '-Infinity' : x));
  const PLAY_STATES = ['idle', 'running', 'paused', 'finished'];
  const call = (fn) => { try { return fn(); } catch (e) { return __ve.rethrow(e); } };

  // ---- keyframes and timing to the plain shapes the ops take ----
  const RESERVED = new Set(['offset', 'easing', 'composite', 'computedOffset']);
  const normalizeKeyframes = (input) => {
    if (input === null || input === undefined) return [];
    if (Array.isArray(input)) return input.map(frameOf);
    const frames = [];
    const n = Math.max(0, ...Object.entries(input).filter(([k]) => !RESERVED.has(k)).map(([, v]) => (Array.isArray(v) ? v.length : 1)));
    for (let i = 0; i < n; i++) {
      const f = {};
      for (const [k, v] of Object.entries(input)) {
        if (RESERVED.has(k)) continue;
        const list = Array.isArray(v) ? v : [v];
        if (i < list.length) f[k] = list[i];
      }
      const offsets = Array.isArray(input.offset) ? input.offset : input.offset === undefined ? [] : [input.offset];
      if (offsets[i] !== undefined) f.offset = offsets[i];
      const easings = Array.isArray(input.easing) ? input.easing : input.easing === undefined ? [] : [input.easing];
      if (easings.length) f.easing = easings[i % easings.length];
      frames.push(frameOf(f));
    }
    return frames;
  };
  const frameOf = (k) => ({
    offset: k.offset ?? null,
    easing: k.easing ?? null,
    composite: k.composite ?? null,
    props: Object.entries(k).filter(([p]) => !RESERVED.has(p) && k[p] !== undefined && k[p] !== null).map(([p, v]) => [kebab(p), String(v)]),
  });
  const timingOf = (o) => {
    if (o === undefined || o === null) return {};
    if (typeof o === 'number') return { duration: o };
    return { delay: o.delay, endDelay: o.endDelay, fill: o.fill, iterationStart: o.iterationStart, iterations: o.iterations, duration: o.duration, direction: o.direction, easing: o.easing };
  };

  // ---- classes ----
  const registry = new Map();
  const live = new Set();
  const infoOf = (id) => JSON.parse(ops.op_ve_anim_info(id));
  const targetOf = (info) => (info && info[4] >= 0 ? wrap(info[4]) : null);

  class AnimationTimeline {
    get currentTime() { return ops.op_ve_timeline_time(); }
    get duration() { return null; }
  }
  class DocumentTimeline extends AnimationTimeline { constructor() { super(); } }
  const timeline = new DocumentTimeline();

  class AnimationEffect {
    constructor(id) { Object.defineProperty(this, '_id', { value: id, writable: true }); }
    getTiming() {
      const t = JSON.parse(ops.op_ve_anim_computed_timing(this._id));
      return { delay: t.delay, endDelay: t.endDelay, fill: t.fill, iterationStart: t.iterationStart, iterations: num(t.iterations), duration: num(t.duration), direction: t.direction, easing: this._easing || 'linear' };
    }
    getComputedTiming() {
      const t = JSON.parse(ops.op_ve_anim_computed_timing(this._id));
      const out = { ...this.getTiming(), endTime: num(t.endTime), activeDuration: num(t.activeDuration), localTime: num(t.localTime), progress: num(t.progress), currentIteration: num(t.currentIteration) };
      return out;
    }
    updateTiming(o) {
      const t = JSON.parse(ops.op_ve_anim_computed_timing(this._id));
      const base = { delay: t.delay, endDelay: t.endDelay, fill: t.fill, iterationStart: t.iterationStart, iterations: num(t.iterations), duration: num(t.duration), direction: t.direction, easing: this._easing };
      const merged = { ...base };
      for (const [k, v] of Object.entries(timingOf(o))) if (v !== undefined) merged[k] = v;
      call(() => ops.op_ve_anim_set_timing(this._id, json(merged)));
      if (merged.easing) this._easing = merged.easing;
    }
  }
  class KeyframeEffect extends AnimationEffect {
    constructor(target, keyframes, options, existing) {
      if (target instanceof KeyframeEffect) { super(target._id); return; }
      const id = existing ?? call(() => ops.op_ve_anim_create(target ? target._id : -1, json(normalizeKeyframes(keyframes)), json(timingOf(options)), false));
      super(id);
      if (options && typeof options === 'object' && options.easing) this._easing = options.easing;
      Object.defineProperty(this, 'target', { value: target ?? null, writable: true, enumerable: true });
      this.pseudoElement = null;
      this.composite = 'replace';
    }
    getKeyframes() {
      return JSON.parse(ops.op_ve_anim_keyframes(this._id)).map((k) => {
        const f = { offset: k.offset, computedOffset: k.computedOffset, easing: k.easing || 'linear', composite: k.composite || 'auto' };
        for (const [p, v] of k.props) f[camel(p)] = v;
        return f;
      });
    }
    setKeyframes(kfs) { call(() => ops.op_ve_anim_set_keyframes(this._id, json(normalizeKeyframes(kfs)))); }
  }

  const fireEvent = (anim, type) => {
    const handler = anim['on' + type];
    const listeners = anim._l[type];
    if (typeof handler !== 'function' && (!listeners || !listeners.length)) return;
    const ev = Object.assign(new classes.Event(type), { currentTime: anim.currentTime, timelineTime: timeline.currentTime, target: anim });
    for (const f of [handler, ...(listeners || [])]) if (typeof f === 'function') { try { f.call(anim, ev); } catch (e) { reportError(e); } }
  };
  const defer = () => { const d = {}; d.promise = new Promise((res, rej) => { d.resolve = res; d.reject = rej; }); d.promise.catch(() => {}); return d; };

  class Animation extends classes.EventTarget {
    constructor(effect, tl) {
      super();
      const id = effect ? effect._id : ops.op_ve_anim_create(-1, '[]', '{}', false);
      Object.defineProperties(this, { _id: { value: id }, _l: { value: {} }, _fin: { value: null, writable: true }, _ready: { value: null, writable: true }, _wasFinished: { value: false, writable: true }, _wasIdle: { value: true, writable: true }, id: { value: '', writable: true, enumerable: true } });
      this.onfinish = null; this.oncancel = null; this.onremove = null;
      registry.set(id, this);
      live.add(this);
      if (effect) this._effect = effect;
      void tl;
    }
    get effect() { return this._effect || (this._effect = new KeyframeEffect(targetOf(infoOf(this._id)), null, null, this._id)); }
    set effect(e) { this._effect = e; }
    get timeline() { return timeline; }
    get currentTime() { return num(infoOf(this._id)[0]); }
    set currentTime(v) { this._do('set_current_time', v === null ? undefined : Number(v)); }
    get startTime() { return num(infoOf(this._id)[1]); }
    set startTime(v) { this._do('set_start_time', v === null ? undefined : Number(v)); }
    get playbackRate() { return infoOf(this._id)[2]; }
    set playbackRate(v) { this._do('set_rate', Number(v)); }
    get playState() { const s = ops.op_ve_anim_state(this._id); return s < 0 ? infoOf(this._id)[3] : PLAY_STATES[s]; }
    get pending() { return false; }
    get replaceState() { return 'active'; }
    get ready() { return Promise.resolve(this); }
    get finished() {
      if (!this._fin) { this._fin = defer(); if (this.playState === 'finished') this._fin.resolve(this); }
      return this._fin.promise;
    }
    _do(cmd, arg) {
      call(() => ops.op_ve_anim_do(this._id, cmd, arg ?? 0, arg !== undefined));
      this._poll();
    }
    play() { this._do('play'); }
    pause() { this._do('pause'); }
    finish() { this._do('finish'); }
    cancel() { this._do('cancel'); }
    reverse() { this._do('reverse'); }
    updatePlaybackRate(r) { this.playbackRate = r; }
    persist() {}
    commitStyles() {}
    addEventListener(type, fn) { (this._l[type] ||= []).push(fn); }
    removeEventListener(type, fn) { const l = this._l[type]; if (l) { const i = l.indexOf(fn); if (i >= 0) l.splice(i, 1); } }
    _poll() {
      const state = this.playState;
      if (state === 'finished' && !this._wasFinished) {
        this._wasFinished = true;
        if (this._fin) this._fin.resolve(this);
        fireEvent(this, 'finish');
      } else if (state !== 'finished' && this._wasFinished) {
        this._wasFinished = false;
        if (this._fin && this._fin.settled !== true) this._fin = defer();
      }
      if (state === 'idle' && !this._wasIdle) {
        this._wasIdle = true;
        if (this._fin) { this._fin.reject(new DOMException('The animation was aborted', 'AbortError')); this._fin = null; }
        fireEvent(this, 'cancel');
      } else if (state !== 'idle') this._wasIdle = false;
    }
  }
  class CSSAnimation extends Animation {
    get animationName() { return infoOf(this._id)[6]; }
  }

  // A handle made by `new Animation()` allocates its own id; one built from an id must not allocate.
  const animForId = (id) => {
    const existing = registry.get(id);
    if (existing) return existing;
    const info = infoOf(id);
    const a = Object.create((info[5] === 1 ? CSSAnimation : Animation).prototype);
    Object.defineProperties(a, { _id: { value: id }, _l: { value: {} }, _fin: { value: null, writable: true }, _ready: { value: null, writable: true }, _wasFinished: { value: info[3] === 'finished', writable: true }, _wasIdle: { value: false, writable: true }, id: { value: '', writable: true, enumerable: true } });
    a.onfinish = null; a.oncancel = null; a.onremove = null;
    registry.set(id, a);
    live.add(a);
    return a;
  };

  const needsPoll = (a) => Boolean(a._fin || typeof a.onfinish === 'function' || typeof a.oncancel === 'function' || a._l.finish?.length || a._l.cancel?.length);
  __ve.poll = () => { for (const a of [...live]) if (needsPoll(a)) a._poll(); };
  __ve.animations = (ids) => ids.map(animForId);
  hide('__veSeek', async (t, layout) => {
    if (typeof window.__pageSeek === 'function') await window.__pageSeek(t, window, layout);
    __ve.poll();
    __ve.flushCanvases(!layout);
  });

  // A seek made by code in the page moves the engine's own timeline too, as a seek of the renderer does first.
  hide('__veOwnSeeks', () => {
    const seek = window.__pageSeek;
    window.__pageSeek = (t, ...rest) => { ops.op_ve_timeline_seek(t * 1000); return seek(t, ...rest); };
  });

  const E = classes.Element.prototype;
  Object.defineProperty(E, 'animate', {
    configurable: true, writable: true,
    value(keyframes, options) {
      const id = call(() => ops.op_ve_anim_create(this._id, json(normalizeKeyframes(keyframes)), json(timingOf(options)), true));
      const a = animForId(id);
      if (options && typeof options === 'object' && options.id !== undefined) a.id = String(options.id);
      if (options && typeof options === 'object' && options.easing) a.effect._easing = options.easing;
      return a;
    },
  });
  Object.defineProperty(E, 'getAnimations', { configurable: true, writable: true, value() { return __ve.animations(ops.op_ve_node_animations(this._id)); } });
  Object.defineProperty(document, 'getAnimations', { configurable: true, writable: true, value() { return __ve.animations(ops.op_ve_doc_animations()); } });
  Object.defineProperty(document, 'timeline', { value: timeline, configurable: true });

  // ---- fonts ----
  const unquote = (s) => s.trim().replace(/^["']|["']$/g, '');
  const familyOfShorthand = (font) => {
    const m = /(?:^|\s)\d+(?:\.\d+)?(?:px|pt|em|rem|%)(?:\/\S+)?\s+(.+)$/.exec(String(font));
    return unquote((m ? m[1] : String(font)).split(',')[0]);
  };
  class FontFace {
    constructor(family, source, descriptors = {}) {
      this.family = unquote(String(family));
      this.weight = descriptors.weight ?? 'normal';
      this.style = descriptors.style ?? 'normal';
      this.stretch = descriptors.stretch ?? 'normal';
      this.display = descriptors.display ?? 'auto';
      this.unicodeRange = descriptors.unicodeRange ?? 'U+0-10FFFF';
      this.status = 'unloaded';
      Object.defineProperty(this, '_src', { value: typeof source === 'string' ? source : '', writable: true });
      Object.defineProperty(this, '_d', { value: defer() });
      this.loaded = this._d.promise;
    }
    load() {
      if (this.status === 'loaded') return Promise.resolve(this);
      if (this._css && ops.op_ve_fonts_settle(this.family) !== null) {
        this.status = 'loaded';
        this._d.resolve(this);
        return this.loaded;
      }
      this.status = 'loading';
      const m = /url\(\s*(['"]?)(.*?)\1\s*\)/.exec(this._src);
      try {
        ops.op_ve_font_load(this.family, String(this.weight), String(this.style), m ? m[2] : this._src);
        this.status = 'loaded';
        this._d.resolve(this);
      } catch (e) {
        this.status = 'error';
        this._d.reject(new DOMException(String(e.message || e), 'NetworkError'));
      }
      return this.loaded;
    }
  }
  class FontFaceSet extends classes.EventTarget {
    constructor() { super(); Object.defineProperty(this, '_faces', { value: null, writable: true }); this.status = 'loaded'; this.onloading = null; this.onloadingdone = null; }
    _all() {
      if (!this._faces) {
        this._faces = JSON.parse(ops.op_ve_font_faces()).map((f) => {
          const face = new FontFace(f.family, '', { weight: f.weight, style: f.style });
          face._src = f.path;
          Object.defineProperty(face, '_css', { value: true });
          return face;
        });
      }
      return this._faces;
    }
    get size() { return this._all().length; }
    _settle() {
      const loaded = ops.op_ve_fonts_settle('');
      if (!loaded) return this._loadUsed();
      for (const f of this._all()) {
        if (f._css && f.status === 'unloaded' && loaded.includes(f.family.toLowerCase())) {
          f.status = 'loaded';
          f._d.resolve(f);
        }
      }
    }
    get ready() {
      this._settle();
      return Promise.all(this._all().filter((f) => f.status === 'loading').map((f) => f.loaded.catch(() => {}))).then(() => this);
    }
    // Without a layout host: Chrome loads an @font-face face once text in the page asks for its family, so after `ready`
    // those faces read 'loaded'.
    _loadUsed() {
      const waiting = this._all().filter((f) => f._css && f.status === 'unloaded');
      if (!waiting.length) return;
      const used = new Set();
      for (const el of document.querySelectorAll('*')) {
        if (![...el.childNodes].some((n) => n.nodeType === 3 && n.data.trim())) continue;
        for (const fam of getComputedStyle(el).fontFamily.split(',')) used.add(unquote(fam.trim()).toLowerCase());
      }
      for (const f of waiting) {
        if (!used.has(f.family.toLowerCase())) continue;
        f.status = 'loaded';
        f._d.resolve(f);
      }
    }
    add(face) { if (!this._all().includes(face)) this._all().push(face); return this; }
    delete(face) { const l = this._all(); const i = l.indexOf(face); if (i >= 0) l.splice(i, 1); return i >= 0; }
    clear() { this._all().length = 0; }
    has(face) { return this._all().includes(face); }
    forEach(f) { this._all().slice().forEach((x) => f(x, x, this)); }
    values() { return this._all().slice()[Symbol.iterator](); }
    keys() { return this.values(); }
    entries() { return this._all().map((f) => [f, f])[Symbol.iterator](); }
    [Symbol.iterator]() { return this.values(); }
    load(font) {
      const family = familyOfShorthand(font).toLowerCase();
      const faces = this._all().filter((f) => f.family.toLowerCase() === family);
      return Promise.all(faces.map((f) => f.load())).then(() => faces);
    }
    check(font) {
      const family = familyOfShorthand(font).toLowerCase();
      const faces = this._all().filter((f) => f.family.toLowerCase() === family);
      if (faces.some((f) => f.status === 'unloaded')) this._settle();
      return faces.every((f) => f.status === 'loaded');
    }
  }
  hide('FontFace', FontFace);
  hide('FontFaceSet', FontFaceSet);
  Object.defineProperty(document, 'fonts', { value: new FontFaceSet(), configurable: true });

  hide('Animation', Animation);
  hide('CSSAnimation', CSSAnimation);
  hide('KeyframeEffect', KeyframeEffect);
  hide('AnimationEffect', AnimationEffect);
  hide('AnimationTimeline', AnimationTimeline);
  hide('DocumentTimeline', DocumentTimeline);

  // ---- window ----
  const info = JSON.parse(ops.op_ve_page_info());
  const url = new URL(info.url);
  url.search = info.search;
  hide('location', Object.assign(url, { assign() {}, replace() {}, reload() {} }));
  hide('innerWidth', info.width);
  hide('innerHeight', info.height);
  hide('outerWidth', info.width);
  hide('outerHeight', info.height);
  hide('devicePixelRatio', info.deviceScale);
  hide('scrollX', 0); hide('scrollY', 0); hide('pageXOffset', 0); hide('pageYOffset', 0);
  hide('screen', { width: info.width, height: info.height, availWidth: info.width, availHeight: info.height, colorDepth: 24, pixelDepth: 24 });
  hide('navigator', { userAgent: 'Mozilla/5.0 (vawe) HeadlessChrome/120.0', language: 'en-US', languages: ['en-US'], platform: 'Linux', hardwareConcurrency: 4, webdriver: false, onLine: true, maxTouchPoints: 0, vendor: 'Google Inc.' });
  hide('history', { length: 1, state: null, pushState() {}, replaceState() {}, back() {}, forward() {} });
  const mem = () => { const m = new Map(); return { getItem: (k) => (m.has(k) ? m.get(k) : null), setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k), clear: () => m.clear(), key: (i) => [...m.keys()][i] ?? null, get length() { return m.size; } }; };
  hide('localStorage', mem());
  hide('sessionStorage', mem());
  hide('matchMedia', (q) => {
    const query = String(q);
    const w = (re) => { const m = re.exec(query); return m ? Number(m[1]) : null; };
    const min = w(/min-width:\s*(\d+)px/), max = w(/max-width:\s*(\d+)px/);
    const matches = (min === null || info.width >= min) && (max === null || info.width <= max) && !/prefers-reduced-motion:\s*reduce|print/.test(query) && !/prefers-color-scheme:\s*light/.test(query);
    return { matches, media: query, onchange: null, addListener() {}, removeListener() {}, addEventListener() {}, removeEventListener() {}, dispatchEvent: () => true };
  });
  hide('scrollTo', () => {}); hide('scrollBy', () => {}); hide('scroll', () => {});
  hide('focus', () => {}); hide('blur', () => {}); hide('open', () => null); hide('close', () => {}); hide('alert', () => {}); hide('postMessage', () => {});
  hide('getSelection', () => document.getSelection());
  hide('visualViewport', { width: info.width, height: info.height, scale: 1, offsetLeft: 0, offsetTop: 0, addEventListener() {}, removeEventListener() {} });
  hide('CSS', { supports: () => true, escape: (s) => String(s).replace(/[^a-zA-Z0-9_-]/g, (c) => '\\' + c), registerProperty: (d) => ops.op_ve_unsupported('CSS.registerProperty', String(d?.name), 'not supported yet: use an @property rule') });
  hide('isSecureContext', true);
  hide('origin', 'null');
  hide('name', '');

  const marks = new Map();
  hide('performance', {
    now: () => ops.op_ve_timeline_time(), timeOrigin: 0,
    mark(n) { marks.set(n, ops.op_ve_timeline_time()); return { name: n, startTime: marks.get(n) }; },
    measure(n, a, b) { return { name: n, startTime: marks.get(a) ?? 0, duration: (marks.get(b) ?? ops.op_ve_timeline_time()) - (marks.get(a) ?? 0) }; },
    getEntriesByName: () => [], getEntriesByType: () => [], clearMarks() {}, clearMeasures() {}, toJSON: () => ({}),
  });
  let seed = 0x2545f491;
  Math.random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const RealDate = Date;
  const EPOCH = 1700000000000;
  hide('Date', class extends RealDate {
    constructor(...a) { if (a.length) super(...a); else super(EPOCH + ops.op_ve_timeline_time()); }
    static now() { return EPOCH + ops.op_ve_timeline_time(); }
  });
})();
