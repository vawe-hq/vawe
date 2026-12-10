// studio/ui/layer-model.js: the After Effects style layer tree of a page, as plain data. No DOM here.
// Input: the animation rows of page-model.js (each carries `target`, the element it animates), the scenes
// (data-world), the audio cues and whether a script drives the picture. Output: scenes holding layers, each
// layer holding property sub-rows, plus `flattenLayers` (the visible rows of the twirl-downs) and `visibleSlice`
// (the rows a scroll position needs), so a 500 layer page draws about 30 rows.

export const SCENE_COLORS = ['#6f86ff', '#d99a4e', '#58b88f', '#c46fd0', '#d9627a', '#4fb3c7'];
const KIND_COLORS = { layer: '#7587d6', text: '#cfa65a', table: '#8d9aa5', script: '#b585e0', audio: '#5db88a' };

const GROUPS = [
  ['transform', /^(transform|translate|scale|rotate|perspective|transform-origin|offset(-.*)?)$/],
  ['opacity', /^opacity$/],
  ['filter', /^(filter|backdrop-filter)$/],
  ['mask', /^(clip-path|mask(-.*)?|-webkit-mask(-.*)?)$/],
  ['colour', /^(color|background(-.*)?|fill|stroke(-.*)?|border-color|outline-color|text-shadow|box-shadow)$/],
  ['visibility', /^(visibility|display)$/],
  ['size', /^(width|height|inset|top|left|right|bottom|margin(-.*)?|padding(-.*)?|font-size|letter-spacing|line-height)$/],
];

/** The sub-row a CSS property belongs to: transform, opacity, filter, mask, colour, visibility, size or its own name. */
export function propGroup(name) {
  const n = String(name).toLowerCase();
  const hit = GROUPS.find(([, re]) => re.test(n));
  return hit ? hit[0] : n;
}

const round3 = (v) => Math.round(v * 1000) / 1000;

function uniqueLabels(layers) {
  const seen = new Map();
  for (const l of layers) seen.set(l.label, (seen.get(l.label) || 0) + 1);
  const next = new Map();
  for (const l of layers) {
    if (seen.get(l.label) > 1) {
      const n = (next.get(l.label) || 0) + 1;
      next.set(l.label, n);
      l.label = `${l.label} ${n}`;
    }
  }
}

function layerOf(target, rows, duration, index) {
  const start = Math.min(...rows.map((r) => r.span[0]));
  const end = Math.max(start + 0.04, ...rows.map((r) => r.span[1]));
  const props = new Map();
  const keys = [];
  for (const row of rows) {
    row.keys.forEach((k, keyIdx) => {
      const ref = { t: round3(k.t), rowId: row.id, keyIdx, label: k.label };
      keys.push(ref);
      for (const name of new Set((k.props?.length ? k.props : ['animation']).map(propGroup))) {
        if (!props.has(name)) props.set(name, []);
        props.get(name).push(ref);
      }
    });
  }
  keys.sort((a, b) => a.t - b.t);
  return {
    id: `layer:${target.key}`, type: 'layer', label: target.label, target: target.key, world: target.world ?? null,
    order: target.order ?? index, kind: target.text ? 'text' : 'layer', color: target.text ? KIND_COLORS.text : KIND_COLORS.layer,
    start: Math.max(0, start), end: Math.min(end, Math.max(duration, end)), rowIds: rows.map((r) => r.id), keys,
    easings: [...new Set(rows.map((r) => r.timing?.easing?.value).filter(Boolean))],
    props: [...props].map(([name, ks]) => ({ name, keys: ks.sort((a, b) => a.t - b.t) })),
  };
}

function tableLayer(row, duration) {
  const ts = row.keys.map((k) => k.t);
  return {
    id: `layer:${row.id}`, type: 'layer', label: row.label, target: row.id, world: null, order: -1, kind: 'table', color: KIND_COLORS.table,
    start: Math.max(0, Math.min(...ts, duration)), end: Math.max(...ts, 0) + 0.04, rowIds: [row.id],
    keys: row.keys.map((k, keyIdx) => ({ t: round3(k.t), rowId: row.id, keyIdx, label: k.label })), easings: [], props: [],
  };
}

/** Scene spans: the explicit ones (a render's meta) win. Else a scene starts at its first animation, or at the midpoint of its data-key moments; it ends where the next one starts. Pure. */
export function deriveScenes({ explicit = [], worlds = [], duration }) {
  if (explicit.length) return explicit.map((w, i) => ({ id: w.id, label: w.id, start: w.start, end: w.end, color: SCENE_COLORS[i % SCENE_COLORS.length] }));
  const keyed = worlds.map((w, i) => ({ ...w, i }));
  const mid = (i) => {
    const a = keyed[i - 1]?.key, b = keyed[i].key;
    if (i === 0) return 0;
    return a == null || b == null ? (duration * i) / keyed.length : (a + b) / 2;
  };
  const starts = keyed.map((w) => (w.inPoint != null ? w.inPoint : mid(w.i)));
  const order = keyed.map((_, i) => i).sort((a, b) => starts[a] - starts[b] || a - b);
  return order.map((i, n) => {
    const nextStart = n + 1 < order.length ? starts[order[n + 1]] : duration;
    return { id: keyed[i].id, label: keyed[i].id, start: starts[i], end: Math.max(starts[i] + 0.04, nextStart), color: SCENE_COLORS[n % SCENE_COLORS.length] };
  });
}

