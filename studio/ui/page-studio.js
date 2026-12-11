// studio/ui/page-studio.js: Pitch-Black Molded Noir studio controller.
import { seekTo } from '/core/engine/page-seek.js';
import { SPRINGS, springLinear, springDuration } from '/core/motion/springs.js';
import { h } from './dom.js';
import { buildRows, worldInputs, scriptInfo } from './page-model.js';
import { EASE_VARS } from '/core/motion/presets.js';
import { easeNameOf, easeSource, loopProgress } from './page-eases.js';
import { easeMenu, reducedMotion } from './page-ease-menu.js';
import { cssToHex, fmt, quoteLike, setVar, setText } from './page-edit.js';
import { createOverlays } from './page-overlays.js';
import { createMonitor } from './page-monitor.js';
import { buildLayerModel, deriveScenes } from './layer-model.js';
import { createLayerTimeline, LABEL_W } from './layer-timeline.js';
import { buildInspector } from './inspector.js';
import { createLiveSession } from './live-session.js';
import { whyReadOnly } from './live-edit.js';

const $ = (id) => document.getElementById(id);
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const SVG_NS = 'http://www.w3.org/2000/svg';
const svgEl = (tag, attrs = {}) => {
  const el = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, String(v));
  return el;
};

const BEZIER_PRESETS = {
  land: [0.16, 1.0, 0.3, 1.0],
  snap: [0.1, 0.9, 0.2, 1.0],
  spring: [0.34, 1.35, 0.64, 1.0],
  smooth: [0.4, 0.0, 0.2, 1.0],
};

const DEFAULT_PROVIDERS = [
  { id: 'claude-code', name: 'Claude Code', hint: 'Anthropic CLI (claude)', available: true },
  { id: 'codex-cli', name: 'Codex CLI', hint: 'OpenAI CLI (codex)', available: true },
  { id: 'gemini-cli', name: 'Gemini CLI', hint: 'Google CLI (gemini)', available: true },
  { id: 'ollama', name: 'Ollama', hint: 'Local model runner', available: true },
];

const S = {
  data: null,
  films: [],
  rows: [],
  fps: 30,
  duration: 6,
  aspect: '16:9',
  overscan: true,
  t: 0,
  pps: 100,
  sel: null,
  pick: null,
  lm: null,
  quietUntil: 0,
  units: {},
  playing: false,
  win: null,
  dragging: false,
  busy: false,
  assets: [],
  assetFilter: 'all',
  attachedAssets: [],
  providers: DEFAULT_PROVIDERS,
  aiProvider: localStorage.getItem('vawe.aiProvider') || 'claude-code',
  bezier: [...BEZIER_PRESETS.land],
  bezierPreset: 'land',
  previewMode: 'live',
  pendingVideoSwitch: false,
  monitor: null,
};

let overlays = null;
let monitor = null;
let want = null;
let jobTimer = null;
let playRaf = 0;
let fastSeekCount = 0;
let rulerRect = null;
let lastPhX = NaN;
let lastPillTxt = '';
let lastReadTxt = '';
let lastAiTxt = '';
const trial = { saved: null, raf: 0 };

function say(msg, bad = false) {
  const el = $('say');
  if (!el) return;
  el.textContent = msg;
  el.classList.toggle('bad', bad);
}

async function api(url, body) {
  const r = await fetch(url, body ? { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) } : undefined);
  return r.json();
}

// ---- preview & stage -------------------------------------------------------------------------------
function dims() {
  const [w, h2] = S.data?.aspects?.[S.aspect] || [1920, 1080];
  return { w, h: h2 };
}

function fit() {
  const st = $('stage');
  const f = $('frame');
  if (!st || !f || !S.data) return;
  const { w, h: hh } = dims();
  const scaleFactor = S.overscan ? 0.78 : 0.96;
  const k = Math.max(0.05, Math.min((st.clientWidth - 28) / w, (st.clientHeight - 28) / hh) * scaleFactor);
  f.style.width = `${w}px`;
  f.style.height = `${hh}px`;
  f.style.transform = `scale(${k})`;
  f.style.setProperty('--inv', String(1 / k));
  f.style.left = `${(st.clientWidth - w * k) / 2}px`;
  f.style.top = `${(st.clientHeight - hh * k) / 2}px`;
  overlays?.invalidateGeo?.();
  overlays?.render();
}

function mountFrame() {
  const sc = $('sc');
  return new Promise((resolve) => {
    sc.onload = async () => {
      S.win = sc.contentWindow;
      S.win.document.addEventListener('click', onStageClick, true);
      try { await S.win.document.fonts.ready; } catch { /* page still seeks */ }
      await seek(S.t);
      rebuild();
      resolve();
    };
    fit();
    sc.src = `/${S.data.path}?aspect=${encodeURIComponent(S.aspect)}&r=${encodeURIComponent(S.data.rev)}`;
  });
}

function syncVideoTime(t) {
  const video = $('stage-video');
  if (!video || video.readyState < 1) return;
  if (Math.abs(video.currentTime - t) > 0.008) {
    try { video.currentTime = t; } catch { /* ignore seek before metadata */ }
  }
}

function seekPageAnimations(win, t) {
  if (!win.document?.getAnimations) return;
  const seen = win.__seekAnimations || (win.__seekAnimations = new Set());
  if (!seen.size || win.__seekAnimationsStale || ++fastSeekCount >= 30) {
    fastSeekCount = 0;
    win.__seekAnimationsStale = false;
    for (const a of win.document.getAnimations()) seen.add(a);
  }
  const ms = t * 1000;
  for (const a of seen) {
    if (a.playState === 'idle' || !a.effect?.target?.isConnected) seen.delete(a);
    else { a.pause(); a.currentTime = ms; }
  }
}

function fastSeek(t, force = false) {
  const nextT = clamp(t, 0, S.duration);
  if (!force && !S.playing && Math.abs(nextT - S.t) < 0.0005) return;
  S.t = nextT;
  paintPlayhead();
  if (S.previewMode === 'video') { syncVideoTime(S.t); return; }
  const win = S.win;
  if (!win) return;
  try {
    if (win.__pageClock) win.__pageClock.set(S.t);
    seekPageAnimations(win, S.t);
    if (typeof win.seek === 'function') win.seek(S.t);
    for (const fn of win.__vaweFrameHooks || []) fn(S.t);
  } catch { /* ignore transient iframe state during rapid seek */ }
  paintSelBoxes();
}

async function seek(t) {
  S.t = clamp(t, 0, S.duration);
  paintPlayhead();
  if (S.previewMode === 'video') { syncVideoTime(S.t); return; }
  want = S.t;
  if (S.busy || !S.win) return;
  S.busy = true;
  try {
    while (want != null) {
      const w = want;
      want = null;
      await seekTo(w, S.win);
    }
    if (!S.playing) overlays?.render();
  } catch (e) {
    say(`seek failed: ${e.message}`, true);
  } finally {
    S.busy = false;
  }
}

const px = (t) => t * S.pps;

function updateAiContext() {
  const s = selected();
  const clip = s ? s.row.label : 'no clip';
  const txt = `@${S.t.toFixed(2)}s · ${clip}`;
  if (txt === lastAiTxt) return;
  lastAiTxt = txt;
  const el = $('ai-context');
  if (el) el.textContent = txt;
}

function paintPlayhead() {
  const x = px(S.t);
  if (x !== lastPhX) {
    lastPhX = x;
    const ph = $('ph');
    if (ph) ph.style.transform = `translate3d(${x}px, 0, 0)`;
  }
  const tStr = S.t.toFixed(2);
  const pillTxt = `${tStr}s`;
  if (pillTxt !== lastPillTxt) {
    lastPillTxt = pillTxt;
    const pill = $('ph-pill');
    if (pill) pill.textContent = pillTxt;
  }
  const f = String(Math.round(S.t * S.fps)).padStart(3, '0');
  const readTxt = `${tStr}s / ${S.duration.toFixed(2)}s · f${f}`;
  if (readTxt !== lastReadTxt) {
    lastReadTxt = readTxt;
    const read = $('read');
    if (read) read.textContent = readTxt;
  }
  updateAiContext();
}

// ---- timeline & clips ------------------------------------------------------------------------------
function selected() {
  if (!S.sel) return null;
  const row = S.rows.find((r) => r.id === S.sel.row);
  return row ? { row, key: S.sel.key != null ? row.keys[S.sel.key] : null } : null;
}

