// The DOM: events, nodes, elements, inline style, computed style, document, window. Nodes are thin wrappers over ids in the Rust arena.
(() => {
  'use strict';
  const { ops } = __ve;
  const g = globalThis;
  const hide = (name, value) => Object.defineProperty(g, name, { value, writable: true, configurable: true, enumerable: false });
  const method = (proto, name, fn) => Object.defineProperty(proto, name, { value: fn, writable: true, configurable: true, enumerable: false });
  const accessor = (proto, name, get, set) => Object.defineProperty(proto, name, { get, set, configurable: true, enumerable: true });

  // ---- events ----
  class Event {
    constructor(type, init = {}) {
      this.type = String(type);
      this.bubbles = !!init.bubbles;
      this.cancelable = !!init.cancelable;
      this.composed = !!init.composed;
      this.defaultPrevented = false;
      this.target = null;
      this.currentTarget = null;
      this.eventPhase = 0;
      this.isTrusted = false;
      this.timeStamp = typeof performance === 'object' ? performance.now() : 0;
    }
    preventDefault() { if (this.cancelable) this.defaultPrevented = true; }
    stopPropagation() { this._stop = true; }
    stopImmediatePropagation() { this._stop = true; this._stopNow = true; }
    composedPath() { return this._path || []; }
  }
  class CustomEvent extends Event { constructor(type, init = {}) { super(type, init); this.detail = init.detail ?? null; } }
  class UIEvent extends Event { constructor(type, init = {}) { super(type, init); this.detail = init.detail ?? 0; this.view = init.view ?? null; } }
  class MouseEvent extends UIEvent { constructor(type, init = {}) { super(type, init); Object.assign(this, { clientX: 0, clientY: 0, button: 0, buttons: 0 }, init); } }
  class KeyboardEvent extends UIEvent { constructor(type, init = {}) { super(type, init); Object.assign(this, { key: '', code: '' }, init); } }
  class ErrorEvent extends Event { constructor(type, init = {}) { super(type, init); Object.assign(this, { message: '', error: null }, init); } }

  const fire = (target, ev) => {
    const list = target._listeners && target._listeners.get(ev.type);
    const inline = target['on' + ev.type];
    ev.currentTarget = target;
    const calls = list ? list.slice() : [];
    if (typeof inline === 'function') calls.unshift({ fn: inline });
    for (const l of calls) {
      if (l.once) target.removeEventListener(ev.type, l.fn);
      try { if (typeof l.fn === 'function') l.fn.call(target, ev); else l.fn.handleEvent(ev); } catch (e) { reportError(e); }
      if (ev._stopNow) return;
    }
  };

  class EventTarget {
    addEventListener(type, fn, opts) {
      if (!fn) return;
      if (!this._listeners) Object.defineProperty(this, '_listeners', { value: new Map(), configurable: true });
      let list = this._listeners.get(type);
      if (!list) this._listeners.set(type, (list = []));
      if (list.some((l) => l.fn === fn)) return;
      list.push({ fn, once: !!(opts && typeof opts === 'object' && opts.once) });
    }
    removeEventListener(type, fn) {
      const list = this._listeners && this._listeners.get(type);
      if (!list) return;
      const i = list.findIndex((l) => l.fn === fn);
      if (i >= 0) list.splice(i, 1);
    }
    dispatchEvent(ev) {
      ev.target = ev.target || this;
      const path = this._eventPath();
      ev._path = path;
      for (const t of path) {
        fire(t, ev);
        if (ev._stop || !ev.bubbles) break;
      }
      return !ev.defaultPrevented;
    }
    _eventPath() { return [this]; }
  }
  for (const m of ['addEventListener', 'removeEventListener', 'dispatchEvent']) hide(m, (...a) => EventTarget.prototype[m].apply(g, a));
  Object.defineProperty(g, '_eventPath', { value() { return [g]; }, configurable: true });

  // ---- nodes ----
  const wrappers = new Map();
  const CLASS_BY_TAG = {};
  const wrap = (id) => {
    if (id < 0 || id === null || id === undefined) return null;
    let w = wrappers.get(id);
    if (w) return w;
    const [kind, tag, ns] = JSON.parse(ops.op_ve_node_meta(id));
    let proto = Text;
    if (tag === '#fragment') { proto = DocumentFragment; } else if (kind === 9) proto = HTMLDocument;
    else if (kind === 1) proto = ns === 1 ? (tag === 'svg' ? SVGSVGElement : SVGElement) : (CLASS_BY_TAG[tag] || HTMLElement);
    else if (kind === 8) proto = Comment;
    w = Object.create(proto.prototype);
    Object.defineProperties(w, { _id: { value: id }, _kind: { value: tag === '#fragment' ? 11 : kind } });
    wrappers.set(id, w);
    return w;
  };
  const idOf = (n) => {
    if (n && typeof n._id === 'number') return n._id;
    throw new TypeError("Failed to execute on 'Node': parameter is not of type 'Node'.");
  };
  const toNode = (x) => (x !== null && typeof x === 'object' && typeof x._id === 'number' ? x : document.createTextNode(String(x)));

  const insert = (parent, child, ref) => {
    const refId = ref ? idOf(ref) : -1;
    if (child._kind === 11) { for (const c of child.childNodes) ops.op_ve_insert_before(parent._id, c._id, refId); return; }
    ops.op_ve_insert_before(parent._id, idOf(child), refId);
  };

  class Node extends EventTarget {
    get nodeType() { return this._kind; }
    get nodeName() { return this._kind === 1 ? this.tagName : ({ 3: '#text', 8: '#comment', 9: '#document', 11: '#document-fragment' })[this._kind]; }
    get ownerDocument() { return this._kind === 9 ? null : wrap(ops.op_ve_owner_document(this._id)); }
    get parentNode() { return wrap(ops.op_ve_parent(this._id)); }
    get parentElement() { const p = this.parentNode; return p && p._kind === 1 ? p : null; }
    get childNodes() { return NodeList.from(ops.op_ve_children(this._id).map(wrap)); }
    get firstChild() { const c = ops.op_ve_children(this._id); return c.length ? wrap(c[0]) : null; }
    get lastChild() { const c = ops.op_ve_children(this._id); return c.length ? wrap(c[c.length - 1]) : null; }
    get nextSibling() { return this._sibling(1); }
    get previousSibling() { return this._sibling(-1); }
    get isConnected() { return ops.op_ve_is_connected(this._id); }
    get textContent() { return this._kind === 9 ? null : ops.op_ve_text_content(this._id); }
    set textContent(v) { ops.op_ve_set_text_content(this._id, v == null ? '' : String(v)); }
    get nodeValue() { return this._kind === 3 || this._kind === 8 ? ops.op_ve_text_content(this._id) : null; }
    set nodeValue(v) { if (this._kind === 3 || this._kind === 8) ops.op_ve_set_text_content(this._id, String(v)); }
    _sibling(dir) {
      const p = this.parentNode;
      if (!p) return null;
      const kids = ops.op_ve_children(p._id);
      const i = kids.indexOf(this._id) + dir;
      return i >= 0 && i < kids.length ? wrap(kids[i]) : null;
    }
    _eventPath() {
      const path = [];
      for (let n = this; n; n = n.parentNode) path.push(n);
      if (path[path.length - 1] === document) path.push(g);
      return path;
    }
    hasChildNodes() { return ops.op_ve_children(this._id).length > 0; }
    appendChild(child) { insert(this, child, null); return child; }
    insertBefore(child, ref) { insert(this, child, ref); return child; }
    removeChild(child) {
      if (child.parentNode !== this) throw new DOMException('The node to be removed is not a child of this node.', 'NotFoundError');
      ops.op_ve_remove(child._id);
      return child;
    }
    replaceChild(next, old) { insert(this, next, old); this.removeChild(old); return old; }
    contains(other) { for (let n = other; n; n = n.parentNode) if (n === this) return true; return false; }
    cloneNode(deep = false) { return wrap(ops.op_ve_clone(this._id, !!deep)); }
    getRootNode() { let n = this; while (n.parentNode) n = n.parentNode; return n; }
    isSameNode(o) { return this === o; }
    isEqualNode(o) { return this === o || (!!o && ops.op_ve_serialize(this._id, true) === ops.op_ve_serialize(o._id, true)); }
    normalize() {}
    compareDocumentPosition(o) { return this === o ? 0 : this.contains(o) ? 20 : o.contains(this) ? 10 : 4; }
  }
  Object.assign(Node, { ELEMENT_NODE: 1, TEXT_NODE: 3, COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_FRAGMENT_NODE: 11 });

  class NodeList extends Array { item(i) { return this[i] ?? null; } }
  class HTMLCollection extends NodeList { namedItem(n) { return this.find((e) => e.id === n || e.getAttribute('name') === n) ?? null; } }

  class CharacterData extends Node {
    get data() { return ops.op_ve_text_content(this._id); }
    set data(v) { ops.op_ve_set_text_content(this._id, String(v)); }
    get length() { return this.data.length; }
    get wholeText() { return this.data; }
    remove() { ops.op_ve_remove(this._id); }
    before(...n) { const p = this.parentNode; if (p) for (const x of n) insert(p, toNode(x), this); }
    after(...n) { const p = this.parentNode; const next = this.nextSibling; if (p) for (const x of n) insert(p, toNode(x), next); }
    replaceWith(...n) { this.before(...n); this.remove(); }
  }
  class Text extends CharacterData {}
  class Comment extends CharacterData {}
  class DocumentFragment extends Node {
    querySelector(s) { return queryOne(this._id, s); }
    querySelectorAll(s) { return queryAll(this._id, s); }
    get children() { return elementsOf(this._id); }
    getElementById(id) { return queryOne(this._id, `#${id}`); }
    append(...n) { appendAll(this, n); }
    prepend(...n) { prependAll(this, n); }
    replaceChildren(...n) { this.textContent = ''; appendAll(this, n); }
  }

  const queryAll = (scope, selector) => {
    try { return NodeList.from(ops.op_ve_query_all(scope, String(selector)).map(wrap)); } catch (e) { return __ve.rethrow(e); }
  };
  const queryOne = (scope, selector) => queryAll(scope, selector)[0] ?? null;
  const elementsOf = (id) => HTMLCollection.from(ops.op_ve_children(id).map(wrap).filter((n) => n._kind === 1));
  const appendAll = (parent, items) => { for (const x of items) insert(parent, toNode(x), null); };
  const prependAll = (parent, items) => {
    const first = parent.firstChild;
    for (const x of items) insert(parent, toNode(x), first);
  };

  // ---- style declarations ----
  const KNOWN = new Set(('opacity color background background-color background-image background-clip transform transform-origin translate rotate scale filter clip-path mask ' +
    'width height min-width min-height max-width max-height top left right bottom position display visibility overflow z-index margin padding border border-radius ' +
    'font font-family font-size font-weight font-style line-height letter-spacing text-align text-transform white-space box-shadow mix-blend-mode isolation ' +
    'flex flex-direction align-items justify-content gap grid pointer-events cursor fill stroke stroke-width object-fit will-change contain animation transition inset').split(' '));
  const cssName = (p) => {
    if (p === 'cssFloat') return 'float';
    if (p.startsWith('--')) return p;
    return p.replace(/^(webkit|moz|ms)(?=[A-Z])/, '-$1').replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());
  };

  class CSSStyleDeclaration {
    constructor(read, write, names) { Object.defineProperties(this, { _read: { value: read }, _write: { value: write }, _names: { value: names } }); }
    getPropertyValue(n) { return this._read(cssName(String(n))); }
    getPropertyPriority(n) { return this._priority ? this._priority(cssName(String(n))) : ''; }
    setProperty(n, v, priority = '') {
      if (!this._write) return;
      this._write(cssName(String(n)), v == null ? '' : String(v), priority === 'important');
    }
    removeProperty(n) { const old = this.getPropertyValue(n); this.setProperty(n, ''); return old; }
    item(i) { return this._names()[i] ?? ''; }
    get length() { return this._names().length; }
    get cssText() { return this._names().map((n) => `${n}: ${this.getPropertyValue(n)};`).join(' '); }
    set cssText(t) { if (this._setText) this._setText(String(t)); }
    [Symbol.iterator]() { return this._names()[Symbol.iterator](); }
  }
  const styleProxy = (decl) => new Proxy(decl, {
    get(t, p) {
      if (typeof p === 'symbol' || p in t) return Reflect.get(t, p, t);
      return /^\d+$/.test(p) ? t.item(Number(p)) : t.getPropertyValue(cssName(p));
    },
    set(t, p, v) { if (typeof p === 'symbol' || p in t) return Reflect.set(t, p, v, t); t.setProperty(cssName(p), v); return true; },
    has(t, p) { return typeof p === 'symbol' || p in t || KNOWN.has(cssName(p)); },
  });
  const inlineStyle = (id) => {
    const d = new CSSStyleDeclaration((n) => ops.op_ve_style_get(id, n), (n, v, imp) => ops.op_ve_style_set(id, n, v, imp), () => ops.op_ve_style_names(id));
    Object.defineProperties(d, {
      _priority: { value: (n) => ops.op_ve_style_priority(id, n) },
      _setText: { value: (t) => { if (t.trim() === '') ops.op_ve_attr_remove(id, 'style'); else ops.op_ve_attr_set(id, 'style', t); } },
    });
    return styleProxy(d);
  };
  const computedStyle = (id) => {
    let names = null;
    let seen = -1;
    const list = () => {
      const now = ops.op_ve_document_version();
      if (now !== seen) [names, seen] = [ops.op_ve_computed_names(id), now];
      return names;
    };
    return styleProxy(new CSSStyleDeclaration((n) => ops.op_ve_computed_get(id, n), null, list));
  };

  // ---- CSSOM, read only: the sheets are parsed again on each read, so they follow edits of <style> text ----
  const readOnly = (what) => () => { throw new DOMException(`${what} is not supported by vawe-engine: its style sheets are read only`, 'NotSupportedError'); };
  const declarationOf = (decls) => {
    const map = new Map(decls.map(([n, v, imp]) => [n, [v, imp]]));
    const d = new CSSStyleDeclaration((n) => map.get(n)?.[0] ?? '', null, () => [...map.keys()]);
    Object.defineProperty(d, '_priority', { value: (n) => (map.get(n)?.[1] ? 'important' : '') });
    return styleProxy(d);
  };
  class CSSRule {
    constructor(raw, sheet, parent) { Object.assign(this, { type: raw.t, cssText: raw.text, parentStyleSheet: sheet, parentRule: parent }); }
  }
  Object.assign(CSSRule, { STYLE_RULE: 1, CHARSET_RULE: 2, IMPORT_RULE: 3, MEDIA_RULE: 4, FONT_FACE_RULE: 5, PAGE_RULE: 6, KEYFRAMES_RULE: 7, KEYFRAME_RULE: 8, NAMESPACE_RULE: 10, SUPPORTS_RULE: 12 });
  class CSSRuleList extends Array { item(i) { return this[i] ?? null; } }
  const rulesOf = (list, sheet, parent) => CSSRuleList.from(list.map((r) => ruleOf(r, sheet, parent)));
  class CSSStyleRule extends CSSRule { constructor(r, s, p) { super(r, s, p); this.selectorText = r.p; this.style = declarationOf(r.d); } }
  class CSSFontFaceRule extends CSSRule { constructor(r, s, p) { super(r, s, p); this.style = declarationOf(r.d); } }
  class CSSKeyframeRule extends CSSRule { constructor(r, s, p) { super(r, s, p); this.keyText = r.p; this.style = declarationOf(r.d); } }
  class CSSGroupingRule extends CSSRule {
    constructor(r, s, p) { super(r, s, p); this.cssRules = rulesOf(r.r, s, this); this.conditionText = r.p; }
    insertRule() { readOnly('insertRule')(); }
    deleteRule() { readOnly('deleteRule')(); }
  }
  class CSSMediaRule extends CSSGroupingRule { get media() { return Object.assign([this.conditionText], { mediaText: this.conditionText }); } }
  class CSSSupportsRule extends CSSGroupingRule {}
  class CSSKeyframesRule extends CSSRule { constructor(r, s, p) { super(r, s, p); this.name = r.p; this.cssRules = rulesOf(r.r, s, this); } }
  const RULE_CLASS = { 1: CSSStyleRule, 4: CSSMediaRule, 5: CSSFontFaceRule, 7: CSSKeyframesRule, 8: CSSKeyframeRule, 12: CSSSupportsRule };
  const ruleOf = (raw, sheet, parent) => new (RULE_CLASS[raw.t] || CSSRule)(raw, sheet, parent);
  class CSSStyleSheet {
    constructor(raw) {
      Object.assign(this, { type: 'text/css', ownerNode: wrap(raw.owner), parentStyleSheet: null, title: null, href: raw.href === null ? null : new URL(raw.href, location.href).href });
      this.cssRules = rulesOf(raw.rules, this, null);
      this.media = Object.assign([], { mediaText: '' });
    }
    get rules() { return this.cssRules; }
    #rewrite(what, edit) {
      if (this.href !== null) readOnly(what)();
      const now = styleSheets().find((s) => s.ownerNode === this.ownerNode);
      const texts = now.cssRules.map((r) => r.cssText);
      edit(texts);
      ops.op_ve_set_sheet(this.ownerNode._id, texts);
      this.cssRules = styleSheets().find((s) => s.ownerNode === this.ownerNode).cssRules;
    }
    insertRule(rule, index = 0) {
      this.#rewrite('insertRule', (texts) => {
        if (index < 0 || index > texts.length) throw new DOMException('the index is past the end of the sheet', 'IndexSizeError');
        texts.splice(index, 0, String(rule));
      });
      return index;
    }
    deleteRule(index) {
      this.#rewrite('deleteRule', (texts) => {
        if (!(index >= 0 && index < texts.length)) throw new DOMException('no rule at that index', 'IndexSizeError');
        texts.splice(index, 1);
      });
    }
    get disabled() { return false; }
    set disabled(v) { if (v) readOnly('disabled')(); }
    replace() { return Promise.reject(new DOMException('replace is not supported by vawe-engine: its style sheets are read only', 'NotSupportedError')); }
    replaceSync() { readOnly('replaceSync')(); }
  }
  class StyleSheetList extends Array { item(i) { return this[i] ?? null; } }
  const styleSheets = () => StyleSheetList.from(JSON.parse(ops.op_ve_style_sheets()).map((raw) => new CSSStyleSheet(raw)));

  // ---- element ----
  class DOMTokenList {
    constructor(el, attr) { Object.defineProperties(this, { _el: { value: el }, _attr: { value: attr } }); }
    _list() { return (this._el.getAttribute(this._attr) || '').split(/\s+/).filter(Boolean); }
    _save(list) { this._el.setAttribute(this._attr, list.join(' ')); }
    get length() { return this._list().length; }
    get value() { return this._el.getAttribute(this._attr) || ''; }
    set value(v) { this._el.setAttribute(this._attr, v); }
    item(i) { return this._list()[i] ?? null; }
    contains(t) { return this._list().includes(t); }
    add(...ts) { const l = this._list(); for (const t of ts) if (!l.includes(t)) l.push(t); this._save(l); }
    remove(...ts) { this._save(this._list().filter((x) => !ts.includes(x))); }
    toggle(t, force) {
      const has = this.contains(t);
      const want = force === undefined ? !has : !!force;
      if (want && !has) this.add(t); else if (!want && has) this.remove(t);
      return want;
    }
    replace(a, b) { const l = this._list(); const i = l.indexOf(a); if (i < 0) return false; l[i] = b; this._save([...new Set(l)]); return true; }
    forEach(f) { this._list().forEach(f); }
    toString() { return this.value; }
    [Symbol.iterator]() { return this._list()[Symbol.iterator](); }
  }

  class DOMRectReadOnly {
    constructor(x = 0, y = 0, width = 0, height = 0) { Object.assign(this, { x, y, width, height }); }
    get left() { return Math.min(this.x, this.x + this.width); }
    get right() { return Math.max(this.x, this.x + this.width); }
    get top() { return Math.min(this.y, this.y + this.height); }
    get bottom() { return Math.max(this.y, this.y + this.height); }
    toJSON() { return { x: this.x, y: this.y, width: this.width, height: this.height, top: this.top, right: this.right, bottom: this.bottom, left: this.left }; }
    static fromRect(r = {}) { return new this(r.x, r.y, r.width, r.height); }
  }
  class DOMRect extends DOMRectReadOnly {}

  const dataset = (el) => new Proxy({}, {
    get: (_, p) => (typeof p === 'string' ? el.getAttribute('data-' + cssName(p)) ?? undefined : undefined),
    set: (_, p, v) => { el.setAttribute('data-' + cssName(p), String(v)); return true; },
    deleteProperty: (_, p) => { el.removeAttribute('data-' + cssName(p)); return true; },
    has: (_, p) => el.hasAttribute('data-' + cssName(String(p))),
    ownKeys: () => ops.op_ve_attr_list(el._id).filter(([n]) => n.startsWith('data-')).map(([n]) => n.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())),
    getOwnPropertyDescriptor: (_, p) => (el.hasAttribute('data-' + cssName(String(p))) ? { value: el.getAttribute('data-' + cssName(String(p))), enumerable: true, configurable: true, writable: true } : undefined),
  });

  const place = (el, pos, node) => {
    const parent = el.parentNode;
    if (pos === 'beforebegin') { if (parent) insert(parent, node, el); } else if (pos === 'afterend') { if (parent) insert(parent, node, el.nextSibling); } else if (pos === 'afterbegin') insert(el, node, el.firstChild); else if (pos === 'beforeend') insert(el, node, null); else throw new DOMException(`The value provided ('${pos}') is not one of 'beforebegin', 'afterbegin', 'beforeend', or 'afterend'.`, 'SyntaxError');
    return node;
  };

  class Element extends Node {
    get tagName() { const t = JSON.parse(ops.op_ve_node_meta(this._id))[1]; return JSON.parse(ops.op_ve_node_meta(this._id))[2] === 1 ? t : t.toUpperCase(); }
    get localName() { return JSON.parse(ops.op_ve_node_meta(this._id))[1]; }
    get namespaceURI() { return JSON.parse(ops.op_ve_node_meta(this._id))[2] === 1 ? 'http://www.w3.org/2000/svg' : 'http://www.w3.org/1999/xhtml'; }
    get id() { return this.getAttribute('id') ?? ''; }
    set id(v) { this.setAttribute('id', v); }
    get className() { return this.getAttribute('class') ?? ''; }
    set className(v) { this.setAttribute('class', v); }
    get classList() { return this._cl || Object.defineProperty(this, '_cl', { value: new DOMTokenList(this, 'class') })._cl; }
    get style() { return this._style || Object.defineProperty(this, '_style', { value: inlineStyle(this._id) })._style; }
    set style(v) { this.style.cssText = v; }
    get dataset() { return this._dataset || Object.defineProperty(this, '_dataset', { value: dataset(this) })._dataset; }
    get attributes() { return ops.op_ve_attr_list(this._id).map(([name, value]) => ({ name, value, nodeName: name, nodeValue: value, localName: name })); }
    get children() { return elementsOf(this._id); }
    get childElementCount() { return this.children.length; }
    get firstElementChild() { return this.children[0] ?? null; }
    get lastElementChild() { const c = this.children; return c[c.length - 1] ?? null; }
    get nextElementSibling() { let n = this.nextSibling; while (n && n._kind !== 1) n = n.nextSibling; return n; }
    get previousElementSibling() { let n = this.previousSibling; while (n && n._kind !== 1) n = n.previousSibling; return n; }
    get innerHTML() { return ops.op_ve_serialize(this._id, false); }
    set innerHTML(v) { ops.op_ve_set_inner_html(this._id, String(v)); }
    get outerHTML() { return ops.op_ve_serialize(this._id, true); }
    get innerText() { return this.textContent; }
    set innerText(v) { this.textContent = v; }
    getAttribute(n) { const r = ops.op_ve_attr_get(this._id, String(n)); return r.length ? r[0] : null; }
    setAttribute(n, v) { ops.op_ve_attr_set(this._id, String(n), String(v)); }
    removeAttribute(n) { ops.op_ve_attr_remove(this._id, String(n)); }
    hasAttribute(n) { return this.getAttribute(n) !== null; }
    hasAttributes() { return ops.op_ve_attr_list(this._id).length > 0; }
    getAttributeNames() { return ops.op_ve_attr_list(this._id).map(([n]) => n); }
    toggleAttribute(n, force) { const has = this.hasAttribute(n); const want = force === undefined ? !has : !!force; if (want && !has) this.setAttribute(n, ''); else if (!want && has) this.removeAttribute(n); return want; }
    getAttributeNS(_, n) { return this.getAttribute(n); }
    setAttributeNS(_, n, v) { this.setAttribute(n, v); }
    removeAttributeNS(_, n) { this.removeAttribute(n); }
    querySelector(s) { return queryOne(this._id, s); }
    querySelectorAll(s) { return queryAll(this._id, s); }
    getElementsByTagName(t) { return HTMLCollection.from(queryAll(this._id, t)); }
    getElementsByClassName(c) { return HTMLCollection.from(queryAll(this._id, String(c).trim().split(/\s+/).map((x) => '.' + x).join(''))); }
    matches(s) { try { return ops.op_ve_matches(this._id, String(s)); } catch (e) { return __ve.rethrow(e); } }
    closest(s) { for (let n = this; n && n._kind === 1; n = n.parentNode) if (n.matches(s)) return n; return null; }
    append(...n) { appendAll(this, n); }
    prepend(...n) { prependAll(this, n); }
    before(...n) { const p = this.parentNode; if (p) for (const x of n) insert(p, toNode(x), this); }
    after(...n) { const p = this.parentNode; const next = this.nextSibling; if (p) for (const x of n) insert(p, toNode(x), next); }
    remove() { ops.op_ve_remove(this._id); }
    replaceWith(...n) { this.before(...n); this.remove(); }
    replaceChildren(...n) { this.textContent = ''; appendAll(this, n); }
    insertAdjacentElement(pos, el) { return place(this, pos, el); }
    insertAdjacentText(pos, text) { place(this, pos, document.createTextNode(text)); }
    insertAdjacentHTML(pos, html) {
      const holder = document.createElement('div');
      holder.innerHTML = html;
      for (const c of holder.childNodes) place(this, pos, c);
    }
    attachShadow() { throw new DOMException('Shadow DOM is not supported by the renderer', 'NotSupportedError'); }
    getBoundingClientRect() { const [x, y, w, h] = ops.op_ve_client_rect(this._id); return new DOMRect(x, y, w, h); }
    getClientRects() { const r = this.getBoundingClientRect(); return r.width || r.height ? [r] : []; }
    // The border box before transforms, which the offset and client sizes read.
    _layoutRect() { const [x, y, w, h] = ops.op_ve_rect(this._id); return new DOMRect(x, y, w, h); }
    get clientWidth() { return Math.round(this._layoutRect().width); }
    get clientHeight() { return Math.round(this._layoutRect().height); }
    get offsetWidth() { return this.clientWidth; }
    get offsetHeight() { return this.clientHeight; }
    get offsetLeft() { return this._offsetFrom(0); }
    get offsetTop() { return this._offsetFrom(1); }
    // CSSOM View: the border edge from the offsetParent's padding edge, or from the page when the parent is null or body.
    _offsetFrom(axis) {
      const own = this._layoutRect()[axis ? 'y' : 'x'];
      const p = this.offsetParent;
      if (!p || p.tagName === 'BODY') return Math.round(own);
      const edge = p._layoutRect()[axis ? 'y' : 'x'] + (parseFloat(computedStyle(p._id)[axis ? 'borderTopWidth' : 'borderLeftWidth']) || 0);
      return Math.round(own - edge);
    }
    get offsetParent() {
      if (!this.isConnected || /^(HTML|BODY)$/.test(this.tagName)) return null;
      for (let e = this; e; e = e.parentElement) if (computedStyle(e._id).display === 'none') return null;
      const position = computedStyle(this._id).position;
      if (position === 'fixed') return null;
      for (let p = this.parentElement; p; p = p.parentElement) {
        if (p.tagName === 'BODY' || computedStyle(p._id).position !== 'static') return p;
        if (position === 'static' && /^(TD|TH|TABLE)$/.test(p.tagName)) return p;
      }
      return null;
    }
    get scrollWidth() { return this.clientWidth; }
    get scrollHeight() { return this.clientHeight; }
    get clientLeft() { return 0; }
    get clientTop() { return 0; }
    get scrollTop() { return 0; }
    set scrollTop(_) {}
    get scrollLeft() { return 0; }
    set scrollLeft(_) {}
    scrollIntoView() {}
    scrollTo() {}
    focus() {}
    blur() {}
    click() { this.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true })); }
    setPointerCapture() {}
    releasePointerCapture() {}
  }
  const reflect = (proto, prop, attr = prop.toLowerCase()) => accessor(proto, prop, function get() { return this.getAttribute(attr) ?? ''; }, function set(v) { this.setAttribute(attr, v); });
  const reflectBool = (proto, prop, attr = prop.toLowerCase()) => accessor(proto, prop, function get() { return this.hasAttribute(attr); }, function set(v) { this.toggleAttribute(attr, !!v); });
  const reflectNum = (proto, prop, attr = prop.toLowerCase(), dflt = 0) => accessor(proto, prop, function get() { const v = Number(this.getAttribute(attr)); return this.hasAttribute(attr) && Number.isFinite(v) ? v : dflt; }, function set(v) { this.setAttribute(attr, v); });
  class HTMLElement extends Element {
    get hidden() { return this.hasAttribute('hidden'); }
    set hidden(v) { this.toggleAttribute('hidden', !!v); }
    get tabIndex() { return Number(this.getAttribute('tabindex') ?? -1); }
    set tabIndex(v) { this.setAttribute('tabindex', v); }
  }
  for (const p of ['title', 'lang', 'dir', 'slot']) reflect(Element.prototype, p);
  reflect(HTMLElement.prototype, 'contentEditable', 'contenteditable');
  class SVGElement extends Element {
    getBBox() { const r = this._layoutRect(); return new DOMRect(0, 0, r.width, r.height); }
    getTotalLength() { return 0; }
    get ownerSVGElement() { return this.closest('svg'); }
  }
  class SVGSVGElement extends SVGElement {
    get viewBox() { const v = (this.getAttribute('viewBox') || '0 0 0 0').split(/[\s,]+/).map(Number); return { baseVal: new DOMRect(...v) }; }
  }

  // ---- specific elements ----
  const DOC_OK = (n) => n;
  class HTMLImageElement extends HTMLElement {
    get src() { return this.getAttribute('src') ?? ''; }
    set src(v) { this.setAttribute('src', v); this._probe(true); }
    get currentSrc() { return this.src; }
    get naturalWidth() { return this._size()[0]; }
    get naturalHeight() { return this._size()[1]; }
    get width() { return this.hasAttribute('width') ? Number(this.getAttribute('width')) : this._size()[0]; }
    set width(v) { this.setAttribute('width', v); }
    get height() { return this.hasAttribute('height') ? Number(this.getAttribute('height')) : this._size()[1]; }
    set height(v) { this.setAttribute('height', v); }
    get complete() { return this._probe(false).done; }
    get x() { return 0; }
    get y() { return 0; }
    _size() { return this._probe(false).size; }
    // The file is read once per src: `fresh` marks a src set by script, whose load and error events fire later.
    _probe(fresh) {
      const src = this.src;
      let p = this._p;
      if (!p || p.src !== src) {
        const drawn = src.startsWith('data:') ? JSON.parse(ops.op_ve_image_prepare(src)) : {};
        const refused = drawn.error ? new DOMException(drawn.error, 'NotSupportedError') : null;
        if (refused) reportError(refused);
        const ok = !refused && !!src && (src.startsWith('data:') || ops.op_ve_file_exists(src));
        const size = drawn.size || (ok && !src.startsWith('data:') && ops.op_ve_image_size(src).length ? ops.op_ve_image_size(src) : [0, 0]);
        p = { src, ok, size, done: !fresh, refused };
        Object.defineProperty(this, '_p', { value: p, configurable: true, writable: true });
        if (fresh && src) __ve.setTimeout(() => { p.done = true; this.dispatchEvent(new Event(ok ? 'load' : 'error')); }, 0);
      }
      return p;
    }
    decode() {
      const p = this._probe(false);
      const failure = () => p.refused || new DOMException('The source image cannot be decoded.', 'EncodingError');
      if (p.done) return p.ok ? Promise.resolve() : Promise.reject(failure());
      return new Promise((resolve, reject) => {
        this.addEventListener('load', () => resolve(), { once: true });
        this.addEventListener('error', () => reject(failure()), { once: true });
      });
    }
  }
  for (const p of ['alt', 'srcset', 'sizes', 'crossOrigin', 'decoding', 'loading']) reflect(HTMLImageElement.prototype, p);

  class HTMLCanvasElement extends HTMLElement {
    get width() { return this.hasAttribute('width') ? Number(this.getAttribute('width')) : 300; }
    set width(v) { this.setAttribute('width', v); }
    get height() { return this.hasAttribute('height') ? Number(this.getAttribute('height')) : 150; }
    set height(v) { this.setAttribute('height', v); }
    getContext() { return null; }
    toDataURL() { return 'data:,'; }
    toBlob(cb) { cb(null); }
  }
  class HTMLMediaElement extends HTMLElement {
    get src() { return this.getAttribute('src') ?? ''; }
    set src(v) { this.setAttribute('src', v); }
    get currentSrc() { return this.src; }
    get paused() { return true; }
    get ended() { return false; }
    get duration() { return NaN; }
    get readyState() { return 0; }
    get error() { return null; }
    get seeking() { return false; }
    get currentTime() { return this._t || 0; }
    set currentTime(v) { Object.defineProperty(this, '_t', { value: Number(v), configurable: true, writable: true }); }
    get volume() { return 1; }
    set volume(_) {}
    get muted() { return this.hasAttribute('muted'); }
    set muted(v) { this.toggleAttribute('muted', !!v); }
    play() { return Promise.resolve(); }
    pause() {}
    load() {}
    canPlayType() { return ''; }
  }
  // A video is never played: its time is whatever script last set, and the renderer draws the frame at that time.
  class HTMLVideoElement extends HTMLMediaElement {
    get currentSrc() { return this._probe().ok ? this.src : ''; }
    get videoWidth() { return this._probe().info[0] ?? 0; }
    get videoHeight() { return this._probe().info[1] ?? 0; }
    get duration() { return this._probe().info[2] ?? NaN; }
    get readyState() { return this._probe().ok ? 4 : 0; }
    get networkState() { return this._probe().ok ? 1 : (this.src ? 3 : 0); }
    get error() { const p = this._probe(); return !p.ok && this.src ? { code: 4, message: 'MEDIA_ELEMENT_ERROR: Format error' } : null; }
    get seeking() { return !!this._seeking; }
    get playbackRate() { return this._rate ?? 1; }
    set playbackRate(v) { Object.defineProperty(this, '_rate', { value: Number(v), configurable: true, writable: true }); }
    get currentTime() { return this._t || 0; }
    set currentTime(v) {
      v = Number(v);
      if (!Number.isFinite(v)) throw new TypeError("Failed to set the 'currentTime' property on 'HTMLMediaElement': The provided double value is non-finite.");
      const d = this.duration;
      v = Math.max(0, Number.isFinite(d) ? Math.min(v, d) : v);
      Object.defineProperty(this, '_t', { value: v, configurable: true, writable: true });
      ops.op_ve_video_seek(this._id, v);
      Object.defineProperty(this, '_seeking', { value: true, configurable: true, writable: true });
      this.dispatchEvent(new Event('seeking'));
      __ve.setTimeout(() => { this._seeking = false; this.dispatchEvent(new Event('seeked')); }, 0);
    }
    get src() { return this.getAttribute('src') ?? this.querySelector('source')?.getAttribute('src') ?? ''; }
    set src(v) { this.setAttribute('src', v); }
    load() {}
    requestVideoFrameCallback(cb) {
      const handle = (this._rvfc = (this._rvfc || 0) + 1);
      __ve.setTimeout(() => cb(0, { presentationTime: 0, expectedDisplayTime: 0, width: this.videoWidth, height: this.videoHeight, mediaTime: this.currentTime, presentedFrames: 1 }), 0);
      return handle;
    }
    cancelVideoFrameCallback() {}
    _probe() {
      const src = this.src;
      let p = this._p;
      if (!p || p.src !== src) {
        const info = src && !src.startsWith('data:') ? ops.op_ve_video_info(src) : [];
        p = { src, info, ok: info.length === 3 };
        Object.defineProperty(this, '_p', { value: p, configurable: true, writable: true });
      }
      return p;
    }
  }
  class HTMLAudioElement extends HTMLMediaElement {}
  class HTMLStyleElement extends HTMLElement { get sheet() { return styleSheets().find((s) => s.ownerNode === this) ?? null; } }
  class HTMLScriptElement extends HTMLElement {
    get src() { return this.getAttribute('src') ?? ''; }
    set src(v) { this.setAttribute('src', v); }
    get text() { return this.textContent; }
    set text(v) { this.textContent = v; }
  }
  class HTMLLinkElement extends HTMLElement { get sheet() { return styleSheets().find((s) => s.ownerNode === this) ?? null; } }
  class HTMLMetaElement extends HTMLElement {}
  class HTMLAnchorElement extends HTMLElement {}
  class HTMLInputElement extends HTMLElement {
    get value() { return this.getAttribute('value') ?? ''; }
    set value(v) { this.setAttribute('value', v); }
  }
  for (const p of ['href', 'rel', 'type', 'media']) reflect(HTMLLinkElement.prototype, p);
  for (const p of ['name', 'content', 'charset']) reflect(HTMLMetaElement.prototype, p);
  reflect(HTMLMetaElement.prototype, 'httpEquiv', 'http-equiv');
  for (const p of ['href', 'target', 'download']) reflect(HTMLAnchorElement.prototype, p);
  for (const p of ['type', 'name', 'placeholder']) reflect(HTMLInputElement.prototype, p);
  reflect(HTMLScriptElement.prototype, 'type');
  reflectBool(HTMLScriptElement.prototype, 'async');
  reflectBool(HTMLMediaElement.prototype, 'loop');
  reflectBool(HTMLMediaElement.prototype, 'autoplay');
  reflectBool(HTMLMediaElement.prototype, 'controls');
  reflect(HTMLMediaElement.prototype, 'preload');
  reflectNum(HTMLVideoElement.prototype, 'tabIndexDefault', 'tabindex', 0);
  class HTMLIFrameElement extends HTMLElement {
    get contentDocument() {
      try { return wrap(ops.op_ve_frame_document(this._id)); } catch (e) { throw new DOMException(e.message, 'NotSupportedError'); }
    }
    get contentWindow() { const d = this.contentDocument; return d ? d.defaultView : null; }
  }
  const frameWindows = new Map();
  const frameWindow = (doc) => {
    if (!frameWindows.has(doc._id)) {
      const win = { document: doc, parent: g, top: g, getComputedStyle: (el, pseudo) => g.getComputedStyle(el, pseudo), devicePixelRatio: g.devicePixelRatio };
      win.window = win.self = win.frames = win;
      frameWindows.set(doc._id, win);
    }
    return frameWindows.get(doc._id);
  };
  for (const p of ['src', 'srcdoc', 'name', 'allow', 'loading']) reflect(HTMLIFrameElement.prototype, p);
  class HTMLTemplateElement extends HTMLElement { get content() { return wrap(ops.op_ve_template_content(this._id)); } }
  Object.assign(CLASS_BY_TAG, { template: HTMLTemplateElement, iframe: HTMLIFrameElement, img: HTMLImageElement, canvas: HTMLCanvasElement, video: HTMLVideoElement, audio: HTMLAudioElement, style: HTMLStyleElement, script: HTMLScriptElement, link: HTMLLinkElement, meta: HTMLMetaElement, a: HTMLAnchorElement, input: HTMLInputElement });

  // ---- document ----
  class Document extends Node {
    get documentElement() { return wrap(ops.op_ve_root(this._id)[1]); }
    get head() { return wrap(ops.op_ve_root(this._id)[2]); }
    get body() { return wrap(ops.op_ve_root(this._id)[3]); }
    get title() { const t = queryOne(this._id, 'title'); return t ? t.textContent : ''; }
    set title(v) { const t = queryOne(this._id, 'title'); if (t) t.textContent = v; }
    get defaultView() { return this === document ? g : frameWindow(this); }
    get readyState() { return this === document ? __ve.readyState : 'complete'; }
    get currentScript() { return wrap(__ve.currentScript ?? -1); }
    get hidden() { return false; }
    get visibilityState() { return 'visible'; }
    get activeElement() { return this.body; }
    get images() { return HTMLCollection.from(queryAll(this._id, 'img')); }
    get scripts() { return HTMLCollection.from(queryAll(this._id, 'script')); }
    get styleSheets() { return styleSheets(); }
    get adoptedStyleSheets() { return []; }
    set adoptedStyleSheets(v) { if (v.length) readOnly('adoptedStyleSheets')(); }
    get characterSet() { return 'UTF-8'; }
    get contentType() { return 'text/html'; }
    get compatMode() { return 'CSS1Compat'; }
    get URL() { return location.href; }
    get baseURI() { return location.href; }
    get cookie() { return ''; }
    set cookie(_) {}
    get location() { return location; }
    createElement(tag) { return wrap(ops.op_ve_create_element('', String(tag).toLowerCase())); }
    createElementNS(ns, tag) { return wrap(ops.op_ve_create_element(String(ns ?? ''), String(tag))); }
    createTextNode(t) { return wrap(ops.op_ve_create_text(String(t), false)); }
    createComment(t) { return wrap(ops.op_ve_create_text(String(t), true)); }
    createDocumentFragment() { return wrap(ops.op_ve_create_element('', '#fragment')); }
    createRange() { return new Range(); }
    createEvent(type) { return /^custom/i.test(type) ? new CustomEvent('') : new Event(''); }
    getElementById(id) { return this === document ? wrap(ops.op_ve_by_id(String(id))) : [...queryAll(this._id, '*')].find((e) => e.id === String(id)) || null; }
    querySelector(s) { return queryOne(this._id, s); }
    querySelectorAll(s) { return queryAll(this._id, s); }
    getElementsByTagName(t) { return HTMLCollection.from(queryAll(this._id, t)); }
    getElementsByClassName(c) { return HTMLCollection.from(queryAll(this._id, String(c).trim().split(/\s+/).map((x) => '.' + x).join(''))); }
    getElementsByName(n) { return NodeList.from(queryAll(this._id, `[name="${n}"]`)); }
    elementFromPoint() { return null; }
    elementsFromPoint() { return []; }
    hasFocus() { return true; }
    getSelection() { return { removeAllRanges() {}, addRange() {}, rangeCount: 0, toString: () => '' }; }
    importNode(n, deep) { return n.cloneNode(deep); }
    adoptNode(n) { return n; }
    write() {}
    open() {}
    close() {}
    execCommand() { return false; }
  }
  class HTMLDocument extends Document {}

  class Range {
    constructor() { this._n = null; }
    selectNodeContents(n) { this._n = n; this._contents = true; }
    selectNode(n) { this._n = n; this._contents = false; }
    setStart(n) { this._n = this._n || n; }
    setEnd(n) { this._n = this._n || n; }
    setStartBefore(n) { this._n = n; }
    setEndAfter(n) { this._n = this._n || n; }
    collapse() {}
    detach() {}
    get collapsed() { return !this._n; }
    get commonAncestorContainer() { return this._n; }
    getBoundingClientRect() {
      const n = this._n;
      if (n && (n._kind === 3 || this._contents)) {
        const boxes = [];
        const walk = (t) => { if (t._kind === 3) boxes.push(ops.op_ve_client_rect(t._id)); else for (const c of t.childNodes) walk(c); };
        walk(n);
        const drawn = boxes.filter(([, , w, h]) => w > 0 || h > 0);
        if (drawn.length) {
          const left = Math.min(...drawn.map((b) => b[0])), top = Math.min(...drawn.map((b) => b[1]));
          return new DOMRect(left, top, Math.max(...drawn.map((b) => b[0] + b[2])) - left, Math.max(...drawn.map((b) => b[1] + b[3])) - top);
        }
      }
      const e = n && n._kind === 1 ? n : n && n.parentElement;
      return e ? e.getBoundingClientRect() : new DOMRect();
    }
    getClientRects() { const r = this.getBoundingClientRect(); return r.width || r.height ? [r] : []; }
    toString() { return this._n ? this._n.textContent : ''; }
  }

  class Observer {
    constructor(cb) { this._cb = cb; }
    observe() {}
    unobserve() {}
    disconnect() {}
    takeRecords() { return []; }
  }

  const document = wrap(0);
  Object.assign(__ve, { readyState: 'loading', currentScript: null, wrap, document, classes: { Element, Node, Document, EventTarget, Event, HTMLElement, DOMRect, NodeList } });
  Object.defineProperty(g, 'document', { value: document, configurable: true, enumerable: false, writable: true });

  const classes = {
    EventTarget, Event, CustomEvent, UIEvent, MouseEvent, KeyboardEvent, ErrorEvent, Node, NodeList, HTMLCollection, CharacterData, Text, Comment, DocumentFragment, Element,
    HTMLElement, SVGElement, SVGSVGElement, SVGGraphicsElement: SVGElement, HTMLImageElement, HTMLIFrameElement, HTMLTemplateElement, HTMLCanvasElement, HTMLMediaElement, HTMLVideoElement, HTMLAudioElement,
    HTMLStyleElement, HTMLScriptElement, HTMLLinkElement, HTMLMetaElement, HTMLAnchorElement, HTMLInputElement, HTMLDivElement: HTMLElement, HTMLSpanElement: HTMLElement,
    Document, HTMLDocument, Range, DOMRect, DOMRectReadOnly, CSSStyleDeclaration, DOMTokenList,
    CSSRule, CSSRuleList, CSSStyleRule, CSSFontFaceRule, CSSKeyframeRule, CSSKeyframesRule, CSSGroupingRule, CSSMediaRule, CSSSupportsRule, CSSStyleSheet, StyleSheet: CSSStyleSheet, StyleSheetList,
    MutationObserver: Observer, ResizeObserver: Observer, IntersectionObserver: Observer, PerformanceObserver: Observer,
  };
  for (const [k, v] of Object.entries(classes)) hide(k, v);

  // The DOM Parsing spec's XML serialization, as Chrome writes it: an element gets xmlns where its namespace changes,
  // an empty XHTML void element is `<br />`, any other empty non-XHTML element `<rect/>`.
  const XHTML = 'http://www.w3.org/1999/xhtml';
  const VOID = new Set('area base basefont bgsound br col embed frame hr img input keygen link meta param source track wbr'.split(' '));
  const xmlText = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const xmlAttr = (s) => xmlText(s).replace(/"/g, '&quot;').replace(/\t/g, '&#9;').replace(/\n/g, '&#10;').replace(/\r/g, '&#13;');
  const toXml = (node, ns) => {
    if (node._kind === 3) return xmlText(node.data);
    if (node._kind === 8) return `<!--${node.data}-->`;
    if (node._kind !== 1) return [...node.childNodes].map((c) => toXml(c, ns)).join('');
    const own = node.namespaceURI;
    const attrs = node.attributes;
    let open = `<${node.localName}`;
    if (own !== ns && !attrs.some((a) => a.name === 'xmlns')) open += ` xmlns="${own}"`;
    for (const a of attrs) open += ` ${a.name}="${xmlAttr(a.value)}"`;
    const kids = node.childNodes;
    if (!kids.length && own === XHTML && VOID.has(node.localName)) return `${open} />`;
    if (!kids.length && own !== XHTML) return `${open}/>`;
    return `${open}>${kids.map((c) => toXml(c, own)).join('')}</${node.localName}>`;
  };
  hide('XMLSerializer', class XMLSerializer { serializeToString(node) { return toXml(node, null); } });

  class FileReader extends EventTarget {
    constructor() { super(); Object.assign(this, { readyState: 0, result: null, error: null }); }
    _read(blob, convert) {
      if (this.readyState === 1) throw new DOMException('The object is already busy reading Blobs.', 'InvalidStateError');
      if (!blob || !(blob._bytes instanceof Uint8Array)) throw new TypeError("Failed to execute 'read' on 'FileReader': parameter 1 is not of type 'Blob'.");
      Object.assign(this, { readyState: 1, result: null, error: null });
      const bytes = blob._bytes.slice();
      Promise.resolve().then(() => {
        this.dispatchEvent(new Event('loadstart'));
        this.result = convert(bytes, blob.type);
        this.readyState = 2;
        for (const t of ['progress', 'load', 'loadend']) this.dispatchEvent(new Event(t));
      });
    }
    readAsDataURL(blob) { this._read(blob, (b, type) => `data:${type || 'application/octet-stream'};base64,${__ve.base64(b)}`); }
    readAsText(blob) { this._read(blob, (b) => __ve.core.decode(b)); }
    readAsArrayBuffer(blob) { this._read(blob, (b) => b.buffer); }
    readAsBinaryString(blob) { this._read(blob, (b) => Array.from(b, (c) => String.fromCharCode(c)).join('')); }
    abort() {}
  }
  Object.assign(FileReader, { EMPTY: 0, LOADING: 1, DONE: 2 });
  hide('FileReader', FileReader);

  hide('Image', function Image(w, h) { const i = document.createElement('img'); if (w !== undefined) i.width = w; if (h !== undefined) i.height = h; return i; });
  hide('Audio', function Audio(src) { const a = document.createElement('audio'); if (src) a.src = src; return a; });
  hide('Option', function Option(text) { const o = document.createElement('option'); o.textContent = text ?? ''; return o; });
  // A pseudo-element with no box answers as Chrome's does for one with no content.
  const NO_PSEUDO = new CSSStyleDeclaration((n) => (n === 'content' ? 'none' : ''), null, () => ['content']);
  hide('getComputedStyle', (el, pseudo) => {
    const id = idOf(el);
    if (!pseudo) return computedStyle(id);
    const generated = /^::?(before|after)$/i.exec(String(pseudo));
    const node = generated ? ops.op_ve_pseudo(id, generated[1].toLowerCase() === 'after') : 0;
    if (node && !['', 'normal', 'none'].includes(ops.op_ve_computed_get(node, 'content'))) return computedStyle(node);
    if (/^::?(before|after|marker|placeholder|selection|first-line|first-letter|backdrop)$/i.test(String(pseudo))) return styleProxy(NO_PSEUDO);
    return computedStyle(id);
  });
  void DOC_OK;
})();
