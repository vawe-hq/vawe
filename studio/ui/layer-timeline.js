// studio/ui/layer-timeline.js: draws the layer model like After Effects: fixed names on the left, bars and
// keyframe diamonds on the right, scene bands, an adaptive ruler and a work-area bar. Only the rows in view exist
// as DOM nodes, so a film with 500 layers costs the same as one with 20.
import { h } from './dom.js';
import { flattenLayers, visibleSlice, rulerScale } from './layer-model.js';

export const LABEL_W = 176;
export const ROW_H = 22;
const RULER_H = 22;
const SCENES_H = 14;
const WORK_H = 8;
export const HEAD_H = RULER_H + SCENES_H + WORK_H;
const WAVE_BARS_PER_PX = 1;

const peaksCache = new Map();

async function loadPeaks(url) {
  if (peaksCache.has(url)) return peaksCache.get(url);
  const job = (async () => {
    const buf = await (await fetch(url)).arrayBuffer();
    const ctx = new (window.OfflineAudioContext || window.webkitOfflineAudioContext)(1, 1, 44100);
    const audio = await ctx.decodeAudioData(buf);
    const data = audio.getChannelData(0);
    const n = 600;
    const step = Math.max(1, Math.floor(data.length / n));
    const peaks = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      let m = 0;
      for (let j = i * step; j < Math.min(data.length, (i + 1) * step); j += Math.max(1, step >> 4)) m = Math.max(m, Math.abs(data[j]));
      peaks[i] = m;
    }
    return { peaks, duration: audio.duration };
  })().catch(() => null);
  peaksCache.set(url, job);
  return job;
}

function drawWave(canvas, wave, color) {
  const w = canvas.width, hgt = canvas.height;
  const ctx = canvas.getContext('2d');
  ctx.clearRect(0, 0, w, hgt);
  ctx.fillStyle = color;
  const peaks = wave?.peaks;
  for (let x = 0; x < w; x += 2) {
    const v = peaks ? peaks[Math.min(peaks.length - 1, Math.floor((x / w) * peaks.length))] : Math.exp(-3 * (x / w)) * 0.8;
    const bar = Math.max(1, v * hgt * 0.9);
    ctx.fillRect(x, (hgt - bar) / 2, 1.5, bar);
  }
}

function timecode(t, fps, withFrames) {
  const s = Math.floor(t + 1e-6);
  if (!withFrames) return `${s}s`;
  return `${s}s ${String(Math.round((t - s) * fps)).padStart(2, '0')}f`;
}

const widthOf = (ctx) => Math.max(360, ctx.pps() * ctx.duration() + 48);

function twirl(row) {
  if (!row.expandable) return h('i', { class: 'tw tw-none' });
  return h('i', { class: `tw${row.open ? ' open' : ''}`, 'data-twirl': row.type === 'scene' ? `closed:${row.sceneId}` : row.id });
}

function nameCell(ctx, row) {
  const sel = ctx.isSelected(row);
  return h('div', { class: `tl-name tl-name-${row.type}${sel ? ' sel' : ''}`, style: `padding-left:${6 + row.depth * 12}px` },
    twirl(row),
    h('i', { class: 'chip', style: `background:${row.color}` }),
    h('span', { class: 'nm', title: row.label }, row.label),
    row.type === 'scene' && row.count ? h('small', {}, String(row.count)) : null,
    row.type === 'layer' && row.kind === 'script' ? h('small', {}, 'seek') : null);
}

function waveFor(ctx, st, row, w, redraw) {
  const canvas = h('canvas', { class: 'wave', width: Math.min(4000, Math.ceil(w * WAVE_BARS_PER_PX)), height: ROW_H - 6 });
  drawWave(canvas, null, row.color);
  if (!row.src) return canvas;
  loadPeaks(ctx.audioUrl(row.src)).then((wave) => {
    if (!wave) return;
    if (st.audioDur.get(row.src) !== wave.duration) { st.audioDur.set(row.src, wave.duration); redraw(); return; }
    drawWave(canvas, wave, row.color);
  });
  return canvas;
}