function parseBezierFromText(raw) {
  const str = String(raw || '').trim();
  const m = /cubic-bezier\(\s*([-.\d]+)\s*,\s*([-.\d]+)\s*,\s*([-.\d]+)\s*,\s*([-.\d]+)\s*\)/i.exec(str);
  if (m) return { bezier: m.slice(1, 5).map(Number), preset: null };
  const name = easeNameOf(str);
  if (name === 'snap') return { bezier: [...BEZIER_PRESETS.snap], preset: 'snap' };
  if (name === 'pop' || name === 'nudge' || name === 'launch') return { bezier: [...BEZIER_PRESETS.spring], preset: 'spring' };
  if (name === 'settle' || name === 'glide' || name === 'leave') return { bezier: [...BEZIER_PRESETS.smooth], preset: 'smooth' };
  if (name) return { bezier: [...BEZIER_PRESETS.land], preset: 'land' };
  return null;
}

function clipCurveSvg(row) {
  const parsed = parseBezierFromText(row.timing?.easing?.value);
  const [x1, y1, x2, y2] = parsed?.bezier || BEZIER_PRESETS.land;
  const d = `M 2 14 C ${(2 + x1 * 28).toFixed(1)} ${(14 - y1 * 12).toFixed(1)}, ${(2 + x2 * 28).toFixed(1)} ${(14 - y2 * 12).toFixed(1)}, 30 2`;
  const svg = svgEl('svg', { class: 'clip-curve', viewBox: '0 0 32 16', 'aria-hidden': 'true' });
  svg.append(svgEl('path', { d }));
  return svg;
}

function keyHandleEl(row, key, idx, start) {
  const sel = S.sel?.row === row.id && S.sel.key === idx;
  const el = h('b', {
    class: `key${key.move ? '' : ' locked'}${sel ? ' sel' : ''}`,
    style: `left:${px(key.t - start)}px`,
    title: key.label,
  });
  el.addEventListener('pointerdown', (ev) => startKeyDrag(ev, el, row, key, idx, start));
  return el;
}

function startKeyDrag(ev, el, row, key, idx, start) {
  ev.stopPropagation();
  ev.preventDefault();
  selectClip(row.id, idx, false);
  if (!key.move) { say(whyReadOnly(row, 'offset'), true); return; }
  el.setPointerCapture(ev.pointerId);
  S.dragging = true;
  S.keyDragging = true;
  const x0 = ev.clientX;
  const t0 = key.t;
  let moved = false;
  el.onpointermove = (e) => {
    if (!moved && Math.abs(e.clientX - x0) < 2) return;
    moved = true;
    if (live.setKeyTime(row, idx, Math.max(0, t0 + (e.clientX - x0) / S.pps), false)) return;
    const t = live.rowOf(row).keys[idx].t;
    el.style.left = `${px(t - start)}px`;
    say(`${row.label}: ${t.toFixed(2)}s (f${Math.round(t * S.fps)})`);
  };
  el.onpointerup = () => {
    el.onpointermove = el.onpointerup = null;
    S.dragging = false;
    S.keyDragging = false;
    if (moved) live.flush(); else renderTimeline();
  };
}

function rowSpanOf(row) {
  if (row.span) return row.span;
  if (!row.keys.length) return [0, Math.min(1, S.duration)];
  const ts = row.keys.map((k) => k.t);
  return [Math.min(...ts), Math.max(Math.min(...ts) + 0.4, Math.max(...ts))];
}

function worldSpansOf() {
  if (S.data?.worldSpans?.length) return S.data.worldSpans;
  const mon = S.monitor || monitor?.getState?.();
  return mon?.worldSpans?.length ? mon.worldSpans : [];
}

function audioCuesOf() {
  const cues = (S.monitor || monitor?.getState?.())?.audioCues;
  if (cues?.length) return cues.map((c) => ({ at: c.at, label: c.label, src: c.src, synth: c.synth, gain: c.gain, loop: c.loop }));
  const sound = S.rows.find((r) => r.kind === 'sound');
  return (sound?.keys ?? []).map((k) => ({ at: k.t, label: k.label }));
}

function audioUrlOf(src) {
  const dir = (S.data?.path || '').split('/').slice(0, -1).join('/');
  return /^(https?:|\/)/.test(src) ? src : `/${dir}/${src}`;
}

function keyElOf(rowId, keyIdx) {
  const row = S.rows.find((r) => r.id === rowId);
  return row ? keyHandleEl(row, row.keys[keyIdx], keyIdx, 0) : h('b', { class: 'key locked' });
}

function layerModelNow() {
  const worlds = S.win ? worldInputs(S.win, S.rows) : [];
  const scenes = deriveScenes({ explicit: worldSpansOf(), worlds, duration: S.duration });
  const spectacle = S.rows.find((r) => r.kind === 'spectacle');
  const extra = spectacle ? [{ t: spectacle.keys[0].t, label: 'spectacle', rowId: spectacle.id, keyIdx: 0 }] : [];
  const script = S.win ? scriptInfo(S.win, worlds, S.duration, extra) : null;
  S.lm = buildLayerModel({ rows: S.rows, scenes, audio: audioCuesOf(), duration: S.duration, script });
  return S.lm;
}

let layerTl = null;

function ensureLayerTimeline() {
  if (layerTl) return layerTl;
  layerTl = createLayerTimeline({
    lanes: $('lanes'), grid: $('tl-grid'), ruler: $('ruler'), rows: $('tl-rows'),
    pps: () => S.pps, fps: () => S.fps, duration: () => S.duration,
    keyEl: keyElOf,
    isSelected: (item) => isPicked(item),
    pickItem,
    barDrag,
    seek: (t) => seek(t),
    audioUrl: audioUrlOf,
    work: () => S.work,
    onWork: (w) => { S.work = w; },
  });
  return layerTl;
}

function renderTimeline() {
  const tl = ensureLayerTimeline();
  if (!S.work || S.workDuration !== S.duration) { S.work = [0, S.duration]; S.workDuration = S.duration; }
  tl.setModel(layerModelNow(), S.data?.path);
  tl.render();
  monitor?.renderTimelineExtras($('ruler'), null, px, S.duration, 0);
  if ($('tl-dur')) $('tl-dur').textContent = `${S.duration.toFixed(2)}s`;
  const z = $('zslider');
  if (z) z.value = String(Math.round((100 * Math.log(S.pps / 20)) / Math.log(120)));
  paintPlayhead();
  overlays?.render();
}

function allLayers() {
  const m = S.lm;
  if (!m) return [];
  return [...m.loose, ...(m.script ? [m.script] : []), ...m.scenes.flatMap((sc) => sc.layers)];
}

const layerById = (id) => allLayers().find((l) => l.id === id) ?? null;
const layerOfRow = (rowId) => allLayers().find((l) => l.rowIds.includes(rowId)) ?? null;

function isPicked(item) {
  const p = S.pick;
  if (!p) return false;
  if (p.type === 'layer') return p.ids.has(item.layerId ?? item.id);
  if (p.type === 'key') return (item.layerId ?? item.id) === p.id;
  return (p.type === 'scene' || p.type === 'audio') && p.item.id === item.id;
}

function applyPick(pick) {
  S.pick = pick;
  const layer = pick?.type === 'layer' && pick.ids.size === 1 ? layerById([...pick.ids][0]) : null;
  if (pick?.type === 'key') S.sel = { row: pick.rowId, key: pick.key };
  else S.sel = layer?.rowIds?.length ? { row: layer.rowIds[0], key: null } : null;
  renderTimeline();
  syncBezierFromSelection();
  renderInspector();
  paintSelBoxes();
  updateAiContext();
}

function pickItem(item, additive = false) {
  if (item.type === 'scene' || item.type === 'audio') { applyPick({ type: item.type, item }); return; }
  const id = item.layerId ?? item.id;
  const ids = new Set(additive && S.pick?.type === 'layer' ? S.pick.ids : []);
  if (additive && ids.has(id)) ids.delete(id); else ids.add(id);
  applyPick(ids.size ? { type: 'layer', ids } : null);
}

function selectClip(rowId, key, redraw = true) {
  const layer = layerOfRow(rowId);
  if (!layer) return;
  if (key == null) { S.pick = { type: 'layer', ids: new Set([layer.id]) }; S.sel = { row: rowId, key: null }; }
  else { S.pick = { type: 'key', id: layer.id, rowId, key }; S.sel = { row: rowId, key }; }
  const s = selected();
  if (s?.key) seek(s.key.t);
  if (redraw) renderTimeline();
  syncBezierFromSelection();
  renderInspector();
  paintSelBoxes();
  updateAiContext();
}

function rebuild() {
  if (S.win) S.win.__seekAnimationsStale = true;
  S.rows = buildRows(S.win, S.data.model, { fps: S.fps, duration: S.duration, units: S.units });
  renderTimeline();
  syncBezierFromSelection();
  renderInspector();
  renderVars();
  renderTexts();
}

// ---- interactive cubic-bezier editor ---------------------------------------------------------------
const BZ_X0 = 24;
const BZ_W = 132;
const BZ_Y0 = 94;
const BZ_H = 76;