/** The layer tree. `rows` are the page-model rows; `scenes` come from deriveScenes; `audio` are cues {at, label, dur?, src?, synth?}; `script` is { start, end, keys:[{t,label}] } or null. Pure. */
export function buildLayerModel({ rows, scenes = [], audio = [], duration, script = null }) {
  const byTarget = new Map();
  for (const r of rows.filter((x) => x.kind === 'anim' && x.target)) {
    if (!byTarget.has(r.target.key)) byTarget.set(r.target.key, { target: r.target, rows: [] });
    byTarget.get(r.target.key).rows.push(r);
  }
  const layers = [...byTarget.values()].map((g, i) => layerOf(g.target, g.rows, duration, i));
  for (const r of rows.filter((x) => x.kind === 'table')) layers.push(tableLayer(r, duration));
  uniqueLabels(layers);
  const ids = new Set(scenes.map((s) => s.id));
  const sceneNodes = scenes.map((s) => ({
    ...s, type: 'scene', rowIds: [],
    layers: layers.filter((l) => l.world === s.id).sort((a, b) => b.order - a.order),
  }));
  const loose = layers.filter((l) => !ids.has(l.world)).sort((a, b) => b.order - a.order);
  const scriptLayer = script ? {
    id: 'layer:script', type: 'layer', label: 'script', target: 'script', world: null, order: Infinity, kind: 'script', color: KIND_COLORS.script,
    start: script.start, end: script.end, rowIds: [], easings: [], props: [],
    keys: script.keys.map((k) => ({ t: round3(k.t), rowId: k.rowId ?? null, keyIdx: k.keyIdx ?? null, label: k.label })),
  } : null;
  const audioLayers = audio.map((c, i) => ({
    id: `audio:${i}`, type: 'audio', label: c.label, start: c.at, end: c.at + (c.dur || 0.3), color: KIND_COLORS.audio, src: c.src ?? null, synth: Boolean(c.synth), gain: c.gain ?? null, loop: Boolean(c.loop),
  }));
  return { duration, scenes: sceneNodes, loose, script: scriptLayer, audio: audioLayers };
}

/** The rows on screen, in order: loose layers, the script layer, each scene with its open layers and their open properties, then audio. */
export function flattenLayers(model, open = new Set()) {
  const out = [];
  const pushLayer = (l, depth) => {
    const expandable = l.props.length > 0;
    out.push({ ...l, depth, expandable, open: expandable && open.has(l.id) });
    if (expandable && open.has(l.id)) {
      for (const p of l.props) out.push({ type: 'prop', id: `${l.id}:${p.name}`, label: p.name, depth: depth + 1, start: l.start, end: l.end, color: l.color, keys: p.keys, layerId: l.id });
    }
  };
  for (const l of model.loose) pushLayer(l, 0);
  if (model.script) pushLayer(model.script, 0);
  for (const s of model.scenes) {
    const isOpen = !open.has(`closed:${s.id}`);
    out.push({ type: 'scene', id: `scene:${s.id}`, sceneId: s.id, label: s.label, depth: 0, start: s.start, end: s.end, color: s.color, count: s.layers.length, expandable: s.layers.length > 0, open: isOpen, keys: [] });
    if (isOpen) for (const l of s.layers) pushLayer(l, 1);
  }
  for (const a of model.audio) out.push({ ...a, depth: 0, expandable: false, open: false, keys: [] });
  return out;
}

/** The index range of rows a scroll position needs, with `overscan` rows each side. Pure. */
export function visibleSlice(total, scrollTop, viewH, rowH, overscan = 4) {
  const from = Math.min(total, Math.max(0, Math.floor(scrollTop / rowH) - overscan));
  const to = Math.min(total, Math.ceil((scrollTop + viewH) / rowH) + overscan);
  return { from, to: Math.max(from, to) };
}

/** Ruler marks that adapt to zoom: a labelled mark every `step` s, and a faint tick every frame (a fifth of a step when a frame is under 4 px). Pure. */
export function rulerScale(pps, fps) {
  const steps = [1 / fps, 2 / fps, 5 / fps, 10 / fps, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60];
  const step = steps.find((s) => s * pps >= 72) ?? 120;
  const perFrame = pps / fps;
  return { step, minor: perFrame >= 4 ? 1 / fps : step / 5, frames: perFrame >= 4, timecode: step < 1 };
}
