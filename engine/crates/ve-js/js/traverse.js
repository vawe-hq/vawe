// Walks over the page's nodes: TreeWalker, NodeIterator, the rendered text of an element, and what is painted at a point.
(() => {
  'use strict';
  const { ops, classes: { Node, Element, Document } } = __ve;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const method = (proto, name, fn) => Object.defineProperty(proto, name, { value: fn, writable: true, configurable: true, enumerable: false });

  // attachShadow is refused, so no node is ever a ShadowRoot.
  hide('ShadowRoot', class ShadowRoot { constructor() { throw new TypeError('Illegal constructor'); } });

  // ---- TreeWalker and NodeIterator ----
  const NodeFilter = Object.assign(function NodeFilter() { throw new TypeError('Illegal constructor'); }, {
    FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3, SHOW_ALL: 0xFFFFFFFF, SHOW_ELEMENT: 1, SHOW_ATTRIBUTE: 2, SHOW_TEXT: 4, SHOW_CDATA_SECTION: 8,
    SHOW_PROCESSING_INSTRUCTION: 64, SHOW_COMMENT: 128, SHOW_DOCUMENT: 256, SHOW_DOCUMENT_TYPE: 512, SHOW_DOCUMENT_FRAGMENT: 1024,
  });
  const { FILTER_ACCEPT, FILTER_REJECT, FILTER_SKIP } = NodeFilter;
  class Traversal {
    constructor(root, whatToShow, filter) { Object.assign(this, { root, whatToShow, filter }); }
    _verdict(node) {
      if (!((this.whatToShow >>> (node.nodeType - 1)) & 1)) return FILTER_SKIP;
      if (!this.filter) return FILTER_ACCEPT;
      const answer = typeof this.filter === 'function' ? this.filter(node) : this.filter.acceptNode(node);
      return answer === true ? FILTER_ACCEPT : Number(answer);
    }
  }
  class TreeWalker extends Traversal {
    constructor(...a) { super(...a); this.currentNode = this.root; }
    _to(node) { this.currentNode = node; return node; }
    parentNode() {
      for (let n = this.currentNode; n && n !== this.root;) {
        n = n.parentNode;
        if (n && this._verdict(n) === FILTER_ACCEPT) return this._to(n);
      }
      return null;
    }
    firstChild() { return this._child('firstChild', 'nextSibling'); }
    lastChild() { return this._child('lastChild', 'previousSibling'); }
    nextSibling() { return this._beside('nextSibling', 'firstChild'); }
    previousSibling() { return this._beside('previousSibling', 'lastChild'); }
    _child(first, beside) {
      let n = this.currentNode[first];
      while (n) {
        const verdict = this._verdict(n);
        if (verdict === FILTER_ACCEPT) return this._to(n);
        if (verdict === FILTER_SKIP && n[first]) { n = n[first]; continue; }
        while (n && !n[beside]) {
          const up = n.parentNode;
          if (!up || up === this.root || up === this.currentNode) return null;
          n = up;
        }
        n = n && n[beside];
      }
      return null;
    }
    _beside(beside, first) {
      let n = this.currentNode;
      if (n === this.root) return null;
      for (;;) {
        for (let s = n[beside]; s;) {
          const verdict = this._verdict(s);
          if (verdict === FILTER_ACCEPT) return this._to(s);
          n = s;
          s = verdict === FILTER_REJECT || !n[first] ? n[beside] : n[first];
        }
        n = n.parentNode;
        if (!n || n === this.root || this._verdict(n) === FILTER_ACCEPT) return null;
      }
    }
    nextNode() {
      let n = this.currentNode;
      let verdict = FILTER_ACCEPT;
      for (;;) {
        while (verdict !== FILTER_REJECT && n.firstChild) {
          n = n.firstChild;
          verdict = this._verdict(n);
          if (verdict === FILTER_ACCEPT) return this._to(n);
        }
        let next = null;
        for (let up = n; up && up !== this.root; up = up.parentNode) if ((next = up.nextSibling)) break;
        if (!next) return null;
        n = next;
        verdict = this._verdict(n);
        if (verdict === FILTER_ACCEPT) return this._to(n);
      }
    }
    previousNode() {
      let n = this.currentNode;
      while (n !== this.root) {
        for (let s = n.previousSibling; s; s = n.previousSibling) {
          n = s;
          let verdict = this._verdict(n);
          while (verdict !== FILTER_REJECT && n.lastChild) { n = n.lastChild; verdict = this._verdict(n); }
          if (verdict === FILTER_ACCEPT) return this._to(n);
        }
        if (n === this.root || !n.parentNode) return null;
        n = n.parentNode;
        if (this._verdict(n) === FILTER_ACCEPT) return this._to(n);
      }
      return null;
    }
  }
  const after = (node, root) => {
    if (node.firstChild) return node.firstChild;
    for (let n = node; n && n !== root; n = n.parentNode) if (n.nextSibling) return n.nextSibling;
    return null;
  };
  const before = (node, root) => {
    if (node === root) return null;
    let n = node.previousSibling;
    if (!n) return node.parentNode;
    while (n.lastChild) n = n.lastChild;
    return n;
  };
  class NodeIterator extends Traversal {
    constructor(...a) { super(...a); Object.assign(this, { referenceNode: this.root, pointerBeforeReferenceNode: true }); }
    nextNode() { return this._go(true); }
    previousNode() { return this._go(false); }
    detach() {}
    _go(forward) {
      let n = this.referenceNode, inFront = this.pointerBeforeReferenceNode;
      for (;;) {
        if (inFront === forward) inFront = !forward;
        else if (!(n = forward ? after(n, this.root) : before(n, this.root))) return null;
        if (this._verdict(n) === FILTER_ACCEPT) { Object.assign(this, { referenceNode: n, pointerBeforeReferenceNode: inFront }); return n; }
      }
    }
  }
  const traversal = (Kind) => (root, whatToShow = 0xFFFFFFFF, filter = null) => {
    if (!(root instanceof Node)) throw new TypeError("parameter 1 is not of type 'Node'.");
    return new Kind(root, whatToShow >>> 0, filter);
  };
  method(Document.prototype, 'createTreeWalker', traversal(TreeWalker));
  method(Document.prototype, 'createNodeIterator', traversal(NodeIterator));

  // ---- rendered text ----
  const styleOf = (el) => getComputedStyle(el);
  const rendered = (el) => { for (let e = el; e; e = e.parentElement) if (styleOf(e).display === 'none') return false; return el.isConnected; };
  const INLINE = /^(inline|inline-block|inline-flex|inline-grid|inline-table|contents|ruby|none)$/;
  const cased = (text, how) => how === 'uppercase' ? text.toUpperCase() : how === 'lowercase' ? text.toLowerCase()
    : how === 'capitalize' ? text.replace(/(^|[^\p{L}\p{N}'’])(\p{L})/gu, (_, a, b) => a + b.toUpperCase()) : text;
  const textRun = (node) => {
    const cs = styleOf(node.parentElement);
    if (cs.visibility !== 'visible') return [];
    const keepSpaces = /^(pre|pre-wrap|break-spaces)$/.test(cs.whiteSpace), keepBreaks = keepSpaces || cs.whiteSpace === 'pre-line';
    const raw = keepSpaces ? node.data : node.data.replace(keepBreaks ? /[ \t]*\n[ \t]*/g : /\s+/g, keepBreaks ? '\n' : ' ').replace(/[ \t]+/g, ' ');
    return [{ text: cased(raw, cs.textTransform), keepSpaces }];
  };
  const isBlock = (el, cs) => {
    if (el.parentElement && /flex|grid/.test(styleOf(el.parentElement).display)) return true;
    if (/^(absolute|fixed)$/.test(cs.position) || !!cs.cssFloat && cs.cssFloat !== 'none') return true;
    return !INLINE.test(cs.display) && !cs.display.startsWith('table-') || cs.display === 'table-caption';
  };
  const CELL_END = { 'table-cell': '\t', 'table-row': '\n' };
  const NO_TEXT = /^(SCRIPT|STYLE|CANVAS|IMG|VIDEO|AUDIO|IFRAME|TEXTAREA|INPUT)$/;
  // The parts of the text as laid out: strings, and numbers for the line breaks a block asks for around itself.
  const elementParts = (el) => {
    const cs = styleOf(el);
    if (cs.display === 'none' || NO_TEXT.test(el.tagName)) return [];
    if (el.tagName === 'BR') return [{ text: '\n', keepSpaces: true }];
    const breaks = el.tagName === 'P' ? [2] : isBlock(el, cs) ? [1] : [];
    const end = el.nextElementSibling && CELL_END[cs.display];
    return [...breaks, ...[...el.childNodes].flatMap(textParts), ...(end ? [{ text: end, keepSpaces: true }] : []), ...breaks];
  };
  const textParts = (node) => node.nodeType === 3 ? textRun(node) : node.nodeType === 1 ? elementParts(node) : [];
  const innerText = (el) => {
    if (!rendered(el)) return el.textContent;
    const parts = [...el.childNodes].flatMap(textParts);
    let out = '', breaks = 0;
    for (const part of parts) {
      if (typeof part === 'number') { breaks = Math.max(breaks, part); continue; }
      const lineStart = out === '' || breaks > 0 || /[\n\t ]$/.test(out);
      const text = !part.keepSpaces && lineStart ? part.text.replace(/^ +/, '') : part.text;
      if (!text) continue;
      if (breaks && out) out = out.replace(/ +$/, '') + '\n'.repeat(breaks);
      breaks = 0;
      if (text.startsWith('\n')) out = out.replace(/ +$/, '');
      out += text;
    }
    return parts.some((p) => p.keepSpaces && p.text !== '\n') ? out : out.replace(/ +$/, '');
  };
  Object.defineProperty(Element.prototype, 'innerText', {
    get() { return innerText(this); },
    set(v) {
      const lines = String(v).split(/\r\n|\r|\n/);
      this.replaceChildren(...lines.flatMap((line, i) => [...(i ? [document.createElement('br')] : []), ...(line ? [document.createTextNode(line)] : [])]));
    },
    configurable: true, enumerable: true,
  });

  method(Element.prototype, 'checkVisibility', function checkVisibility(options = {}) {
    if (!rendered(this)) return false;
    if ((options.opacityProperty || options.checkOpacity)) for (let e = this; e; e = e.parentElement) if (Number(styleOf(e).opacity) === 0) return false;
    return !((options.visibilityProperty || options.checkVisibilityCSS) && styleOf(this).visibility !== 'visible');
  });

  // ---- what is painted at a point ----
  // CSS 2.1 Appendix E and the properties that make a stacking context. A flex or grid item's z-index counts without a position.
  const stacks = (el, cs) => {
    if (!el.parentElement || /^(fixed|sticky)$/.test(cs.position)) return true;
    const item = /flex|grid/.test(styleOf(el.parentElement).display);
    if (cs.zIndex !== 'auto' && (cs.position !== 'static' || item)) return true;
    const set = (v) => !!v && v !== 'none';
    return Number(cs.opacity) < 1 || [cs.transform, cs.translate, cs.rotate, cs.scale, cs.filter, cs.backdropFilter, cs.perspective, cs.clipPath, cs.maskImage].some(set)
      || cs.isolation === 'isolate' || !!cs.mixBlendMode && cs.mixBlendMode !== 'normal' || cs.transformStyle === 'preserve-3d'
      || /transform|opacity|filter|translate|rotate|scale|perspective/.test(cs.willChange) || /paint|layout|strict|content/.test(cs.contain);
  };
  const paintKeys = () => {
    const keys = new Map();
    let order = 0;
    const walk = (el, context, layer) => {
      const cs = styleOf(el);
      if (cs.display === 'none') return;
      const at = order++;
      const own = stacks(el, cs);
      const z = cs.zIndex === 'auto' ? 0 : Number(cs.zIndex) || 0;
      const lifted = own || cs.position !== 'static';
      const key = lifted ? [...context, z < 0 ? z : z + 0.5, at] : [...layer, 0, at];
      keys.set(el, key);
      for (const c of el.children) walk(c, own ? key : context, lifted ? key : layer);
    };
    walk(document.documentElement, [], []);
    return keys;
  };
  const above = (a, b) => {
    for (let i = 0; i < Math.max(a.length, b.length); i++) {
      if (a[i] === undefined) return 1;
      if (b[i] === undefined) return -1;
      if (a[i] !== b[i]) return b[i] - a[i];
    }
    return 0;
  };
  const inQuad = (el, x, y) => {
    const q = ops.op_ve_client_quad(el._id);
    if (!q.length) return false;
    let side = 0;
    for (let i = 0; i < 4; i++) {
      const [ax, ay, bx, by] = [q[i * 2], q[i * 2 + 1], q[((i + 1) % 4) * 2], q[((i + 1) % 4) * 2 + 1]];
      const cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
      if (cross === 0) continue;
      if (side && Math.sign(cross) !== side) return false;
      side = Math.sign(cross);
    }
    return side !== 0;
  };
  const clippedAway = (el, x, y) => {
    let position = styleOf(el).position;
    for (let p = el.parentElement; p && p !== document.documentElement && p !== document.body; p = p.parentElement) {
      const cs = styleOf(p);
      const holds = position !== 'fixed' && (position !== 'absolute' || cs.position !== 'static') || cs.transform !== 'none';
      if (!holds) continue;
      if (cs.overflow !== 'visible' && !inQuad(p, x, y)) return true;
      position = cs.position;
    }
    return false;
  };
  const elementsFromPoint = (x, y) => {
    if (!(x >= 0 && y >= 0 && x <= innerWidth && y <= innerHeight)) return [];
    const hit = [...paintKeys()].filter(([el]) => {
      if (el === document.documentElement) return true;
      if (!inQuad(el, x, y)) return false;
      const cs = styleOf(el);
      return cs.pointerEvents !== 'none' && cs.visibility === 'visible' && !clippedAway(el, x, y);
    });
    return hit.sort((a, b) => above(a[1], b[1])).map(([el]) => el);
  };
  method(Document.prototype, 'elementsFromPoint', function (x, y) { return this === document ? elementsFromPoint(Number(x), Number(y)) : []; });
  method(Document.prototype, 'elementFromPoint', function (x, y) { return this.elementsFromPoint(x, y)[0] ?? null; });

  for (const [name, value] of Object.entries({ NodeFilter, TreeWalker, NodeIterator })) hide(name, value);
})();