const bzToSvg = (nx, ny) => [BZ_X0 + nx * BZ_W, BZ_Y0 - ny * BZ_H];
const bzFromSvg = (sx, sy) => [
  +clamp((sx - BZ_X0) / BZ_W, 0, 1).toFixed(2),
  +clamp((BZ_Y0 - sy) / BZ_H, -0.45, 1.45).toFixed(2),
];

function syncBezierFromSelection() {
  const s = selected();
  const titleEl = $('bezier-title');
  if (titleEl) titleEl.textContent = s ? s.row.label : 'Easing Curve';
  const parsed = s?.row?.timing?.easing ? parseBezierFromText(s.row.timing.easing.value) : null;
  if (parsed) {
    S.bezier = parsed.bezier;
    S.bezierPreset = parsed.preset;
  }
  renderBezier();
}

function renderBezier() {
  const svg = $('bezier-svg');
  if (!svg) return;
  const [x1, y1, x2, y2] = S.bezier;
  const [p0x, p0y] = bzToSvg(0, 0);
  const [p1x, p1y] = bzToSvg(x1, y1);
  const [p2x, p2y] = bzToSvg(x2, y2);
  const [p3x, p3y] = bzToSvg(1, 1);
  const curveD = `M ${p0x} ${p0y} C ${p1x.toFixed(1)} ${p1y.toFixed(1)}, ${p2x.toFixed(1)} ${p2y.toFixed(1)}, ${p3x} ${p3y}`;
  const mistD = `${curveD} L ${p3x} ${p0y} Z`;

  const defs = svgEl('defs');
  const grad = svgEl('linearGradient', { id: 'bz-mist', x1: '0', y1: '0', x2: '0', y2: '1' });
  grad.append(
    svgEl('stop', { offset: '0%', 'stop-color': 'rgba(255,255,255,0.18)' }),
    svgEl('stop', { offset: '100%', 'stop-color': 'rgba(255,255,255,0.01)' }),
  );
  defs.append(grad);

  const box = svgEl('rect', { x: BZ_X0, y: BZ_Y0 - BZ_H, width: BZ_W, height: BZ_H, fill: 'none', class: 'bz-grid' });
  const diag = svgEl('line', { x1: p0x, y1: p0y, x2: p3x, y2: p3y, class: 'bz-diag' });
  const mist = svgEl('path', { d: mistD, fill: 'url(#bz-mist)', stroke: 'none' });
  const stem1 = svgEl('line', { x1: p0x, y1: p0y, x2: p1x, y2: p1y, class: 'bz-stem' });
  const stem2 = svgEl('line', { x1: p3x, y1: p3y, x2: p2x, y2: p2y, class: 'bz-stem' });
  const curve = svgEl('path', { d: curveD, class: 'bz-curve' });
  const a0 = svgEl('circle', { cx: p0x, cy: p0y, r: 2.5, class: 'bz-anchor' });
  const a1 = svgEl('circle', { cx: p3x, cy: p3y, r: 2.5, class: 'bz-anchor' });
  const h1 = bezierHandleEl(1, p1x, p1y);
  const h2 = bezierHandleEl(2, p2x, p2y);

  svg.replaceChildren(defs, box, diag, mist, stem1, stem2, curve, a0, a1, h1, h2);
  if ($('bezier-readout')) $('bezier-readout').textContent = S.bezier.map((n) => n.toFixed(2)).join(', ');
  document.querySelectorAll('#bezier-presets button').forEach((b) => {
    b.setAttribute('aria-pressed', String(b.dataset.preset === S.bezierPreset));
  });
}

function bezierHandleEl(idx, cx, cy) {
  const c = svgEl('circle', {
    cx: cx.toFixed(1),
    cy: cy.toFixed(1),
    r: 5.5,
    class: 'bz-handle',
    tabindex: '0',
    role: 'slider',
    'aria-label': `Bezier handle P${idx}`,
  });
  c.addEventListener('pointerdown', (ev) => dragBezierHandle(ev, idx, c));
  c.addEventListener('keydown', (ev) => keyBezierHandle(ev, idx));
  return c;
}

function dragBezierHandle(ev, idx, handle) {
  ev.preventDefault();
  const svg = $('bezier-svg');
  handle.setPointerCapture(ev.pointerId);
  handle.classList.add('dragging');
  const move = (e) => {
    const r = svg.getBoundingClientRect();
    const sx = ((e.clientX - r.left) / r.width) * 180;
    const sy = ((e.clientY - r.top) / r.height) * 112;
    const [nx, ny] = bzFromSvg(sx, sy);
    if (idx === 1) { S.bezier[0] = nx; S.bezier[1] = ny; }
    else { S.bezier[2] = nx; S.bezier[3] = ny; }
    S.bezierPreset = null;
    previewLiveBezier();
    renderBezier();
  };
  const up = () => {
    handle.classList.remove('dragging');
    handle.removeEventListener('pointermove', move);
    handle.removeEventListener('pointerup', up);
    saveBezier();
  };
  handle.addEventListener('pointermove', move);
  handle.addEventListener('pointerup', up);
}

function keyBezierHandle(ev, idx) {
  const step = ev.shiftKey ? 0.05 : 0.01;
  const dx = ev.key === 'ArrowRight' ? step : ev.key === 'ArrowLeft' ? -step : 0;
  const dy = ev.key === 'ArrowUp' ? step : ev.key === 'ArrowDown' ? -step : 0;
  if (!dx && !dy) return;
  ev.preventDefault();
  if (idx === 1) {
    S.bezier[0] = +clamp(S.bezier[0] + dx, 0, 1).toFixed(2);
    S.bezier[1] = +clamp(S.bezier[1] + dy, -0.45, 1.45).toFixed(2);
  } else {
    S.bezier[2] = +clamp(S.bezier[2] + dx, 0, 1).toFixed(2);
    S.bezier[3] = +clamp(S.bezier[3] + dy, -0.45, 1.45).toFixed(2);
  }
  S.bezierPreset = null;
  renderBezier();
  saveBezier();
}

function previewLiveBezier() {
  const effect = selected()?.row?.animation?.effect;
  if (!effect) return;
  const css = `cubic-bezier(${S.bezier.map((n) => n.toFixed(2)).join(', ')})`;
  try {
    effect.updateTiming({ easing: css });
    if (!S.busy) seek(S.t);
  } catch { /* ignore invalid temporary curve */ }
}

function saveBezier() {
  const css = `cubic-bezier(${S.bezier.map((n) => n.toFixed(2)).join(', ')})`;
  const row = selected()?.row;
  if (!row?.timing) { say(`previewing ${css}`); return; }
  if (!live.setTiming(row, 'easing', css, true)) say(`easing ${css}`);
}

function initBezierEditor() {
  document.querySelectorAll('#bezier-presets button').forEach((btn) => {
    btn.addEventListener('click', () => {
      const name = btn.dataset.preset;
      if (!BEZIER_PRESETS[name]) return;
      S.bezier = [...BEZIER_PRESETS[name]];
      S.bezierPreset = name;
      renderBezier();
      saveBezier();
    });
  });
  renderBezier();
}

// ---- write-back & undo -----------------------------------------------------------------------------
async function commit(edits) {
  if (!edits?.length) { say('computed in source, edit with AI Director', true); return; }
  const res = await api('/api/edit', { edits, path: S.data?.path });
  if (!res.ok) { say(res.error, true); return; }
  adopt(res);
  await mountFrame();
  say('saved');
}

function adopt(res) {
  const switched = S.data && res.path !== S.data.path;
  S.data = res;
  S.fps = Number(res.model.meta.fps) || 30;
  S.duration = Number(res.model.meta.duration) || 6;
  if (switched) {
    S.sel = null;
    S.t = 0;
    S.aspect = res.aspect || S.aspect;
    if (S.previewMode === 'video') setPreviewMode('live');
    syncAspectButtons();
  }
  const canUndo = !res.undo;
  if ($('undo')) $('undo').disabled = canUndo;
  if ($('redo')) $('redo').disabled = !res.redo;
  if ($('ai-undo-btn')) $('ai-undo-btn').disabled = canUndo;
  if ($('pagepath')) $('pagepath').textContent = res.path;
  if ($('film-select')) {
    $('film-select').value = res.path;
    $('film-select').title = res.path;
  }
  if ($('fps-toggle')) $('fps-toggle').textContent = `${S.fps}fps`;
  overlays?.clearCache();
}

async function stepHistory(verb, done) {
  await live.flush();
  S.quietUntil = Date.now() + 2500;
  const res = await api(`/api/${verb}`, {});
  if (!res.ok) { say(res.error || `nothing to ${verb}`, true); return; }
  adopt(res);
  await mountFrame();
  S.quietUntil = Date.now() + 1500;
  say(done);
}

const undo = () => stepHistory('undo', 'undone');
const redo = () => stepHistory('redo', 'redone');

