// DOMPoint and DOMMatrix (Geometry Interfaces). `_m` holds the 16 values column by column: m11 m12 m13 m14 m21 ...
(() => {
  'use strict';
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const RAD = Math.PI / 180;
  const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  const FLAT = [2, 3, 6, 7, 8, 9, 11, 14];
  const from2D = ([a, b, c, d, e, f]) => [a, b, 0, 0, c, d, 0, 0, 0, 0, 1, 0, e, f, 0, 1];

  class DOMPointReadOnly {
    constructor(x = 0, y = 0, z = 0, w = 1) { Object.assign(this, { x, y, z, w }); }
    static fromPoint(p = {}) { return new this(p.x, p.y, p.z, p.w); }
    matrixTransform(m) { return DOMMatrixReadOnly.fromMatrix(m).transformPoint(this); }
    toJSON() { return { x: this.x, y: this.y, z: this.z, w: this.w }; }
  }
  class DOMPoint extends DOMPointReadOnly {}

  const times = (a, b) => {
    const out = new Array(16);
    for (let col = 0; col < 4; col++) for (let row = 0; row < 4; row++) {
      out[col * 4 + row] = a[row] * b[col * 4] + a[4 + row] * b[col * 4 + 1] + a[8 + row] * b[col * 4 + 2] + a[12 + row] * b[col * 4 + 3];
    }
    return out;
  };
  const translation = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
  const scaling = (x, y, z) => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1];
  const skewing = (x, y) => from2D([1, Math.tan(y * RAD), Math.tan(x * RAD), 1, 0, 0]);
  const rotation = (ax, ay, az, deg) => {
    const len = Math.hypot(ax, ay, az);
    if (!len) return IDENTITY;
    const [x, y, z] = [ax / len, ay / len, az / len];
    const c = Math.cos(deg * RAD), s = Math.sin(deg * RAD), t = 1 - c;
    return [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0, t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0, t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0, 0, 0, 0, 1];
  };
  // Gauss-Jordan with row pivots; null when the matrix has no inverse.
  const inverted = (m) => {
    const rows = [0, 1, 2, 3].map((r) => [m[r], m[4 + r], m[8 + r], m[12 + r], ...[0, 1, 2, 3].map((c) => (c === r ? 1 : 0))]);
    for (let col = 0; col < 4; col++) {
      let pivot = col;
      for (let r = col + 1; r < 4; r++) if (Math.abs(rows[r][col]) > Math.abs(rows[pivot][col])) pivot = r;
      if (!rows[pivot][col] || !Number.isFinite(rows[pivot][col])) return null;
      [rows[col], rows[pivot]] = [rows[pivot], rows[col]];
      const p = rows[col][col];
      rows[col] = rows[col].map((v) => v / p);
      for (let r = 0; r < 4; r++) if (r !== col) { const k = rows[r][col]; rows[r] = rows[r].map((v, i) => v - k * rows[col][i]); }
    }
    return Array.from({ length: 16 }, (_, i) => rows[i % 4][4 + Math.floor(i / 4)]);
  };

  // ---- the CSS transform list ----
  const syntax = (text) => new DOMException(`Failed to parse '${text}'.`, 'SyntaxError');
  const UNITS = { px: 1, in: 96, cm: 96 / 2.54, mm: 96 / 25.4, pt: 96 / 72, pc: 16, q: 96 / 101.6 };
  const TURNS = { deg: 1, rad: 180 / Math.PI, grad: 0.9, turn: 360 };
  const measure = (table) => (s) => {
    const m = /^([-+]?(?:\d+\.?\d*|\.\d+)(?:e[-+]?\d+)?)([a-z]*)$/i.exec(s);
    const unit = m && (m[2] ? table[m[2].toLowerCase()] : Number(m[1]) === 0 ? 1 : undefined);
    if (unit === undefined || unit === null) throw syntax(s);
    return Number(m[1]) * unit;
  };
  const length = measure(UNITS);
  const angle = measure(TURNS);
  const number = (s) => { const v = /%$/.test(s) ? Number(s.slice(0, -1)) / 100 : Number(s); if (s === '' || !Number.isFinite(v)) throw syntax(s); return v; };
  const FUNCTIONS = {
    matrix: { args: [6], flat: true, make: (a) => from2D(a.map(number)) },
    matrix3d: { args: [16], make: (a) => a.map(number) },
    translate: { args: [1, 2], flat: true, make: ([x, y = '0']) => translation(length(x), length(y), 0) },
    translatex: { args: [1], flat: true, make: ([x]) => translation(length(x), 0, 0) },
    translatey: { args: [1], flat: true, make: ([y]) => translation(0, length(y), 0) },
    translatez: { args: [1], make: ([z]) => translation(0, 0, length(z)) },
    translate3d: { args: [3], make: ([x, y, z]) => translation(length(x), length(y), length(z)) },
    scale: { args: [1, 2], flat: true, make: ([x, y = x]) => scaling(number(x), number(y), 1) },
    scalex: { args: [1], flat: true, make: ([x]) => scaling(number(x), 1, 1) },
    scaley: { args: [1], flat: true, make: ([y]) => scaling(1, number(y), 1) },
    scalez: { args: [1], make: ([z]) => scaling(1, 1, number(z)) },
    scale3d: { args: [3], make: ([x, y, z]) => scaling(number(x), number(y), number(z)) },
    rotate: { args: [1], flat: true, make: ([a]) => rotation(0, 0, 1, angle(a)) },
    rotatex: { args: [1], make: ([a]) => rotation(1, 0, 0, angle(a)) },
    rotatey: { args: [1], make: ([a]) => rotation(0, 1, 0, angle(a)) },
    rotatez: { args: [1], make: ([a]) => rotation(0, 0, 1, angle(a)) },
    rotate3d: { args: [4], make: ([x, y, z, a]) => rotation(number(x), number(y), number(z), angle(a)) },
    skew: { args: [1, 2], flat: true, make: ([x, y = '0']) => skewing(angle(x), angle(y)) },
    skewx: { args: [1], flat: true, make: ([x]) => skewing(angle(x), 0) },
    skewy: { args: [1], flat: true, make: ([y]) => skewing(0, angle(y)) },
    perspective: { args: [1], make: ([d]) => { const m = IDENTITY.slice(); if (d !== 'none') m[11] = -1 / Math.max(1, length(d)); return m; } },
  };
  const parse = (text) => {
    const list = String(text).trim();
    let m = IDENTITY, flat = true;
    if (list === '' || list === 'none') return { m, flat };
    const rest = list.replace(/([a-z0-9]+)\(([^()]*)\)\s*/gi, (_, name, body) => {
      const args = body.split(',').map((s) => s.trim());
      const fn = Object.hasOwn(FUNCTIONS, name.toLowerCase()) ? FUNCTIONS[name.toLowerCase()] : null;
      if (!fn || !fn.args.includes(args.length)) throw syntax(list);
      m = times(m, fn.make(args));
      flat = flat && !!fn.flat;
      return '';
    });
    if (rest) throw syntax(list);
    return { m, flat };
  };

  const fromInit = (init) => {
    if (init === undefined) return { m: IDENTITY, flat: true };
    if (typeof init === 'string') return parse(init);
    const v = Array.from(init, Number);
    if (v.length === 6) return { m: from2D(v), flat: true };
    if (v.length === 16) return { m: v, flat: false };
    throw new TypeError("Failed to construct 'DOMMatrix': The sequence must contain 6 elements for a 2D matrix or 16 elements for a 3D matrix.");
  };
  // DOMMatrixInit: a..f are other names of the 2D values, and is2D is worked out when it is not given.
  const fromDict = (o = {}) => {
    if (o._m) return { m: o._m, flat: o._flat };
    const m = IDENTITY.map((d, i) => { const v = o[`m${Math.floor(i / 4) + 1}${(i % 4) + 1}`]; return v === undefined ? d : Number(v); });
    for (const [name, i] of Object.entries(SHORT)) if (o[name] !== undefined) m[i] = Number(o[name]);
    return { m, flat: o.is2D ?? FLAT.every((i) => m[i] === 0) };
  };
  const SHORT = { a: 0, b: 1, c: 4, d: 5, e: 12, f: 13 };

  class DOMMatrixReadOnly {
    constructor(init) { this._set(fromInit(init)); }
    static fromMatrix(o) { return new this()._set(fromDict(o)); }
    static fromFloat32Array(a) { return new this(a); }
    static fromFloat64Array(a) { return new this(a); }
    _set({ m, flat }) {
      Object.defineProperty(this, '_m', { value: m.slice(), writable: true, configurable: true });
      Object.defineProperty(this, '_flat', { value: flat, writable: true, configurable: true });
      return this;
    }
    _then(m, flat) { return this._set({ m: times(this._m, m), flat: this._flat && flat }); }
    _copy() { return new DOMMatrix()._set({ m: this._m, flat: this._flat }); }
    get is2D() { return this._flat; }
    get isIdentity() { return this._m.every((v, i) => v === IDENTITY[i]); }
    multiply(o) { return this._copy().multiplySelf(o); }
    translate(x, y, z) { return this._copy().translateSelf(x, y, z); }
    scale(...a) { return this._copy().scaleSelf(...a); }
    scale3d(...a) { return this._copy().scale3dSelf(...a); }
    scaleNonUniform(x = 1, y = 1) { return this._copy().scaleSelf(x, y); }
    rotate(x, y, z) { return this._copy().rotateSelf(x, y, z); }
    rotateFromVector(x, y) { return this._copy().rotateFromVectorSelf(x, y); }
    rotateAxisAngle(x, y, z, a) { return this._copy().rotateAxisAngleSelf(x, y, z, a); }
    skewX(a) { return this._copy().skewXSelf(a); }
    skewY(a) { return this._copy().skewYSelf(a); }
    flipX() { return this._copy()._then(scaling(-1, 1, 1), true); }
    flipY() { return this._copy()._then(scaling(1, -1, 1), true); }
    inverse() { return this._copy().invertSelf(); }
    transformPoint(p = {}) {
      const { x = 0, y = 0, z = 0, w = 1 } = p;
      const m = this._m;
      return new DOMPoint(...[0, 1, 2, 3].map((r) => m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r] * w));
    }
    toFloat32Array() { return Float32Array.from(this._m); }
    toFloat64Array() { return Float64Array.from(this._m); }
    toString() {
      if (!this._m.every(Number.isFinite)) throw new DOMException('The matrix has a value that is not finite.', 'InvalidStateError');
      return this._flat ? `matrix(${Object.values(SHORT).map((i) => this._m[i]).join(', ')})` : `matrix3d(${this._m.join(', ')})`;
    }
    toJSON() {
      const out = {};
      for (const name of Object.keys(SHORT)) out[name] = this[name];
      this._m.forEach((v, i) => { out[`m${Math.floor(i / 4) + 1}${(i % 4) + 1}`] = v; });
      return Object.assign(out, { is2D: this.is2D, isIdentity: this.isIdentity });
    }
  }
  class DOMMatrix extends DOMMatrixReadOnly {
    multiplySelf(o) { const { m, flat } = fromDict(o); return this._then(m, flat); }
    preMultiplySelf(o) { const { m, flat } = fromDict(o); return this._set({ m: times(m, this._m), flat: this._flat && flat }); }
    translateSelf(x = 0, y = 0, z = 0) { return this._then(translation(x, y, z), z === 0); }
    scaleSelf(x = 1, y = x, z = 1, ox = 0, oy = 0, oz = 0) {
      return this.translateSelf(ox, oy, oz)._then(scaling(x, y, z), z === 1).translateSelf(-ox, -oy, -oz);
    }
    scale3dSelf(s = 1, ox = 0, oy = 0, oz = 0) { return this.scaleSelf(s, s, s, ox, oy, oz); }
    rotateSelf(x = 0, y, z) {
      if (y === undefined && z === undefined) return this._then(rotation(0, 0, 1, x), true);
      const flat = !x && !y;
      return this._then(rotation(0, 0, 1, z ?? 0), true)._then(rotation(0, 1, 0, y ?? 0), flat)._then(rotation(1, 0, 0, x), flat);
    }
    rotateFromVectorSelf(x = 0, y = 0) { return this._then(rotation(0, 0, 1, x || y ? Math.atan2(y, x) / RAD : 0), true); }
    rotateAxisAngleSelf(x = 0, y = 0, z = 0, a = 0) { return this._then(rotation(x, y, z, a), !x && !y); }
    skewXSelf(a = 0) { return this._then(skewing(a, 0), true); }
    skewYSelf(a = 0) { return this._then(skewing(0, a), true); }
    invertSelf() { const m = inverted(this._m); return this._set(m ? { m, flat: this._flat } : { m: new Array(16).fill(NaN), flat: false }); }
    setMatrixValue(text) { return this._set(parse(text)); }
  }
  const field = (name, i) => {
    const read = { get() { return this._m[i]; }, enumerable: true, configurable: true };
    Object.defineProperty(DOMMatrixReadOnly.prototype, name, read);
    Object.defineProperty(DOMMatrix.prototype, name, { ...read, set(v) { this._m[i] = Number(v); if (FLAT.includes(i) && Number(v) !== 0) this._flat = false; if ((i === 10 || i === 15) && Number(v) !== 1) this._flat = false; } });
  };
  IDENTITY.forEach((_, i) => field(`m${Math.floor(i / 4) + 1}${(i % 4) + 1}`, i));
  for (const [name, i] of Object.entries(SHORT)) field(name, i);

  for (const [name, value] of Object.entries({ DOMPointReadOnly, DOMPoint, DOMMatrixReadOnly, DOMMatrix, WebKitCSSMatrix: DOMMatrix })) hide(name, value);
})();
