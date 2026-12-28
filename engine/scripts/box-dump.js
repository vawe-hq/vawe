// The boxes of a seeked page, evaluated as `(<this file>)()` in Chrome (engine/scripts/chrome-boxes.mjs) and in the engine
// (`vawe-engine verify --boxes`), so both sides measure with the same code. Keys are element paths from <body>.
async () => {
  const SKIP = new Set(['script', 'style', 'meta', 'link', 'title', 'head', 'template', 'noscript', 'br', 'audio', 'source', 'track']);
  const MAX = 3000;
  const round = (v) => Math.round(v * 100) / 100;
  const box = (r) => [round(r.x), round(r.y), round(r.width), round(r.height)];
  const els = [...document.body.querySelectorAll('*')].filter((e) => !SKIP.has(e.localName) && !e.closest('svg defs, svg clipPath, svg mask')).slice(0, MAX);
  const keyOf = (el) => {
    const parts = [];
    for (let e = el; e && e !== document.body; e = e.parentElement) {
      const i = e.parentElement ? [...e.parentElement.children].indexOf(e) : 0;
      parts.push(`${e.localName}${e.id ? `#${e.id}` : ''}:${i}`);
    }
    return parts.reverse().join('>');
  };
  const texts = (el) => [...el.childNodes].filter((n) => n.nodeType === 3 && n.data.trim());
  const rows = els.map((el) => {
    const cs = getComputedStyle(el);
    const row = {
      key: keyOf(el),
      rect: box(el.getBoundingClientRect()),
      display: cs.display,
      font: `${cs.fontWeight} ${cs.fontSize}/${cs.lineHeight} ${cs.fontFamily}`,
      letterSpacing: cs.letterSpacing,
      transform: cs.transform,
    };
    const runs = texts(el).map((t) => {
      const r = document.createRange();
      r.selectNodeContents(t);
      return box(r.getBoundingClientRect());
    });
    if (runs.length) row.text = runs;
    return row;
  });
  // A zero-size inline-block after the last text of an element sits on the baseline of that line. Flex and grid
  // containers are skipped: there the marker would be an item of its own and move the others.
  const markers = [];
  els.forEach((el, i) => {
    const last = texts(el).pop();
    if (!last || /flex|grid/.test(getComputedStyle(el).display)) return;
    const m = document.createElement('span');
    m.setAttribute('style', 'display:inline-block;width:0;height:0;margin:0;padding:0;border:0;vertical-align:baseline');
    last.after(m);
    markers.push([i, m]);
  });
  for (const [i, m] of markers) {
    const r = m.getBoundingClientRect();
    rows[i].baseline = [round(r.x), round(r.y)];
  }
  for (const [, m] of markers) m.remove();
  return { width: innerWidth, height: innerHeight, rows };
}