// ---- live editing: the page changes as you drag, the file is written when you let go ---------------
let repaintRaf = 0;

function repaintLive() {
  if (repaintRaf) return;
  repaintRaf = requestAnimationFrame(() => {
    repaintRaf = 0;
    fastSeek(S.t, true);
    if (!S.keyDragging) renderTimeline();
    renderInspector();
  });
}

const live = createLiveSession({ S, api, say, adopt, rebuild, repaint: repaintLive, remount: () => mountFrame() });
let gesture = null;

const rowById = (id) => S.rows.find((r) => r.id === id) ?? null;
const rowsOf = (layer) => layer.rowIds.map(rowById).filter((r) => r?.timing);

function setLayerTimes(layers, change, final) {
  for (const l of layers) {
    const fresh = layerById(l.id) ?? l;
    for (const row of rowsOf(fresh)) {
      const next = change(row, fresh);
      if (next.delay != null) live.setTiming(row, 'delay', Math.max(0, next.delay), false);
      if (next.duration != null) live.setTiming(row, 'duration', Math.max(0.05, next.duration), false);
    }
  }
  if (final) live.flush();
}

const setLayerStart = (layer, v, final) => setLayerTimes([layer], (r, l) => ({ delay: r.timing.delay.value + (v - l.start) }), final);
const setLayerDuration = (layer, v, final) => setLayerTimes([layer], (r, l) => ({ duration: r.timing.duration.value + (v - (l.end - l.start)) }), final);
const setLayersDuration = (layers, v, final) => layers.forEach((l, i) => setLayerDuration(l, v, final && i === layers.length - 1));

function shiftLayers(layers, v, final) {
  const dt = v - (S.shiftApplied ?? 0);
  S.shiftApplied = final ? 0 : v;
  setLayerTimes(layers, (r) => ({ delay: r.timing.delay.value + dt }), final);
}

function cueFor(item) {
  const key = S.rows.filter((r) => r.kind === 'sound').flatMap((r) => r.keys).find((k) => Math.abs(k.t - item.start) < 0.002 && k.label.startsWith(item.label));
  return key ?? null;
}

function setCueStart(item, cue, v, final) {
  if (final && cue?.move) live.writeNow(cue.move(Math.max(0, v)));
}

function barChange(mode, dt, b) {
  if (mode === 'move') return { delay: b.delay + dt };
  if (mode === 'out') return { duration: b.duration + dt };
  const d = Math.min(Math.max(dt, -b.delay), b.duration - 0.05);
  return { delay: b.delay + d, duration: b.duration - d };
}

function startGesture(item, mode) {
  if (item.type === 'audio') {
    const cue = cueFor(item);
    if (!cue?.move) { say('the cue start is not a literal data-at', true); return null; }
    let at = item.start;
    return { move: (dt) => { at = item.start + dt; say(`${item.label}: ${Math.max(0, at).toFixed(2)}s`); }, done: (ok) => { if (ok) setCueStart(item, cue, at, true); } };
  }
  const ids = S.pick?.type === 'layer' && S.pick.ids.has(item.id) ? [...S.pick.ids] : [item.id];
  const layers = ids.map(layerById).filter(Boolean);
  const base = new Map(layers.flatMap((l) => rowsOf(l)).map((r) => [r.id, { delay: r.timing.delay.value, duration: r.timing.duration.value }]));
  if (!base.size) { say('this layer has no animation timing in the source to move', true); return null; }
  return {
    move: (dt) => {
      for (const [id, b] of base) {
        const row = rowById(id);
        const next = barChange(mode, dt, b);
        if (next.delay != null) live.setTiming(row, 'delay', Math.max(0, next.delay), false);
        if (next.duration != null) live.setTiming(row, 'duration', Math.max(0.05, next.duration), false);
      }
    },
    done: (ok) => { if (ok) live.flush(); },
  };
}

function barDrag(item, mode, phase, dt) {
  if (phase === 'start') { gesture = startGesture(item, mode); return; }
  if (!gesture) return;
  if (phase === 'move') gesture.move(dt);
  else { gesture.done(phase === 'end'); gesture = null; }
}

// ---- stage selection: click an element to pick its layer, and a box around the picked layers ---------
function pickedRows() {
  const p = S.pick;
  if (!p) return [];
  if (p.type === 'key') return [rowById(p.rowId)];
  if (p.type !== 'layer') return [];
  return [...p.ids].flatMap((id) => (layerById(id)?.rowIds ?? []).map(rowById));
}

function paintSelBoxes() {
  const box = $('sel-boxes');
  if (!box) return;
  const els = [...new Set(pickedRows().map((r) => r?.animation?.effect?.target).filter((el) => el?.isConnected))].slice(0, 12);
  if (!els.length && !box.childElementCount) return;
  box.replaceChildren(...els.map((el) => {
    const r = el.getBoundingClientRect();
    return h('i', { style: `left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px` });
  }));
}

function onStageClick(e) {
  for (const el of S.win.document.elementsFromPoint(e.clientX, e.clientY)) {
    const row = S.rows.find((r) => r.animation?.effect?.target === el);
    const layer = row && layerOfRow(row.id);
    if (layer) { pickItem(layer, e.shiftKey || e.metaKey || e.ctrlKey); return; }
  }
  applyPick(null);
}

// ---- properties panel --------------------------------------------------------------------------------
const pickKey = () => JSON.stringify(S.pick, (k, v) => (v instanceof Set ? [...v] : (k === 'item' ? v.id : v)));

function valueAt(layer, name) {
  const el = rowById(layer.rowIds[0])?.animation?.effect?.target;
  if (!el?.isConnected) return '';
  const prop = { colour: 'color', size: 'width', mask: 'clipPath' }[name] ?? name;
  return String(el.ownerDocument.defaultView.getComputedStyle(el)[prop] ?? '').slice(0, 48);
}

function inspectorCtx() {
  const { w, h: hh } = dims();
  return {
    pick: S.pick, film: { duration: S.duration, fps: S.fps, size: `${w} x ${hh}`, aspect: S.aspect },
    layerById, rowById, why: whyReadOnly, cueFor,
    setTiming: (row, field, v, final) => live.setTiming(row, field, v, final),
    setKeyTime: (row, idx, t, final) => live.setKeyTime(row, idx, t, final),
    setLayerStart, setLayerDuration, setLayersDuration, shiftLayers, setCueStart,
    easingField: (row) => easingField(row.timing, row),
    declField: (d) => textField(d.name, d.text, (t) => commit([{ start: d.start, end: d.end, expect: d.text, text: t }])),
    valueAt,
    curve: S.pick?.type === 'key' && selected()?.row?.timing ? $('bezier-editor') : null,
  };
}

function renderInspector() {
  const body = $('insp-body');
  if (!body) return;
  const key = pickKey();
  const editing = document.body.classList.contains('scrub-on') || (body.contains(document.activeElement) && document.activeElement !== body);
  if (editing && body.dataset.pick === key) return;
  body.dataset.pick = key;
  $('curve-holder')?.append($('bezier-editor'));
  body.replaceChildren(...buildInspector(inspectorCtx()).filter(Boolean));
}

// ---- edit tab ---------------------------------------------------------------------------------------
function numField(label, value, onchange, step = 0.01) {
  const input = h('input', { type: 'number', step, value: fmt(value, 4) });
  input.addEventListener('change', () => onchange(parseFloat(input.value)));
  return h('label', { class: 'fld' }, h('span', {}, label), input);
}

function textField(label, value, onchange) {
  const input = h('input', { type: 'text', value });
  input.addEventListener('change', () => onchange(input.value));
  return h('label', { class: 'fld' }, h('span', {}, label), input);
}

