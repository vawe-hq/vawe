// Web platform pieces that need no DOM: console, errors, real timers, URL, text coding, small helpers.
// The "real" timers here run on a virtual real clock that jumps to the next due timer, so no wall clock is read.
(() => {
  'use strict';
  const core = Deno.core;
  const ops = core.ops;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  Object.defineProperty(g, '__ve', { value: { ops, core }, enumerable: false, configurable: true });
  for (const n of ['window', 'self', 'top', 'parent', 'frames', 'globalThis']) hide(n, g);

  const show = (a) => {
    if (typeof a === 'string') return a;
    if (a instanceof Error) return a.stack || `${a.name}: ${a.message}`;
    try { return typeof a === 'object' && a !== null ? JSON.stringify(a) : String(a); } catch { return String(a); }
  };
  const level = (name) => (...args) => ops.op_ve_console(name, args.map(show).join(' '));
  const none = () => {};
  hide('console', {
    log: level('log'), info: level('info'), warn: level('warn'), error: level('error'), debug: level('debug'), trace: level('trace'),
    dir: level('log'), table: level('log'), assert(ok, ...a) { if (!ok) level('error')('Assertion failed:', ...a); },
    group: none, groupEnd: none, groupCollapsed: none, time: none, timeEnd: none, timeLog: none, count: none, countReset: none, clear: none,
  });
  const reportError = (e) => ops.op_ve_report_error(String((e && e.stack) || e));
  hide('reportError', reportError);

  const CODES = { IndexSizeError: 1, HierarchyRequestError: 3, InvalidCharacterError: 5, NotFoundError: 8, NotSupportedError: 9, InvalidStateError: 11, SyntaxError: 12, AbortError: 20, TimeoutError: 23, DataCloneError: 25 };
  class DOMException extends Error {
    constructor(message = '', name = 'Error') {
      super(message);
      Object.defineProperty(this, 'name', { value: name, configurable: true, writable: true });
      this.code = CODES[name] || 0;
    }
  }
  hide('DOMException', DOMException);
  // Ops raise DOM errors as "Name: message".
  g.__ve.rethrow = (e) => {
    const m = e && /^([A-Za-z]+Error): ([\s\S]*)$/.exec(e.message || '');
    if (m && CODES[m[1]]) throw new DOMException(m[2], m[1]);
    throw e;
  };

  // ---- real timers on a virtual real clock ----
  let realNow = 0, seq = 0, steps = 0, pumping = false;
  const queue = [];
  const pump = () => {
    if (pumping || queue.length === 0) return;
    pumping = true;
    ops.op_ve_yield().then(step);
  };
  const step = () => {
    pumping = false;
    if (++steps > 400000) { queue.length = 0; reportError('real timer loop never ended (a page that waits on a timer forever)'); return; }
    let best = 0;
    for (let i = 1; i < queue.length; i++) if (queue[i].at < queue[best].at || (queue[i].at === queue[best].at && queue[i].id < queue[best].id)) best = i;
    const t = queue.splice(best, 1)[0];
    if (t) {
      realNow = Math.max(realNow, t.at);
      try { t.cb(...t.args); } catch (e) { reportError(e); }
    }
    pump();
  };
  hide('setTimeout', (cb, delay = 0, ...args) => {
    if (typeof cb !== 'function') return 0;
    const id = ++seq;
    queue.push({ id, at: realNow + Math.max(0, Number(delay) || 0), cb, args });
    pump();
    return id;
  });
  hide('clearTimeout', (id) => { const i = queue.findIndex((t) => t.id === id); if (i >= 0) queue.splice(i, 1); });
  // Page scripts may replace the global timers (page-clock does); the shims keep these.
  g.__ve.setTimeout = g.setTimeout;
  hide('setInterval', g.setTimeout);
  hide('clearInterval', g.clearTimeout);
  hide('requestAnimationFrame', (cb) => g.setTimeout(() => cb(realNow), 16));
  hide('cancelAnimationFrame', g.clearTimeout);
  hide('requestIdleCallback', (cb) => g.setTimeout(() => cb({ didTimeout: false, timeRemaining: () => 50 }), 1));
  hide('cancelIdleCallback', g.clearTimeout);

  hide('structuredClone', function clone(v, seen = new Map()) {
    if (v === null || typeof v !== 'object') return v;
    if (seen.has(v)) return seen.get(v);
    if (v instanceof Date) return new Date(v.getTime());
    if (Array.isArray(v)) { const a = []; seen.set(v, a); v.forEach((x, i) => { a[i] = clone(x, seen); }); return a; }
    if (ArrayBuffer.isView(v)) return new v.constructor(v);
    if (v instanceof Map) { const m = new Map(); seen.set(v, m); v.forEach((x, k) => m.set(clone(k, seen), clone(x, seen))); return m; }
    if (v instanceof Set) { const s = new Set(); seen.set(v, s); v.forEach((x) => s.add(clone(x, seen))); return s; }
    const o = {}; seen.set(v, o);
    for (const k of Object.keys(v)) o[k] = clone(v[k], seen);
    return o;
  });

  // ---- text ----
  hide('TextEncoder', class TextEncoder { get encoding() { return 'utf-8'; } encode(s = '') { return core.encode(String(s)); } });
  hide('TextDecoder', class TextDecoder { constructor(label = 'utf-8') { this.encoding = String(label).toLowerCase(); } decode(b) { return b === undefined ? '' : core.decode(b instanceof Uint8Array ? b : new Uint8Array(b.buffer || b)); } });
  const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  hide('btoa', (s) => {
    s = String(s); let o = '';
    for (let i = 0; i < s.length; i += 3) {
      const a = s.charCodeAt(i), b = s.charCodeAt(i + 1), c = s.charCodeAt(i + 2);
      o += B64[a >> 2] + B64[((a & 3) << 4) | (b >> 4 || 0)] + (i + 1 < s.length ? B64[((b & 15) << 2) | (c >> 6 || 0)] : '=') + (i + 2 < s.length ? B64[c & 63] : '=');
    }
    return o;
  });
  hide('atob', (s) => {
    s = String(s).replace(/[\s=]+/g, ''); let o = '';
    for (let i = 0, bits = 0, n = 0; i < s.length; i++) {
      bits = (bits << 6) | B64.indexOf(s[i]); n += 6;
      if (n >= 8) { n -= 8; o += String.fromCharCode((bits >> n) & 255); }
    }
    return o;
  });

  // ---- URL ----
  const resolvePath = (base, rel) => {
    const out = [];
    for (const seg of (rel.startsWith('/') ? rel : base.replace(/[^/]*$/, '') + rel).split('/')) {
      if (seg === '..') out.pop(); else if (seg !== '.') out.push(seg);
    }
    const p = out.join('/');
    return p.startsWith('/') ? p : '/' + p;
  };
  class URLSearchParams {
    constructor(init = '') {
      this._l = [];
      if (typeof init === 'string') {
        for (const part of init.replace(/^\?/, '').split('&')) if (part) { const [k, v = ''] = part.split('='); this._l.push([decodeURIComponent(k.replace(/\+/g, ' ')), decodeURIComponent(v.replace(/\+/g, ' '))]); }
      } else if (init) for (const [k, v] of (Array.isArray(init) ? init : Object.entries(init))) this._l.push([String(k), String(v)]);
    }
    get(k) { const e = this._l.find((x) => x[0] === k); return e ? e[1] : null; }
    getAll(k) { return this._l.filter((x) => x[0] === k).map((x) => x[1]); }
    has(k) { return this._l.some((x) => x[0] === k); }
    set(k, v) { const i = this._l.findIndex((x) => x[0] === k); if (i < 0) this._l.push([k, String(v)]); else { this._l[i][1] = String(v); this._l = this._l.filter((x, j) => x[0] !== k || j === i); } }
    append(k, v) { this._l.push([String(k), String(v)]); }
    delete(k) { this._l = this._l.filter((x) => x[0] !== k); }
    forEach(f) { this._l.forEach(([k, v]) => f(v, k, this)); }
    entries() { return this._l.map((x) => [...x])[Symbol.iterator](); }
    keys() { return this._l.map((x) => x[0])[Symbol.iterator](); }
    values() { return this._l.map((x) => x[1])[Symbol.iterator](); }
    [Symbol.iterator]() { return this.entries(); }
    toString() { return this._l.map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(v)}`).join('&'); }
  }
  const ABSOLUTE = /^([a-zA-Z][a-zA-Z0-9+.-]*:)(\/\/([^/?#]*))?([^?#]*)(\?[^#]*)?(#.*)?$/;
  const parseRelative = (url, base) => {
    if (base === undefined) throw new TypeError(`Invalid URL: ${url}`);
    const b = new URL(base);
    if (url.startsWith('//')) return ABSOLUTE.exec(b.protocol + url);
    const r = /^([^?#]*)(\?[^#]*)?(#.*)?$/.exec(url);
    const path = r[1] === '' ? b.pathname : resolvePath(b.pathname, r[1]);
    const authority = b.host || b.protocol === 'file:' ? '//' : undefined;
    return [null, b.protocol, authority, b.host, path, r[2] ?? (r[1] === '' ? b.search : ''), r[3] ?? ''];
  };
  class URL {
    constructor(url, base) {
      url = String(url);
      const m = ABSOLUTE.exec(url) || parseRelative(url, base);
      this.protocol = m[1].toLowerCase();
      this.host = m[3] || '';
      this.hostname = this.host.replace(/:\d+$/, '');
      this.port = (/:(\d+)$/.exec(this.host) || [])[1] || '';
      this.pathname = m[4] ? resolvePath('/', m[4]) : (m[2] ? '/' : '');
      this.search = m[5] && m[5] !== '?' ? m[5] : '';
      this.hash = m[6] && m[6] !== '#' ? m[6] : '';
      this.searchParams = new URLSearchParams(this.search);
      this.origin = this.protocol === 'file:' ? 'null' : `${this.protocol}//${this.host}`;
    }
    get href() { const s = this.searchParams.toString(); return `${this.protocol}${this.host || this.protocol === 'file:' ? '//' : ''}${this.host}${this.pathname}${s ? '?' + s : this.search}${this.hash}`; }
    toString() { return this.href; }
    toJSON() { return this.href; }
    static createObjectURL() { return `blob:ve/${++seq}`; }
    static revokeObjectURL() {}
  }
  hide('URL', URL);
  hide('URLSearchParams', URLSearchParams);

  const bytesOf = (p) => {
    if (p && p._bytes instanceof Uint8Array) return p._bytes;
    if (ArrayBuffer.isView(p)) return new Uint8Array(p.buffer, p.byteOffset, p.byteLength);
    if (p instanceof ArrayBuffer) return new Uint8Array(p);
    return core.encode(String(p));
  };
  class Blob {
    constructor(parts = [], opts = {}) {
      const chunks = [...parts].map(bytesOf);
      const all = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
      let at = 0;
      for (const c of chunks) { all.set(c, at); at += c.length; }
      Object.defineProperty(this, '_bytes', { value: all, writable: true });
      this.type = /^[\x20-\x7e]*$/.test(opts.type || '') ? String(opts.type || '').toLowerCase() : '';
    }
    get size() { return this._bytes.length; }
    async text() { return core.decode(this._bytes); }
    async arrayBuffer() { return this._bytes.slice().buffer; }
    async bytes() { return this._bytes.slice(); }
    slice(start = 0, end = this.size, type = '') { const b = new Blob([], { type }); b._bytes = this._bytes.slice(start, end); return b; }
  }
  hide('Blob', Blob);
  hide('File', class File extends Blob { constructor(parts, name, opts = {}) { super(parts, opts); this.name = String(name); this.lastModified = opts.lastModified ?? 0; } });
  const base64 = (bytes) => {
    let o = '';
    for (let i = 0; i < bytes.length; i += 3) {
      const n = (bytes[i] << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
      o += B64[n >> 18] + B64[(n >> 12) & 63] + (i + 1 < bytes.length ? B64[(n >> 6) & 63] : '=') + (i + 2 < bytes.length ? B64[n & 63] : '=');
    }
    return o;
  };
  Object.defineProperty(__ve, 'base64', { value: base64 });
  const MIME = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', avif: 'image/avif', svg: 'image/svg+xml',
    woff2: 'font/woff2', woff: 'font/woff', ttf: 'font/ttf', otf: 'font/otf', css: 'text/css', js: 'text/javascript', mjs: 'text/javascript',
    json: 'application/json', html: 'text/html', txt: 'text/plain', mp4: 'video/mp4', webm: 'video/webm', mp3: 'audio/mpeg', wav: 'audio/wav' };

  hide('AbortController', class AbortController {
    constructor() { this.signal = { aborted: false, reason: undefined, _l: [], addEventListener(t, f) { this._l.push(f); }, removeEventListener() {}, throwIfAborted() { if (this.aborted) throw this.reason; } }; }
    abort(reason = new DOMException('This operation was aborted', 'AbortError')) { if (this.signal.aborted) return; this.signal.aborted = true; this.signal.reason = reason; this.signal._l.forEach((f) => f({ type: 'abort' })); }
  });

  class Headers { constructor(init = {}) { this._m = new Map(Object.entries(init).map(([k, v]) => [k.toLowerCase(), String(v)])); } get(k) { return this._m.get(k.toLowerCase()) ?? null; } has(k) { return this._m.has(k.toLowerCase()); } set(k, v) { this._m.set(k.toLowerCase(), String(v)); } }
  class Response {
    constructor(body = null, init = {}) { this._body = body; this.status = init.status ?? 200; this.statusText = init.statusText || ''; this.ok = this.status >= 200 && this.status < 300; this.headers = new Headers(init.headers); this.url = init.url || ''; this.bodyUsed = false; }
    async arrayBuffer() { const b = this._body; if (b == null) return new ArrayBuffer(0); if (typeof b === 'string') return core.encode(b).buffer; return (b.buffer || b).slice(0); }
    async text() { const b = this._body; return b == null ? '' : typeof b === 'string' ? b : core.decode(new Uint8Array(b.buffer || b)); }
    async json() { return JSON.parse(await this.text()); }
    async blob() { return new g.Blob([await this.arrayBuffer()], { type: this.headers.get('content-type') || '' }); }
    clone() { return new Response(this._body, this); }
  }
  hide('Headers', Headers);
  hide('Response', Response);
  hide('Request', class Request { constructor(url, init = {}) { this.url = String(url); this.method = init.method || 'GET'; } });
  hide('fetch', async (input, init) => {
    const url = String((input && input.url) || input);
    if (/^(https?:|data:|blob:)/.test(url)) throw new TypeError(`Failed to fetch: ${url} (no network in the renderer)`);
    const ext = (/\.([a-z0-9]+)(?:[?#].*)?$/i.exec(url) || [])[1]?.toLowerCase();
    const headers = MIME[ext] ? { 'content-type': MIME[ext] } : {};
    try { return new Response(ops.op_ve_read_file(url), { status: 200, url, headers }); } catch (e) { throw new TypeError(`Failed to fetch: ${url}`); }
  });

  hide('crypto', {
    getRandomValues(a) { for (let i = 0; i < a.length; i++) a[i] = Math.floor(Math.random() * 256 ** (a.BYTES_PER_ELEMENT || 1)); return a; },
    randomUUID() { const h = () => Math.floor(Math.random() * 65536).toString(16).padStart(4, '0'); return `${h()}${h()}-${h()}-4${h().slice(1)}-a${h().slice(1)}-${h()}${h()}${h()}`; },
    subtle: {},
  });
})();
