// studio/ui/inspector.js: the Properties panel. Its content follows the selection: the film, a layer (or several),
// a keyframe, a scene, the script layer or an audio cue. A field that the page's source can take is editable and
// reports each change twice: `onLive` while you type or drag (the frame updates), `onCommit` when you let go (the file is written).
// A field the source cannot take shows its value and, on hover, why.
import { h } from './dom.js';

const fmt = (n, d = 3) => String(+Number(n).toFixed(d));
const frameOf = (t, fps) => `f${Math.round(t * fps)}`;

export function numberField({ label, value, step = 0.01, unit = 's', readOnly = null, onLive, onCommit }) {
  if (readOnly != null) {
    return h('div', { class: 'fld fld-ro', title: readOnly }, h('span', {}, label), h('output', {}, `${fmt(value)}${unit}`), h('small', {}, 'read-only'));
  }
  const input = h('input', { type: 'number', step, value: fmt(value) });
  const num = () => parseFloat(input.value);
  input.addEventListener('input', () => { if (Number.isFinite(num())) onLive?.(num()); });
  input.addEventListener('keydown', (e) => { if (e.key === 'Enter') input.blur(); });
  input.addEventListener('change', () => { if (Number.isFinite(num())) onCommit?.(num()); });
  const name = h('span', { class: 'scrub', title: 'Drag to change' }, label);
  name.addEventListener('pointerdown', (e) => {
    e.preventDefault();
    name.setPointerCapture(e.pointerId);
    document.body.classList.add('scrub-on');
    const x0 = e.clientX, v0 = num() || 0;
    name.onpointermove = (ev) => {
      input.value = fmt(v0 + (ev.clientX - x0) * step * (ev.shiftKey ? 10 : 1) * 0.5);
      onLive?.(num());
    };
    name.onpointerup = () => { name.onpointermove = name.onpointerup = null; document.body.classList.remove('scrub-on'); onCommit?.(num()); };
  });
  return h('label', { class: 'fld' }, name, input, unit ? h('small', {}, unit) : null);
}

function readout(label, value, why) {
  return h('div', { class: 'fld fld-ro', title: why || '' }, h('span', {}, label), h('output', {}, String(value)), why ? h('small', {}, 'read-only') : null);
}

const section = (title, ...kids) => h('div', { class: 'insp-sec' }, h('h4', {}, title), ...kids);

function head(color, name, kind) {
  return h('div', { class: 'insp-head' }, h('i', { class: 'chip', style: `background:${color}` }), h('b', { title: name }, name), h('span', {}, kind));
}

function timingFields(ctx, row) {
  const t = row.timing;
  const ro = (field) => (t[field].set?.(t[field].value) ? null : ctx.why(row, field));
  const eff = row.animation?.effect?.getTiming?.() ?? {};
  return [
    numberField({ label: 'delay', value: t.delay.value, readOnly: ro('delay'), onLive: (v) => ctx.setTiming(row, 'delay', v, false), onCommit: (v) => ctx.setTiming(row, 'delay', v, true) }),
    numberField({ label: 'duration', value: t.duration.value, readOnly: ro('duration'), onLive: (v) => ctx.setTiming(row, 'duration', v, false), onCommit: (v) => ctx.setTiming(row, 'duration', v, true) }),
    readout('iterations', eff.iterations === Infinity ? 'infinite' : (eff.iterations ?? 1), 'iteration count is not mapped to the source yet'),
    readout('fill', eff.fill ?? 'none', 'fill mode is not mapped to the source yet'),
    ctx.easingField(row),
  ];
}

function propValues(ctx, layer) {
  return layer.props.map((p) => h('div', { class: 'insp-prop' },
    h('span', {}, p.name), h('output', { title: ctx.valueAt(layer, p.name) }, ctx.valueAt(layer, p.name)), h('small', {}, `${p.keys.length} keys`)));
}

function filmInspector(ctx) {
  const f = ctx.film;
  const why = 'set in the page meta; ask AI Director to change it';
  return [head('#9a9aa3', 'Film', 'settings'),
    section('Film', readout('duration', `${fmt(f.duration, 2)}s`, why), readout('frame rate', `${f.fps} fps`, why), readout('size', f.size, why), readout('aspect', f.aspect, why)),
    h('p', { class: 'note' }, 'Select a layer, keyframe or scene to edit it.')];
}

function layerInspector(ctx, layer) {
  const rows = layer.rowIds.map((id) => ctx.rowById(id)).filter((r) => r?.timing);
  const first = rows[0];
  const out = [head(layer.color, layer.label, layer.kind)];
  const can = (field) => rows.some((r) => r.timing[field].set?.(r.timing[field].value));
  const whyNot = (field) => (rows.length ? ctx.why(rows[0], field) : 'script or table layers have no timing');
  out.push(section('Time',
    numberField({ label: 'in', value: layer.start, readOnly: can('delay') ? null : whyNot('delay'), onLive: (v) => ctx.setLayerStart(layer, v, false), onCommit: (v) => ctx.setLayerStart(layer, v, true) }),
    numberField({ label: 'duration', value: layer.end - layer.start, readOnly: can('duration') ? null : whyNot('duration'), onLive: (v) => ctx.setLayerDuration(layer, v, false), onCommit: (v) => ctx.setLayerDuration(layer, v, true) }),
    readout('out', `${fmt(layer.end)}s`, 'in plus duration')));
  rows.forEach((row, i) => out.push(section(rows.length > 1 ? `Animation ${i + 1}: ${row.source}` : `Animation: ${row.source}`, ...timingFields(ctx, row))));
  if (layer.props.length) out.push(section('Properties', ...propValues(ctx, layer)));
  if (first && !layer.props.length) out.push(h('p', { class: 'note' }, first.source));
  return out;
}

