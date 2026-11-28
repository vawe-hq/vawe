import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { hash01, noise2, meshGradient, grain, sheen, steam, foam } from '../../core/surfaces/material.js';

function stubCanvas(w = 32, h = 18) {
  const log = [];
  const data = new Uint8ClampedArray(w * h * 4).fill(120);
  const record = (name) => (...args) => { log.push([name, ...args.map((a) => (typeof a === 'number' ? +a.toFixed(6) : typeof a === 'string' ? a : '*'))]); };
  const grad = () => ({ addColorStop: record('stop') });
  const ctx = new Proxy({}, {
    get(target, key) {
      if (key === 'createRadialGradient' || key === 'createLinearGradient') return (...a) => { record(key)(...a); return grad(); };
      if (key === 'getImageData') return () => ({ data });
      if (key === 'putImageData') return () => { log.push(['pixels', createHash('sha1').update(data).digest('hex')]); };
      if (key in target) return target[key];
      return record(String(key));
    },
    set(target, key, value) { log.push(['set', String(key), typeof value === 'string' ? value : '*']); target[key] = value; return true; },
  });
  return { width: w, height: h, getContext: () => ctx, log };
}

const drawLog = (fn) => { const c = stubCanvas(); fn(c); return JSON.stringify(c.log); };

test('seeded hash and noise give the same numbers twice and stay in 0..1', () => {
  for (let i = 0; i < 50; i++) {
    assert.equal(hash01(7, i, 3), hash01(7, i, 3));
    assert.ok(hash01(7, i, 3) >= 0 && hash01(7, i, 3) < 1);
    assert.equal(noise2(2, i * 0.37, 1.9), noise2(2, i * 0.37, 1.9));
  }
  assert.notEqual(hash01(1, 5, 5), hash01(2, 5, 5));
});

test('foam with grow 0 draws nothing', () => {
  const c = stubCanvas();
  foam(c, 0.5, { grow: 0 });
  assert.deepEqual(c.log, []);
  foam(c, 0.5, { grow: -1 });
  assert.deepEqual(c.log, []);
});

test('foam with grow above 0 draws', () => {
  const c = stubCanvas();
  foam(c, 0.5, { grow: 0.5, r: 8 });
  assert.ok(c.log.length > 10);
});

test('the same frame drawn twice is identical, for every generator', () => {
  const calls = {
    mesh: (c) => meshGradient(c, 1.3, { colors: ['#ff7a3d', '#7a5cff', '#2fd4c0'], seed: 3 }),
    grain: (c) => grain(c, 0.5, { amount: 0.2, seed: 9 }),
    sheen: (c) => sheen(c, 0.9, { angle: 30, seed: 2 }),
    steam: (c) => steam(c, 0.7, { x: 16, y: 14, width: 10, seed: 4 }),
    foam: (c) => foam(c, 0.4, { cx: 16, cy: 9, r: 8, grow: 0.8, seed: 6 }),
  };
  for (const [name, call] of Object.entries(calls)) {
    assert.equal(drawLog(call), drawLog(call), name);
  }
});

test('a different time or seed changes the frame', () => {
  const at = (t, seed) => drawLog((c) => grain(c, t, { amount: 0.2, seed }));
  assert.notEqual(at(0, 1), at(1, 1));
  assert.notEqual(at(0, 1), at(0, 2));
});

test('grain keeps pixel values in range', () => {
  const c = stubCanvas();
  grain(c, 0.0, { amount: 1, seed: 1 });
  const d = c.getContext('2d').getImageData().data;
  assert.ok(d.every((v) => v >= 0 && v <= 255));
});