function colorField(label, text, onchange, wrap = (s) => s) {
  const raw = text.replace(/^['"]|['"]$/g, '');
  const pick = h('input', { type: 'color', value: cssToHex(raw) });
  const box = h('input', { type: 'text', value: raw });
  pick.addEventListener('input', () => { box.value = pick.value; });
  pick.addEventListener('change', () => onchange(wrap(pick.value)));
  box.addEventListener('change', () => onchange(wrap(box.value)));
  return h('div', { class: 'fld' }, h('span', {}, label), h('div', { class: 'line' }, pick, box));
}

function tryEase(row, name) {
  const effect = row.animation?.effect;
  if (!effect) return;
  trial.saved ??= { effect, easing: effect.getTiming().easing, t: S.t };
  if (S.playing) play();
  effect.updateTiming({ easing: EASE_VARS[name] });
  cancelAnimationFrame(trial.raf);
  const [lo, hi] = rowSpanOf(row);
  if (reducedMotion() || hi <= lo) { seek((lo + hi) / 2); return; }
  const t0 = performance.now();
  const tick = (now) => { seek(lo + loopProgress((now - t0) / 1000, hi - lo) * (hi - lo)); trial.raf = requestAnimationFrame(tick); };
  trial.raf = requestAnimationFrame(tick);
}

function restoreEase() {
  cancelAnimationFrame(trial.raf);
  const saved = trial.saved;
  trial.saved = null;
  if (!saved) return;
  saved.effect.updateTiming({ easing: saved.easing });
  seek(saved.t);
}

function easingField(timing, row) {
  const cur = String(timing.easing.value || 'linear').trim();
  const springs = Object.entries(SPRINGS).map(([name, { k, d }]) => ({ name, k, d, css: springLinear(k, d) }));
  const spring = springs.find((s) => s.css === cur.replace(/^['"]|['"]$/g, ''));
  const menu = easeMenu({
    current: cur,
    durationS: row.span ? row.span[1] - row.span[0] : timing.duration.value,
    onTry: (name) => tryEase(row, name),
    onRestore: restoreEase,
    onPick: (name) => { restoreEase(); commit(timing.easing.setNamed?.(name)); },
  });
  const sel = h('select', {}, spring ? null : h('option', { value: '', selected: true }, 'spring preset...'),
    ...springs.map((s) => h('option', { value: s.name, selected: s === spring }, `spring ${s.name}`)));
  sel.addEventListener('change', () => {
    const s = springs.find((x) => x.name === sel.value);
    if (s) commit([...(timing.easing.set?.(s.css) || []), ...(timing.duration.set?.(springDuration(s.k, s.d)) || [])]);
  });
  return h('div', { class: 'fld' }, h('span', {}, 'easing'), menu, sel);
}

function renderKeyValueField(key) {
  const v = key.value;
  if (!v) return null;
  if (v.kind === 'number') return numField('value', v.num, (n) => commit(key.setValue(fmt(n))));
  if (v.kind === 'color') return colorField('value', v.text, (t) => commit(key.setValue(t)), (t) => quoteLike(v, t));
  if (v.kind === 'string' && easeNameOf(v.str)) {
    const menu = easeMenu({ current: v.str, durationS: 0.6, onPick: (name) => commit(key.setValue(easeSource(name, 'name', { lit: v }))) });
    return h('div', { class: 'fld' }, h('span', {}, 'ease'), menu);
  }
  return textField('value', v.text, (t) => commit(key.setValue(t)));
}

function renderVars() {
  const box = $('tab-vars');
  if (!box) return;
  const vars = S.data.model.vars;
  box.replaceChildren(...(vars.length ? vars.map((v) => (v.color
    ? colorField(v.name, v.text, (t) => commit(setVar(v, t)))
    : textField(v.name, v.text, (t) => commit(setVar(v, t))))) : [h('p', { class: 'note' }, 'No :root CSS custom properties.')]));
}

function renderTexts() {
  const box = $('tab-text');
  if (!box) return;
  const texts = S.data.model.texts;
  box.replaceChildren(...(texts.length ? texts.map((t) => {
    const area = h('textarea', { rows: Math.min(4, t.text.split('\n').length + 1) }, t.text);
    area.addEventListener('change', () => commit(setText(t, area.value)));
    return h('label', { class: 'fld' }, h('span', {}, t.owner), area);
  }) : [h('p', { class: 'note' }, 'No editable text nodes.')]));
}

function showTab(name) {
  const active = name === 'edit' ? 'edit' : 'ai';
  document.querySelectorAll('#rail-tabs button').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.tab === active)));
  $('tab-ai').hidden = active !== 'ai';
  $('tab-edit').hidden = active !== 'edit';
}

// ---- assets panel ----------------------------------------------------------------------------------
function assetKindOf(item) {
  const name = String(item.name || item.path || '').toLowerCase();
  const type = String(item.type || item.mime || item.kind || '').toLowerCase();
  if (type === 'svg' || name.endsWith('.svg')) return 'svg';
  if (type === 'sound' || type.startsWith('audio') || /\.(mp3|wav|ogg|m4a|aac)$/.test(name)) return 'sound';
  return 'image';
}

async function loadAssets() {
  try {
    const r = await fetch(`/api/assets?page=${encodeURIComponent(S.data?.path || '')}`);
    if (r.ok) {
      const data = await r.json();
      const list = Array.isArray(data) ? data : (data.assets || []);
      S.assets = list.map((a, i) => ({
        id: a.id || a.relPath || a.path || `asset-${i}`,
        name: a.name || (a.relPath || a.path)?.split('/').pop() || 'asset',
        url: a.url || (a.relPath ? `/${a.relPath}` : a.path ? `/${a.path}` : ''),
        kind: assetKindOf(a),
      }));
    }
  } catch { /* server may not implement /api/assets yet */ }
  renderAssets();
}

function renderAssets() {
  const grid = $('asset-grid');
  if (!grid) return;
  const items = S.assets.filter((a) => S.assetFilter === 'all' || a.kind === S.assetFilter);
  if (!items.length) {
    grid.replaceChildren(h('div', { class: 'asset-empty' }, 'No assets yet. Import an image, SVG, or sound to attach to AI Director.'));
    return;
  }
  grid.replaceChildren(...items.map((item) => {
    const attached = S.attachedAssets.some((x) => x.id === item.id);
    const thumb = item.kind === 'sound'
      ? h('div', { class: 'asset-thumb' }, 'AUDIO')
      : (item.url ? h('div', { class: 'asset-thumb' }, h('img', { src: item.url, alt: item.name })) : h('div', { class: 'asset-thumb' }, item.kind.toUpperCase()));
    return h('button', {
      type: 'button',
      role: 'listitem',
      class: `asset-item${attached ? ' attached' : ''}`,
      title: `Attach ${item.name} to AI Director`,
      'data-asset-id': item.id,
    }, thumb, h('span', { class: 'asset-name' }, item.name), h('span', { class: 'asset-kind' }, item.kind));
  }));
}

function handleAssetGridClick(e) {
  const btn = e.target.closest('.asset-item[data-asset-id]');
  if (!btn) return;
  const item = S.assets.find((a) => String(a.id) === btn.dataset.assetId);
  if (item) toggleAttachAsset(item);
}

function toggleAttachAsset(item) {
  const idx = S.attachedAssets.findIndex((a) => a.id === item.id);
  if (idx >= 0) S.attachedAssets.splice(idx, 1);
  else S.attachedAssets.push(item);
  renderAssets();
  renderAttachedChips();
}

function renderAttachedChips() {
  const box = $('attached-assets');
  if (!box) return;
  box.hidden = !S.attachedAssets.length;
  box.replaceChildren(...S.attachedAssets.map((a) => h('span', { class: 'asset-chip' },
    h('span', {}, a.name),
    h('button', { type: 'button', 'aria-label': `Remove ${a.name}`, onclick: () => toggleAttachAsset(a) }, 'x'))));
}

async function uploadAssets(files) {
  if (!files?.length) return;
  for (const file of files) {
    let uploaded = false;
    try {
      const form = new FormData();
      form.append('file', file);
      if (S.data?.path) form.append('path', S.data.path);
      const r = await fetch('/api/assets/upload', { method: 'POST', body: form });
      if (r.ok) {
        const res = await r.json();
        S.assets.unshift({
          id: res.id || res.path || `${file.name}-${Date.now()}`,
          name: res.name || file.name,
          url: res.url || (res.path ? `/${res.path}` : URL.createObjectURL(file)),
          kind: assetKindOf({ name: file.name, type: file.type }),
        });
        uploaded = true;
      }
    } catch { /* local fallback below */ }
    if (!uploaded) {
      S.assets.unshift({
        id: `local-${Date.now()}-${file.name}`,
        name: file.name,
        url: URL.createObjectURL(file),
        kind: assetKindOf({ name: file.name, type: file.type }),
      });
    }
  }
  renderAssets();
  say(`imported ${files.length} asset${files.length > 1 ? 's' : ''}`);
}

// ---- AI Director & BYO AI providers ----------------------------------------------------------------
function renderProviderPill() {
  const p = S.providers.find((x) => x.id === S.aiProvider) || S.providers[0];
  if ($('ai-sub-label')) $('ai-sub-label').textContent = p ? p.name : 'BYO AI';
  if ($('ai-sub-dot')) $('ai-sub-dot').className = `status-dot ${p?.available === false ? 'warn' : 'ok'}`;
}

function renderAiModal() {
  const list = $('ai-provider-list');
  if (!list) return;
  list.replaceChildren(...S.providers.map((p) => {
    const active = p.id === S.aiProvider;
    return h('button', {
      type: 'button',
      class: `provider-row${active ? ' active' : ''}`,
      onclick: () => selectAiProvider(p.id),
    },
    h('span', { class: 'provider-info' },
      h('span', { class: `status-dot ${p.available === false ? 'warn' : 'ok'}` }),
      h('span', {}, h('b', {}, p.name), h('small', {}, p.hint || p.id))),
    h('span', { class: 'provider-tag' }, active ? 'ACTIVE' : 'Select'));
  }));
}

async function loadAiProviders() {
  try {
    const r = await fetch('/api/ai/providers');
    if (r.ok) {
      const data = await r.json();
      const list = Array.isArray(data) ? data : data.providers;
      if (Array.isArray(list) && list.length) S.providers = list;
      if (data.active) S.aiProvider = data.active;
    }
  } catch { /* use defaults */ }
  renderProviderPill();
  renderAiModal();
}

async function selectAiProvider(id) {
  S.aiProvider = id;
  localStorage.setItem('vawe.aiProvider', id);
  try {
    await fetch('/api/ai/select', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ provider: id }) });
  } catch { /* local preference still saved */ }
  renderProviderPill();
  renderAiModal();
  say(`AI provider: ${id}`);
}