function multiInspector(ctx, layers) {
  const starts = layers.map((l) => l.start), durs = layers.map((l) => +(l.end - l.start).toFixed(3));
  const same = (a) => a.every((v) => v === a[0]);
  return [head('#9a9aa3', `${layers.length} layers`, 'selected'),
    section('Shared',
      numberField({ label: 'shift all', value: 0, onLive: (v) => ctx.shiftLayers(layers, v, false), onCommit: (v) => ctx.shiftLayers(layers, v, true) }),
      numberField({ label: same(durs) ? 'duration' : 'duration (mixed)', value: durs[0], onLive: (v) => ctx.setLayersDuration(layers, v, false), onCommit: (v) => ctx.setLayersDuration(layers, v, true) }),
      readout('earliest in', `${fmt(Math.min(...starts))}s`), readout('latest out', `${fmt(Math.max(...layers.map((l) => l.end)))}s`)),
    h('p', { class: 'note' }, layers.map((l) => l.label).join(', '))];
}

function keyInspector(ctx, layer, row, idx) {
  const key = row.keys[idx];
  const decls = (key.decls || []).map((d) => ctx.declField(d));
  const live = row.animation?.effect?.getKeyframes?.()[idx];
  const values = decls.length ? decls : Object.entries(live ?? {}).filter(([k]) => !['offset', 'computedOffset', 'easing', 'composite'].includes(k)).map(([k, v]) => readout(k, v, 'value is not a literal in the source'));
  const movable = Boolean(key.move);
  return [head(layer?.color ?? '#9a9aa3', `${layer?.label ?? row.label} key ${idx + 1}`, 'keyframe'),
    section('Keyframe',
      numberField({ label: 'time', value: key.t, readOnly: movable ? null : ctx.why(row, 'offset'), onLive: (v) => ctx.setKeyTime(row, idx, v, false), onCommit: (v) => ctx.setKeyTime(row, idx, v, true) }),
      readout('frame', frameOf(key.t, ctx.film.fps)),
      row.timing ? readout('offset', `${fmt(((key.t - row.timing.delay.value) / row.timing.duration.value) * 100, 1)}%`) : null),
    section('Values', ...values),
    section('Easing', ctx.curve ?? h('p', { class: 'note' }, 'No easing for this row.'))];
}

function sceneInspector(ctx, item) {
  const why = 'a scene is read from data-world and the render meta';
  return [head(item.color, `scene ${item.label}`, 'scene'),
    section('Time', readout('start', `${fmt(item.start)}s`, why), readout('end', `${fmt(item.end)}s`, why), readout('duration', `${fmt(item.end - item.start)}s`, why)),
    section('Contents', readout('layers', item.count ?? ''))];
}

function scriptInspector(ctx, layer) {
  return [head(layer.color, 'script', 'window.seek'),
    section('Key times', ...layer.keys.map((k) => readout(k.label, `${fmt(k.t)}s`, 'data-key moments are set in the page; ask AI Director to move them'))),
    h('p', { class: 'note' }, 'The picture is drawn by the page script. It is seeked, never timed here.')];
}

function audioInspector(ctx, item) {
  const cue = ctx.cueFor(item);
  const why = 'no literal for this in the audio tag';
  return [head(item.color, item.label, item.synth ? 'synth cue' : 'audio'),
    section('Cue',
      numberField({ label: 'offset', value: item.start, readOnly: cue?.move ? null : 'the cue start is not a literal data-at', onLive: (v) => ctx.setCueStart(item, cue, v, false), onCommit: (v) => ctx.setCueStart(item, cue, v, true) }),
      readout('volume', item.gain != null ? `${item.gain} dB` : 'default', why), readout('trim', 'full', why), readout('loop', item.loop ? 'yes' : 'no', why))];
}

/** The elements of the panel for the current selection. `ctx` is built by page-studio.js. */
export function buildInspector(ctx) {
  const pick = ctx.pick;
  if (!pick) return filmInspector(ctx);
  if (pick.type === 'layer' && pick.ids.size > 1) return multiInspector(ctx, [...pick.ids].map((id) => ctx.layerById(id)).filter(Boolean));
  if (pick.type === 'scene') return sceneInspector(ctx, pick.item);
  if (pick.type === 'audio') return audioInspector(ctx, pick.item);
  const layer = ctx.layerById(pick.type === 'layer' ? [...pick.ids][0] : pick.id);
  if (!layer) return filmInspector(ctx);
  if (layer.kind === 'script') return scriptInspector(ctx, layer);
  if (pick.type === 'key') return keyInspector(ctx, layer, ctx.rowById(pick.rowId), pick.key);
  return layerInspector(ctx, layer);
}
