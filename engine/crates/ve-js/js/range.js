// Range: two boundary points in the page and the boxes between them.
(() => {
  'use strict';
  const { ops, wrap, classes: { Node, Document, DOMRect } } = __ve;
  const TEXT = 3, ELEMENT = 1;

  const lengthOf = (n) => (n.nodeType === TEXT || n.nodeType === 8 ? n.data.length : n.childNodes.length);
  const indexOf = (n) => Array.prototype.indexOf.call(n.parentNode.childNodes, n);
  const pathOf = (node, offset) => {
    const path = [offset];
    for (let n = node; n.parentNode; n = n.parentNode) path.unshift(indexOf(n));
    return path;
  };
  // Document order of two boundary points; a point inside a child comes after the point just before that child.
  const compare = (a, b) => {
    if (a.node === b.node) return a.offset - b.offset;
    const p = pathOf(a.node, a.offset), q = pathOf(b.node, b.offset);
    for (let i = 0; i < Math.min(p.length, q.length); i++) {
      if (p[i] !== q[i]) return p[i] - q[i];
    }
    return p.length - q.length;
  };
  const point = (node, offset) => {
    if (!(node instanceof Node)) throw new TypeError('parameter 1 is not of type Node');
    if (offset < 0 || offset > lengthOf(node)) throw new DOMException(`The offset ${offset} is larger than the node's length (${lengthOf(node)}).`, 'IndexSizeError');
    return { node, offset: Math.trunc(offset) };
  };
  const beside = (n, after) => {
    if (!n.parentNode) throw new DOMException('the given Node has no parent.', 'InvalidNodeTypeError');
    return { node: n.parentNode, offset: indexOf(n) + after };
  };
  const textBoxes = (n, from, to) => {
    const flat = ops.op_ve_text_rects(n._id, from, to), out = [];
    for (let i = 0; i < flat.length; i += 4) out.push(new DOMRect(flat[i], flat[i + 1], flat[i + 2], flat[i + 3]));
    // The layout has no box for the letters of an svg text, only for its element.
    return !out.length && n.parentElement instanceof SVGElement ? n.parentElement.getClientRects() : out;
  };

  class Range {
    constructor() { this._a = this._b = { node: document, offset: 0 }; }
    get startContainer() { return this._a.node; }
    get startOffset() { return this._a.offset; }
    get endContainer() { return this._b.node; }
    get endOffset() { return this._b.offset; }
    get collapsed() { return this._a.node === this._b.node && this._a.offset === this._b.offset; }
    get commonAncestorContainer() {
      let n = this._a.node;
      while (!n.contains(this._b.node)) n = n.parentNode;
      return n;
    }
    _start(p) { this._a = p; if (!p.node.isConnected || compare(p, this._b) > 0) this._b = p; }
    _end(p) { this._b = p; if (!p.node.isConnected || compare(this._a, p) > 0) this._a = p; }
    setStart(n, offset) { this._start(point(n, offset)); }
    setEnd(n, offset) { this._end(point(n, offset)); }
    setStartBefore(n) { this._start(beside(n, 0)); }
    setStartAfter(n) { this._start(beside(n, 1)); }
    setEndBefore(n) { this._end(beside(n, 0)); }
    setEndAfter(n) { this._end(beside(n, 1)); }
    selectNode(n) { this._a = beside(n, 0); this._b = beside(n, 1); }
    selectNodeContents(n) { this._a = point(n, 0); this._b = point(n, lengthOf(n)); }
    collapse(toStart = false) { if (toStart) this._b = this._a; else this._a = this._b; }
    cloneRange() { return Object.assign(new Range(), { _a: this._a, _b: this._b }); }
    detach() {}
    // Calls `text(node, from, to)` for the text in the range and `element(node)` for each element wholly in it whose parent is not.
    _walk(text, element) {
      const { _a: a, _b: b } = this;
      const visit = (n, parentIn) => {
        if (n.nodeType === TEXT) {
          const from = n === a.node ? a.offset : 0, to = n === b.node ? b.offset : n.data.length;
          const outside = compare({ node: n, offset: to }, a) < 0 || compare(b, { node: n, offset: from }) < 0;
          if (!outside) text(n, from, to);
          return;
        }
        const whole = parentIn || (n.parentNode && n !== a.node && n !== b.node && compare(a, beside(n, 0)) <= 0 && compare(beside(n, 1), b) <= 0);
        if (whole && !parentIn && n.nodeType === ELEMENT) element(n);
        for (const c of n.childNodes) visit(c, whole);
      };
      visit(this.commonAncestorContainer, false);
    }
    getClientRects() {
      const out = [];
      this._walk((n, from, to) => out.push(...textBoxes(n, from, to)), (e) => out.push(...e.getClientRects()));
      return out;
    }
    getBoundingClientRect() {
      const all = this.getClientRects(), drawn = all.filter((r) => r.width || r.height);
      if (!drawn.length) return all[0] ?? new DOMRect();
      const left = Math.min(...drawn.map((r) => r.left)), top = Math.min(...drawn.map((r) => r.top));
      return new DOMRect(left, top, Math.max(...drawn.map((r) => r.right)) - left, Math.max(...drawn.map((r) => r.bottom)) - top);
    }
    toString() {
      let s = '';
      this._walk((n, from, to) => { s += n.data.slice(from, to); }, () => {});
      return s;
    }
  }
  Object.assign(Range, { START_TO_START: 0, START_TO_END: 1, END_TO_END: 2, END_TO_START: 3 });

  Object.defineProperty(Document.prototype, 'createRange', { value() { return new Range(); }, writable: true, configurable: true, enumerable: false });
  Object.defineProperty(globalThis, 'Range', { value: Range, writable: true, configurable: true, enumerable: false });
})();