function appendAiReplyCard(replyText) {
  const log = $('chatlog');
  const p = h('p', {}, replyText);
  const undoBtn = h('button', { type: 'button', class: 'btn-noir btn-xs', onclick: undo }, 'Undo');
  const card = h('div', { class: 'ai-reply-card' }, p, h('div', { class: 'ai-reply-actions' }, undoBtn));
  log.append(card);
  log.scrollTop = log.scrollHeight;
  return p;
}

async function readSseReply(res, replyEl) {
  const reader = res.body.getReader();
  const dec = new TextDecoder();
  const log = $('chatlog');
  let buf = '';
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    buf += dec.decode(value, { stream: true });
    let i;
    while ((i = buf.indexOf('\n\n')) >= 0) {
      const block = buf.slice(0, i);
      buf = buf.slice(i + 2);
      const ev = /^event: (.*)$/m.exec(block)?.[1];
      const data = JSON.parse(/^data: (.*)$/m.exec(block)?.[1] || '{}');
      if (ev === 'text') replyEl.textContent = data.text;
      if (ev === 'done' && data.error) replyEl.textContent += `\n${data.error}`;
      log.scrollTop = log.scrollHeight;
    }
  }
}

async function sendChat() {
  const input = $('chatinput');
  const text = input.value.trim();
  if (!text) return;
  input.value = '';
  const log = $('chatlog');
  log.append(h('p', { class: 'me' }, text));
  const replyEl = appendAiReplyCard('Thinking...');
  const s = selected();
  const assetNote = S.attachedAssets.length ? `, attached assets: ${S.attachedAssets.map((a) => a.name).join(', ')}` : '';
  const prompt = `${text}\n\n(studio context: playhead at ${S.t.toFixed(3)}s, frame ${Math.round(S.t * S.fps)}${s ? `, selected row ${s.row.label}` : ''}${assetNote})`;

  $('tab-ai')?.classList.add('is-thinking');
  $('chatstop').hidden = false;
  try {
    let res = await fetch('/api/ai/prompt', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ prompt: text, fullPrompt: prompt, path: S.data?.path, provider: S.aiProvider, assets: S.attachedAssets, t: S.t, clip: s?.row.label || null }),
    });
    if (res.status === 404) {
      res = await fetch('/api/chat', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ prompt }) });
    }
    const ctype = res.headers.get('content-type') || '';
    if (!res.ok) {
      const errData = await res.json().catch(() => ({ error: `HTTP ${res.status}` }));
      replyEl.textContent = errData.error || 'Request failed';
    } else if (ctype.includes('text/event-stream') && res.body) {
      replyEl.textContent = '';
      await readSseReply(res, replyEl);
    } else {
      const data = await res.json();
      replyEl.textContent = data.reply || data.text || data.message || 'Done.';
    }
  } catch (e) {
    replyEl.textContent = e.message;
  } finally {
    $('chatstop').hidden = true;
    $('tab-ai')?.classList.remove('is-thinking');
    log.scrollTop = log.scrollHeight;
  }
}

// ---- transport, preview mode, scrubbing & export jobs ----------------------------------------------
function syncPreviewModeUi() {
  const ctrl = $('preview-mode');
  if (!ctrl) return;
  const btns = ctrl.querySelectorAll('button');
  if (btns.length) {
    btns.forEach((b) => {
      const isVideo = /^(video|mp4|rust)$/i.test(b.dataset.mode || '');
      b.setAttribute('aria-pressed', String(isVideo === (S.previewMode === 'video')));
    });
  } else {
    ctrl.setAttribute('aria-pressed', String(S.previewMode === 'video'));
  }
}

let previewPollTimer = 0;

function preloadPreviewVideo(rev) {
  const video = $('stage-video');
  if (!video || !rev || S.previewRev === rev) return;
  S.previewRev = rev;
  video.playsInline = true;
  video.preload = 'auto';
  video.src = `/api/preview-mp4?r=${rev}`;
  video.load();
}

function showVideoSurface(on) {
  const video = $('stage-video');
  const sc = $('sc');
  if (!video) return;
  video.hidden = !on;
  if (sc) sc.hidden = on;
}

async function ensurePreviewMp4(trigger = true) {
  clearTimeout(previewPollTimer);
  try {
    const st = await api('/api/preview-status');
    S.previewReady = Boolean(st.fresh && st.rev);
    S.previewRendering = Boolean(st.rendering);
    if (st.ready && st.rev) {
      preloadPreviewVideo(st.rev);
      if (st.fresh && S.playWhenReady && S.playing) {
        S.playWhenReady = false;
        stopPlayLoops();
        S.previewMode = 'video';
        showVideoSurface(true);
        syncPreviewModeUi();
        startVideoPlayLoop();
        say('playing rendered preview');
      }
    }
    if (st.error) {
      S.playWhenReady = false;
      say(`Preview render failed: ${st.error}`, true);
    }
    let started = false;
    if (!st.fresh && !st.rendering && trigger) {
      await api('/api/preview-render', { aspect: S.aspect });
      S.previewRendering = true;
      started = true;
    }
    if ((st.rendering || started) && !st.error) {
      previewPollTimer = setTimeout(() => ensurePreviewMp4(false), 700);
    }
  } catch { /* server may be restarting */ }
}

function activateVideoPreview() {
  const video = $('stage-video');
  if (!video) { say('stage video element unavailable', true); return; }
  S.previewMode = 'video';
  S.pendingVideoSwitch = false;
  showVideoSurface(true);
  if (!video.src || !S.previewRev) preloadPreviewVideo(Date.now());
  const targetT = S.t;
  const land = () => {
    try { video.currentTime = clamp(targetT, 0, video.duration || S.duration); } catch { /* ignore */ }
    if (S.playing) startVideoPlayLoop();
  };
  if (video.readyState >= 1) land();
  else video.onloadedmetadata = land;
  syncPreviewModeUi();
  say('Rust MP4 preview active');
}

async function setPreviewMode(mode) {
  const next = /^(video|mp4|rust)$/i.test(mode || '') ? 'video' : 'live';
  const video = $('stage-video');
  if (next === 'live') {
    S.forceLive = true;
    S.previewMode = 'live';
    S.pendingVideoSwitch = false;
    if (video) video.pause();
    showVideoSurface(false);
    syncPreviewModeUi();
    if (S.playing) startLivePlayLoop();
    else await seek(S.t);
    return;
  }
  S.forceLive = false;
  if (!video) return;
  const st = await api('/api/preview-status').catch(() => ({ ready: false }));
  if (st.ready && st.rev) {
    preloadPreviewVideo(st.rev);
    activateVideoPreview();
    if (!st.fresh) ensurePreviewMp4(true);
    return;
  }
  S.pendingVideoSwitch = true;
  say('Rendering preview MP4...');
  await ensurePreviewMp4(true);
}

let playTimer = 0;

function stopPlayLoops() {
  cancelAnimationFrame(playRaf);
  clearTimeout(playTimer);
  playRaf = 0;
  playTimer = 0;
}

function startLivePlayLoop() {
  stopPlayLoops();
  let last = performance.now();
  const step = () => {
    if (!S.playing || S.previewMode !== 'live') return;
    const now = performance.now();
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;
    const t0 = performance.now();
    const next = S.t + dt;
    fastSeek(next >= S.duration ? 0 : next);
    const cost = performance.now() - t0;
    const delay = Math.max(33 - cost, cost >= 12 ? Math.min(60, Math.round(cost)) : 16);
    playTimer = setTimeout(() => {
      if (S.playing && S.previewMode === 'live') playRaf = requestAnimationFrame(step);
    }, delay);
  };
  playTimer = setTimeout(() => {
    if (S.playing && S.previewMode === 'live') playRaf = requestAnimationFrame(step);
  }, 16);
}