function barFor(ctx, st, row, redraw) {
  const p = ctx.pps();
  const end = row.type === 'audio' ? row.start + (st.audioDur.get(row.src) ?? row.end - row.start) : row.end;
  const w = Math.max(4, (end - row.start) * p);
  const sel = ctx.isSelected(row);
  const bar = h('div', {
    class: `tl-bar tl-bar-${row.type}${sel ? ' sel' : ''}`,
    style: `left:${row.start * p}px;width:${w}px;--c:${row.color}`,
    title: [row.label, `${row.start.toFixed(2)}s to ${end.toFixed(2)}s`, ...(row.easings ?? [])].join('\n'),
  });
  if (row.type === 'audio') bar.append(waveFor(ctx, st, row, w, redraw));
  if (row.type === 'layer' && row.kind !== 'script') bar.append(h('i', { class: 'bar-h bar-in', 'data-mode': 'in' }), h('i', { class: 'bar-h bar-out', 'data-mode': 'out' }));
  return bar;
}

function keysFor(ctx, row) {
  if (row.type === 'scene' || row.type === 'audio') return [];
  return row.keys.map((k) => (k.rowId == null
    ? h('b', { class: 'key locked', style: `left:${k.t * ctx.pps()}px`, title: k.label })
    : ctx.keyEl(k.rowId, k.keyIdx)));
}

function rowEl(ctx, st, row, i, redraw) {
  const track = h('div', { class: 'tl-track' }, barFor(ctx, st, row, redraw), ...keysFor(ctx, row));
  return h('div', { class: `tl-row tl-row-${row.type}`, style: `top:${i * ROW_H}px`, 'data-id': row.id }, nameCell(ctx, row), track);
}

function renderRuler(ctx, st) {
  const p = ctx.pps(), fps = ctx.fps(), dur = ctx.duration();
  const sc = rulerScale(p, fps);
  const marks = [];
  for (let t = 0; t <= dur + 1e-6; t += sc.step) marks.push(h('i', { class: 'rl-major', style: `left:${t * p}px` }, timecode(t, fps, sc.timecode)));
  const ticks = h('div', { class: 'rl-ticks', style: `background-image:repeating-linear-gradient(90deg,rgba(255,255,255,.16) 0 1px,transparent 1px ${sc.minor * p}px)` }, ...marks);
  const scenes = h('div', { class: 'rl-scenes' }, ...st.model.scenes.map((s) => h('span', {
    class: 'rl-scene', style: `left:${s.start * p}px;width:${Math.max(6, (s.end - s.start) * p - 1)}px;--c:${s.color}`,
    title: `${s.label} (${s.start.toFixed(2)}s to ${s.end.toFixed(2)}s)`, 'data-seek': s.start,
  }, s.label)));
  const w = ctx.work();
  const work = h('div', { class: 'rl-work' },
    h('span', { class: 'work-bar', style: `left:${w[0] * p}px;width:${Math.max(2, (w[1] - w[0]) * p)}px`, title: `Work area ${w[0].toFixed(2)}s to ${w[1].toFixed(2)}s` },
      h('b', { class: 'work-h work-in', 'data-work': '0' }), h('b', { class: 'work-h work-out', 'data-work': '1' })));
  ctx.ruler.replaceChildren(ticks, scenes, work);
}

function renderRows(ctx, st, redraw) {
  const { lanes, rows } = ctx;
  const { from, to } = visibleSlice(st.flat.length, lanes.scrollTop, lanes.clientHeight - HEAD_H, ROW_H);
  rows.style.height = `${st.flat.length * ROW_H + 12}px`;
  rows.style.width = `${LABEL_W + widthOf(ctx)}px`;
  rows.replaceChildren(...st.flat.slice(from, to).map((r, k) => rowEl(ctx, st, r, from + k, redraw)));
}

function onRowsClick(ctx, st, redraw, e) {
  const tw = e.target.closest('[data-twirl]');
  if (tw) {
    const id = tw.dataset.twirl;
    if (st.open.has(id)) st.open.delete(id); else st.open.add(id);
    st.flat = flattenLayers(st.model, st.open);
    redraw(true);
    return;
  }
  const row = e.target.closest('.tl-row');
  if (!row || e.target.closest('.key') || e.target.closest('.tl-bar')) return;
  const item = st.flat.find((r) => r.id === row.dataset.id);
  if (item) ctx.pickItem(st.flat.find((r) => r.id === item.layerId) ?? item, e.shiftKey || e.metaKey || e.ctrlKey);
}

