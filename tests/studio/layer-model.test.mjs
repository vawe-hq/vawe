import test from 'node:test';
import assert from 'node:assert/strict';
import { buildLayerModel, flattenLayers, deriveScenes, visibleSlice, rulerScale, propGroup } from '../../studio/ui/layer-model.js';
import { layerNameOf } from '../../studio/ui/page-model.js';

const row = (id, target, span, keys) => ({ id, kind: 'anim', label: id, span, keys, timing: { easing: { value: 'ease-out' } }, target });
const tgt = (key, label, world, order, text = false) => ({ key, label, world, order, text });
const k = (t, props) => ({ t, label: `${t}`, props });

test('CSS properties group into the sub-rows an editor expects', () => {
  assert.equal(propGroup('translate'), 'transform');
  assert.equal(propGroup('scale'), 'transform');
  assert.equal(propGroup('opacity'), 'opacity');
  assert.equal(propGroup('backdrop-filter'), 'filter');
  assert.equal(propGroup('clip-path'), 'mask');
  assert.equal(propGroup('background-color'), 'colour');
  assert.equal(propGroup('--x'), '--x');
});

test('animations on one element become one layer with an in point, an out point and a sub-row per property', () => {
  const rows = [
    row('anim:0', tgt('e1', '#a', 's1', 3), [0.5, 1.5], [k(0.5, ['opacity']), k(1.5, ['opacity'])]),
    row('anim:1', tgt('e1', '#a', 's1', 3), [1, 2], [k(1, ['translate', 'scale']), k(2, ['translate'])]),
  ];
  const m = buildLayerModel({ rows, scenes: [{ id: 's1', label: 's1', start: 0, end: 3, color: '#fff' }], duration: 3 });
  const [layer] = m.scenes[0].layers;
  assert.equal(m.scenes[0].layers.length, 1);
  assert.deepEqual([layer.start, layer.end], [0.5, 2]);
  assert.deepEqual(layer.props.map((p) => p.name).sort(), ['opacity', 'transform']);
  assert.deepEqual(layer.props.find((p) => p.name === 'transform').keys.map((x) => x.t), [1, 2]);
  assert.deepEqual(layer.rowIds, ['anim:0', 'anim:1']);
});

test('layers sit under their scene in stacking order, front first, and same names get numbers', () => {
  const rows = [
    row('a', tgt('e1', 'div', 's1', 1), [0, 1], [k(0, ['opacity'])]),
    row('b', tgt('e2', 'div', 's1', 5), [0, 1], [k(0, ['opacity'])]),
    row('c', tgt('e3', 'p', null, 2), [0, 1], [k(0, ['opacity'])]),
  ];
  const m = buildLayerModel({ rows, scenes: [{ id: 's1', label: 's1', start: 0, end: 1, color: '#fff' }], duration: 1 });
  assert.deepEqual(m.scenes[0].layers.map((l) => l.label), ['div 2', 'div 1']);
  assert.deepEqual(m.scenes[0].layers.map((l) => l.target), ['e2', 'e1']);
  assert.deepEqual(m.loose.map((l) => l.target), ['e3']);
});

test('twirl-downs: closed layers hide their properties and a closed scene hides its layers', () => {
  const rows = [row('a', tgt('e1', 'x', 's1', 1), [0, 1], [k(0, ['opacity', 'translate'])])];
  const m = buildLayerModel({ rows, scenes: [{ id: 's1', label: 's1', start: 0, end: 1, color: '#fff' }], duration: 1 });
  assert.deepEqual(flattenLayers(m).map((r) => r.type), ['scene', 'layer']);
  assert.deepEqual(flattenLayers(m, new Set(['layer:e1'])).map((r) => r.type), ['scene', 'layer', 'prop', 'prop']);
  assert.deepEqual(flattenLayers(m, new Set(['closed:s1'])).map((r) => r.type), ['scene']);
});

test('a script layer carries the data-key moments, and audio follows the layers', () => {
  const m = buildLayerModel({ rows: [], scenes: [], duration: 10, audio: [{ at: 2, label: 'tick', src: 'a.wav' }], script: { start: 0, end: 10, keys: [{ t: 2.4, label: 'c1' }, { t: 5.8, label: 'c2' }] } });
  const flat = flattenLayers(m);
  assert.deepEqual(flat.map((r) => r.type), ['layer', 'audio']);
  assert.equal(flat[0].kind, 'script');
  assert.deepEqual(flat[0].keys.map((x) => x.t), [2.4, 5.8]);
  assert.equal(flat[1].start, 2);
});

test('scenes: a render meta wins, else the first animation or the midpoint of the data-key moments sets the start', () => {
  assert.deepEqual(deriveScenes({ explicit: [{ id: 'a', start: 0, end: 2 }], worlds: [], duration: 5 }).map((s) => [s.id, s.start, s.end]), [['a', 0, 2]]);
  const keyed = deriveScenes({ worlds: [{ id: 'c1', key: 2 }, { id: 'c2', key: 6 }, { id: 'c3', key: 10 }], duration: 12 });
  assert.deepEqual(keyed.map((s) => [s.id, s.start, s.end]), [['c1', 0, 4], ['c2', 4, 8], ['c3', 8, 12]]);
  const timed = deriveScenes({ worlds: [{ id: 'x', key: null, inPoint: 1.5 }, { id: 'y', key: null, inPoint: 0 }], duration: 6 });
  assert.deepEqual(timed.map((s) => [s.id, s.start, s.end]), [['y', 0, 1.5], ['x', 1.5, 6]]);
});

test('500 layers: the rows to draw stay about one screen', () => {
  const rows = Array.from({ length: 500 }, (_, i) => row(`r${i}`, tgt(`e${i}`, `l${i}`, null, i), [0, 1], [k(0, ['opacity'])]));
  const flat = flattenLayers(buildLayerModel({ rows, duration: 1 }));
  assert.equal(flat.length, 500);
  const { from, to } = visibleSlice(flat.length, 2200, 220, 22);
  assert.ok(to - from <= 10 + 8 + 1, `drew ${to - from} rows`);
  assert.deepEqual(visibleSlice(500, 0, 220, 22, 0), { from: 0, to: 10 });
  assert.deepEqual(visibleSlice(5, 9999, 220, 22), { from: 5, to: 5 });
});

test('the ruler gets frame ticks when zoomed in and fifths when zoomed out', () => {
  assert.deepEqual(rulerScale(900, 30), { step: 5 / 30, minor: 1 / 30, frames: true, timecode: true });
  const out = rulerScale(40, 30);
  assert.equal(out.frames, false);
  assert.equal(out.step, 2);
  assert.equal(out.minor, 0.4);
});

test('a layer is named from aria-label, id, world, its own text, then tag and class', () => {
  const el = (o) => ({ getAttribute: (n) => o.aria ?? null, dataset: o.data ?? {}, id: o.id ?? '', childNodes: (o.text ? [{ nodeType: 3, textContent: o.text }] : []), classList: o.cls ? [o.cls] : [], localName: o.tag ?? 'div' });
  assert.equal(layerNameOf(el({ aria: 'Logo' })), 'Logo');
  assert.equal(layerNameOf(el({ id: 'hero' })), '#hero');
  assert.equal(layerNameOf(el({ data: { world: 'cold' } })), 'world cold');
  assert.equal(layerNameOf(el({ text: '  Turn up  the colour ' })), '"Turn up the colour"');
  assert.equal(layerNameOf(el({ tag: 'i', cls: 'dot' })), 'i.dot');
});