function startVideoPlayLoop() {
  cancelAnimationFrame(playRaf);
  const video = $('stage-video');
  if (!video) return;
  if (video.currentTime >= S.duration - 0.04) video.currentTime = 0;
  video.play().catch(() => {});
  const tick = () => {
    if (!S.playing || S.previewMode !== 'video') return;
    if (video.ended || video.currentTime >= S.duration) {
      video.currentTime = 0;
      video.play().catch(() => {});
    }
    S.t = clamp(video.currentTime, 0, S.duration);
    paintPlayhead();
    playRaf = requestAnimationFrame(tick);
  };
  playRaf = requestAnimationFrame(tick);
}

function play() {
  S.playing = !S.playing;
  const btn = $('play');
  if (btn) btn.setAttribute('aria-label', S.playing ? 'pause' : 'play');
  const icon = $('play-icon');
  if (icon) {
    icon.innerHTML = S.playing
      ? '<rect x="5.5" y="4" width="3" height="12" rx="0.8"/><rect x="11.5" y="4" width="3" height="12" rx="0.8"/>'
      : '<path d="M6.5 4v12l10-6z"/>';
  }
  if (!S.playing) {
    S.playWhenReady = false;
    stopPlayLoops();
    const video = $('stage-video');
    if (video && !video.hidden) {
      video.pause();
      S.t = clamp(video.currentTime, 0, S.duration);
      S.previewMode = 'live';
      showVideoSurface(false);
      syncPreviewModeUi();
    }
    seek(S.t);
    return;
  }
  if (!S.forceLive && S.previewReady) {
    S.previewMode = 'video';
    showVideoSurface(true);
    syncPreviewModeUi();
    const video = $('stage-video');
    if (video && video.readyState >= 1) {
      try { video.currentTime = S.t >= S.duration - 0.04 ? 0 : S.t; } catch { /* ignore */ }
    }
    startVideoPlayLoop();
    return;
  }
  if (!S.forceLive) {
    S.playWhenReady = true;
    say('Rendering preview MP4, playing live meanwhile...');
    ensurePreviewMp4(true);
  }
  startLivePlayLoop();
}

function refreshRulerRect() {
  const r = $('ruler');
  rulerRect = r ? r.getBoundingClientRect() : null;
}

function scrub(ev) {
  ev.preventDefault();
  refreshRulerRect();
  const left = rulerRect ? rulerRect.left : 0;
  const move = (e) => {
    fastSeek((e.clientX - left) / S.pps);
  };
  move(ev);
  const up = () => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    if (!S.playing) seek(S.t);
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
}

function zoom(k) { S.pps = clamp(S.pps * k, 20, 2400); renderTimeline(); }
function fitZoom() {
  const w = $('lanes')?.clientWidth || 640;
  S.pps = Math.max(24, (w - LABEL_W - 40) / S.duration);
}

async function startJob(kind, slug) {
  let res = await api('/api/job', { kind, aspect: S.aspect });
  if (!res.ok && slug) {
    const alt = await fetch(`/api/export/${slug}`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ aspect: S.aspect }) }).catch(() => null);
    if (alt?.ok) res = await alt.json();
  }
  if (!res.ok) { say(res.error || 'export failed', true); return; }
  const pop = $('export-popover');
  if (pop) pop.hidden = false;
  $('export-btn')?.setAttribute('aria-expanded', 'true');
  pollJob();
}

async function pollJob() {
  clearTimeout(jobTimer);
  const { job } = await api('/api/job');
  if (!job) return;
  const pill = $('export-job-pill');
  const log = $('joblog');
  if (pill) pill.textContent = job.running ? 'RUNNING' : job.code === 0 ? 'DONE' : `ERR ${job.code}`;
  if (log) {
    log.hidden = !job.lines.length;
    log.textContent = job.lines.slice(-16).join('\n');
    log.scrollTop = log.scrollHeight;
  }
  if (job.running) {
    jobTimer = setTimeout(pollJob, 1000);
  } else {
    monitor?.refresh();
    if (S.pendingVideoSwitch) {
      S.pendingVideoSwitch = false;
      if (job.code === 0) setPreviewMode('video');
    }
  }
}

// ---- films, aspects, modals & command palette ------------------------------------------------------
function syncAspectButtons() {
  document.querySelectorAll('#aspects button').forEach((b) => {
    b.setAttribute('aria-pressed', String(b.dataset.aspect === S.aspect));
  });
}

function renderAspects(aspects) {
  const keys = ['16:9', '9:16', '1:1'];
  if (S.aspect && !keys.includes(S.aspect) && aspects[S.aspect]) keys.push(S.aspect);
  $('aspects').replaceChildren(...keys.map((a) => h('button', {
    type: 'button',
    'aria-pressed': String(a === S.aspect),
    'data-aspect': a,
    onclick: async () => {
      S.aspect = a;
      syncAspectButtons();
      overlays?.clearCache();
      await mountFrame();
    },
  }, a)));
}

async function loadFilms() {
  const sel = $('film-select');
  if (!sel) return;
  const data = await api('/api/films');
  if (!data?.films) return;
  S.films = data.films;
  const mine = data.films.filter((f) => !f.example);
  const examples = data.films.filter((f) => f.example);
  const opt = (f) => h('option', { value: f.page, selected: f.page === data.current }, f.example ? `${f.name} (example)` : f.name);
  const nodes = [];
  if (mine.length) nodes.push(h('optgroup', { label: 'Films' }, ...mine.map(opt)));
  if (examples.length) nodes.push(h('optgroup', { label: 'Examples' }, ...examples.map(opt)));
  if (data.current && !data.films.some((f) => f.page === data.current)) {
    nodes.unshift(h('option', { value: data.current, selected: true }, data.current));
  }
  sel.replaceChildren(...nodes);
  sel.value = data.current;
  sel.title = data.current;
}

async function reloadActivePage() {
  const fresh = await api('/api/page');
  if (fresh.error) { say(fresh.error, true); return false; }
  S.t = 0;
  S.previewReady = false;
  S.previewRev = 0;
  S.playWhenReady = false;
  lastPhX = -1;
  lastPillTxt = '';
  lastReadTxt = '';
  lastAiTxt = '';
  adopt(fresh);
  const sel = $('film-select');
  if (sel && fresh.path) { sel.value = fresh.path; sel.title = fresh.path; }
  if (fresh.path) document.title = `vawe studio · ${fresh.path}`;
  paintPlayhead();
  await mountFrame();
  await monitor?.refresh();
  await loadAssets();
  ensurePreviewMp4(false);
  return true;
}

async function switchFilm(page) {
  if (!page || page === S.data?.path) return;
  const res = await api('/api/switch', { page });
  if (!res.ok) { say('could not switch film', true); return; }
  if (await reloadActivePage()) say(`switched to ${page}`);
}

function wireDialogClose(dialog, closeIds) {
  for (const id of closeIds) $(id)?.addEventListener('click', () => dialog.close());
  dialog.addEventListener('click', (e) => { if (e.target === dialog) dialog.close(); });
}

async function submitNewFilm(ev) {
  ev.preventDefault();
  const errEl = $('nf-error');
  const btn = $('nf-submit');
  errEl.hidden = true;
  btn.disabled = true;
  btn.textContent = 'Creating...';
  try {
    const res = await api('/api/new-film', { name: $('nf-name').value.trim(), request: $('nf-request').value.trim(), aspect: $('nf-aspect').value });
    if (!res.ok) { errEl.textContent = res.error || 'Could not create film'; errEl.hidden = false; return; }
    $('new-film-modal').close();
    await loadFilms();
    if (await reloadActivePage()) say(`created ${res.page}`);
  } finally {
    btn.disabled = false;
    btn.textContent = 'Create Film';
  }
}

function cmdItems(query) {
  const q = query.trim().toLowerCase();
  const base = [
    { label: S.playing ? 'Pause preview' : 'Play preview', kbd: 'Space', run: () => play() },
    { label: 'Toggle Camera Overscan', kbd: 'O', run: () => toggleOverscan() },
    { label: 'Export MP4 Rust 60fps', kbd: 'MP4', run: () => startJob('final', 'mp4') },
    { label: 'Export ProRes 4444', kbd: 'MOV', run: () => startJob('prores', 'prores') },
    { label: 'Export After Effects (.jsx)', kbd: 'AE', run: () => startJob('aeLight', 'ae') },
    { label: 'Switch to Edit panel', kbd: 'Edit', run: () => showTab('edit') },
    { label: 'Switch to AI Director', kbd: 'AI', run: () => showTab('ai') },
    { label: 'Configure BYO AI Provider', kbd: 'AI', run: () => $('ai-modal')?.showModal() },
    { label: 'New Film...', kbd: '+New', run: () => $('new-film-btn')?.click() },
    ...S.films.map((f) => ({ label: `Open film: ${f.name}`, kbd: 'Film', run: () => switchFilm(f.page) })),
    ...S.rows.map((r) => ({ label: `Select clip: ${r.label}`, kbd: r.kind, run: () => selectClip(r.id, 0) })),
  ];
  const filtered = q ? base.filter((x) => x.label.toLowerCase().includes(q)) : base.slice(0, 8);
  if (q) {
    filtered.push({
      label: `Ask AI Director: "${query.trim()}"`,
      kbd: 'Enter',
      run: () => { showTab('ai'); $('chatinput').value = query.trim(); sendChat(); },
    });
  }
  return filtered;
}