const DRAG_PX = 3;

function onBarDown(ctx, st, e) {
  const bar = e.target.closest('.tl-bar');
  const rowEl = bar?.closest('.tl-row');
  const item = rowEl && st.flat.find((r) => r.id === rowEl.dataset.id);
  if (!item || e.button !== 0) return;
  e.preventDefault();
  ctx.pickItem(item, e.shiftKey || e.metaKey || e.ctrlKey);
  const mode = e.target.dataset?.mode || 'move';
  const x0 = e.clientX;
  let moved = false;
  ctx.barDrag(item, mode, 'start', 0);
  const move = (ev) => {
    if (!moved && Math.abs(ev.clientX - x0) < DRAG_PX) return;
    moved = true;
    ctx.barDrag(item, mode, 'move', (ev.clientX - x0) / ctx.pps());
  };
  const up = () => {
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', up);
    ctx.barDrag(item, mode, moved ? 'end' : 'cancel', 0);
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
}

function dragWorkHandle(ctx, e, redraw) {
  e.stopPropagation();
  e.preventDefault();
  const idx = Number(e.target.dataset.work);
  const x0 = e.clientX;
  const w0 = ctx.work().slice();
  const move = (ev) => {
    const w = w0.slice();
    w[idx] = Math.min(ctx.duration(), Math.max(0, w0[idx] + (ev.clientX - x0) / ctx.pps()));
    if (idx === 0) w[0] = Math.min(w[0], w[1] - 0.1); else w[1] = Math.max(w[1], w[0] + 0.1);
    ctx.onWork(w);
    redraw();
  };
  const up = () => { window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', up);
}

/**
 * ctx: { lanes, grid, ruler, rows, pps(), fps(), duration(), keyEl(rowId, keyIdx), isSelected(item), pickItem(item, additive),
 * barDrag(item, mode 'move'|'in'|'out', phase 'start'|'move'|'end'|'cancel', dtSeconds), seek(t), audioUrl(src), work(), onWork(w) }
 */
export function createLayerTimeline(ctx) {
  const st = { model: { scenes: [], loose: [], script: null, audio: [], duration: 0 }, flat: [], open: new Set(), raf: 0, lastFilm: null, audioDur: new Map() };
  function render() {
    st.raf = 0;
    const w = widthOf(ctx);
    ctx.ruler.style.width = `${w}px`;
    ctx.grid.style.width = `${LABEL_W + w}px`;
    ctx.grid.style.minHeight = `${HEAD_H + st.flat.length * ROW_H + 12}px`;
    renderRuler(ctx, st);
    renderRows(ctx, st, schedule);
  }
  function schedule(now = false) {
    if (now === true) { render(); return; }
    if (!st.raf) st.raf = requestAnimationFrame(render);
  }
  ctx.lanes.addEventListener('scroll', () => {
    if (!st.raf) st.raf = requestAnimationFrame(() => { st.raf = 0; renderRows(ctx, st, schedule); });
  }, { passive: true });
  ctx.rows.addEventListener('click', (e) => onRowsClick(ctx, st, schedule, e));
  ctx.rows.addEventListener('pointerdown', (e) => { if (e.target.closest('.tl-bar') && !e.target.closest('.key')) onBarDown(ctx, st, e); });
  ctx.ruler.addEventListener('click', (e) => {
    const sc = e.target.closest('[data-seek]');
    if (sc) ctx.seek(Number(sc.dataset.seek));
  });
  ctx.ruler.addEventListener('pointerdown', (e) => { if (e.target.closest('[data-work]')) dragWorkHandle(ctx, e, schedule); });
  return {
    setModel(next, filmKey) {
      if (filmKey !== st.lastFilm) { st.lastFilm = filmKey; st.open = new Set(); }
      st.model = next;
      st.flat = flattenLayers(next, st.open);
    },
    render,
    rowCount: () => st.flat.length,
    nodeCount: () => ctx.rows.childElementCount,
  };
}