function renderCmdList() {
  const list = $('cmd-list');
  const input = $('cmd-input');
  if (!list || !input) return;
  const items = cmdItems(input.value);
  list.replaceChildren(...items.map((item, i) => h('button', {
    type: 'button',
    class: `cmd-item${i === 0 ? ' active' : ''}`,
    onclick: () => { $('cmd-modal').close(); item.run(); },
  }, h('span', {}, item.label), h('span', { class: 'cmd-kbd' }, item.kbd))));
}

function setupModalsAndPopovers() {
  const nf = $('new-film-modal');
  if (nf) {
    wireDialogClose(nf, ['nf-close', 'nf-cancel']);
    $('new-film-btn')?.addEventListener('click', () => {
      $('nf-error').hidden = true;
      $('nf-form').reset();
      $('nf-aspect').value = S.aspect || '16:9';
      nf.showModal();
      $('nf-name').focus();
    });
    $('nf-form')?.addEventListener('submit', submitNewFilm);
  }
  const am = $('ai-modal');
  if (am) {
    wireDialogClose(am, ['ai-modal-close', 'ai-modal-done']);
    $('ai-sub-btn')?.addEventListener('click', () => { renderAiModal(); am.showModal(); });
  }
  const cm = $('cmd-modal');
  if (cm) {
    wireDialogClose(cm, ['cmd-close']);
    $('cmd-k-btn')?.addEventListener('click', () => { $('cmd-input').value = ''; renderCmdList(); cm.showModal(); $('cmd-input').focus(); });
    $('cmd-input')?.addEventListener('input', renderCmdList);
    $('cmd-input')?.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') { e.preventDefault(); $('cmd-list')?.querySelector('.cmd-item')?.click(); }
    });
  }
  const expBtn = $('export-btn');
  const expPop = $('export-popover');
  if (expBtn && expPop) {
    expBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      expPop.hidden = !expPop.hidden;
      expBtn.setAttribute('aria-expanded', String(!expPop.hidden));
    });
    document.addEventListener('click', (e) => {
      if (!expPop.hidden && !expPop.contains(e.target) && e.target !== expBtn) {
        expPop.hidden = true;
        expBtn.setAttribute('aria-expanded', 'false');
      }
    });
  }
}

function toggleOverscan() {
  S.overscan = !S.overscan;
  $('stage')?.classList.toggle('overscan', S.overscan);
  $('overscan-toggle')?.setAttribute('aria-checked', String(S.overscan));
  fit();
}

function initMonitorAndOverlays() {
  overlays = createOverlays({
    stage: $('stage'),
    frame: $('frame'),
    canvas: $('overlay'),
    getState: () => ({
      win: S.win,
      t: S.t,
      fps: S.fps,
      aspect: S.aspect,
      dims,
      rev: S.data?.rev,
      selectedRow: selected()?.row ?? null,
      stageName: monitor?.getState()?.stage ?? null,
    }),
  });
  overlays.flags.camera = false;
  for (const key of ['boxes', 'safe']) {
    const btn = $(`tog-${key}`);
    if (btn) btn.onclick = () => { btn.setAttribute('aria-pressed', String(overlays.toggle(key))); fit(); };
  }
  $('overscan-toggle')?.addEventListener('click', toggleOverscan);
  if ($('fps-toggle')) {
    $('fps-toggle').onclick = () => {
      S.fps = S.fps === 30 ? 60 : 30;
      $('fps-toggle').textContent = `${S.fps}fps`;
      paintPlayhead();
      overlays.render();
    };
  }
  monitor = createMonitor({
    onSeek: (t) => seek(t),
    onSendPrompt: (text) => { showTab('ai'); $('chatinput').value = text; sendChat(); },
    onStartJob: (kind, slug) => startJob(kind, slug),
    onTimelineChange: () => {
      S.monitor = monitor?.getState?.() || null;
      if (!S.dragging) renderTimeline();
    },
    onPageUpdate: async () => {
      if (Date.now() < S.quietUntil) return;
      const fresh = await api('/api/page');
      if (fresh.rev && (fresh.rev !== S.data.rev || fresh.path !== S.data.path)) {
        const switched = fresh.path !== S.data.path;
        adopt(fresh);
        if (switched) loadFilms();
        await mountFrame();
        say('page updated, reloaded');
      }
    },
  });
  monitor.connect();
}

function wireEvents() {
  document.querySelectorAll('#rail-tabs button').forEach((b) => b.addEventListener('click', () => showTab(b.dataset.tab)));
  document.querySelectorAll('#asset-filters button').forEach((b) => b.addEventListener('click', () => {
    S.assetFilter = b.dataset.filter;
    document.querySelectorAll('#asset-filters button').forEach((x) => x.setAttribute('aria-pressed', String(x === b)));
    renderAssets();
  }));
  $('import-asset-btn')?.addEventListener('click', () => $('asset-file-input')?.click());
  $('asset-file-input')?.addEventListener('change', (e) => { uploadAssets(e.target.files); e.target.value = ''; });
  $('film-select')?.addEventListener('change', (e) => switchFilm(e.target.value));
  const pm = $('preview-mode');
  if (pm) {
    const btns = pm.querySelectorAll('button');
    if (btns.length) {
      btns.forEach((b) => b.addEventListener('click', () => setPreviewMode(b.dataset.mode || 'live')));
    } else {
      pm.addEventListener('click', () => setPreviewMode(S.previewMode === 'video' ? 'live' : 'video'));
    }
  }
  $('play').onclick = play;
  $('prev').onclick = () => seek(S.t - 1 / S.fps);
  $('next').onclick = () => seek(S.t + 1 / S.fps);
  $('zin').onclick = () => zoom(1.4);
  $('zout').onclick = () => zoom(1 / 1.4);
  $('undo').onclick = undo;
  $('redo').onclick = redo;
  $('ai-undo-btn').onclick = undo;
  const ruler = $('ruler');
  if (typeof ResizeObserver === 'function' && ruler) {
    new ResizeObserver(refreshRulerRect).observe(ruler);
  }
  ruler?.addEventListener('pointerdown', scrub);
  $('ph-pill').addEventListener('pointerdown', scrub);
  $('zslider')?.addEventListener('input', (e) => { S.pps = 20 * 120 ** (Number(e.target.value) / 100); renderTimeline(); });
  $('asset-grid')?.addEventListener('click', handleAssetGridClick);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden && S.playing) play();
  });
  $('lanes').addEventListener('wheel', (e) => {
    if (e.ctrlKey || e.metaKey) { e.preventDefault(); zoom(e.deltaY < 0 ? 1.15 : 1 / 1.15); }
  }, { passive: false });
  $('chatsend').onclick = sendChat;
  $('chatstop').onclick = () => api('/api/chat/stop', {});
  $('chatnew').onclick = async () => {
    $('chatlog').replaceChildren();
    await fetch('/api/chat', { method: 'POST', body: JSON.stringify({ prompt: '', reset: true }) });
  };
  $('chatinput').addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendChat(); }
  });
  window.addEventListener('resize', fit);
  window.addEventListener('keydown', handleGlobalKey);
}

function handleGlobalKey(e) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
    e.preventDefault();
    $('cmd-k-btn')?.click();
    return;
  }
  if (/^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement?.tagName)) return;
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'z') { e.preventDefault(); if (e.shiftKey) redo(); else undo(); }
  else if (e.key === ' ') { e.preventDefault(); play(); }
  else if (e.key === 'ArrowLeft') seek(S.t - (e.shiftKey ? 1 : 1 / S.fps));
  else if (e.key === 'ArrowRight') seek(S.t + (e.shiftKey ? 1 : 1 / S.fps));
  else if (e.key === 'Home') seek(0);
  else if (e.key === 'End') seek(S.duration);
}

// ---- boot ------------------------------------------------------------------------------------------
async function boot() {
  const res = await api('/api/page');
  if (res.error) { say(res.error, true); return; }
  S.aspect = res.aspect;
  adopt(res);
  fitZoom();
  renderAspects(res.aspects);
  initBezierEditor();
  setupModalsAndPopovers();
  wireEvents();
  initMonitorAndOverlays();
  loadFilms();
  loadAssets();
  loadAiProviders();
  await mountFrame();
  ensurePreviewMp4(false);
}

boot();
