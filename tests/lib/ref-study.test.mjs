import test from 'node:test';
import assert from 'node:assert/strict';
import { studyOf, studyCss, keepSwapRows } from '../../harness/lib/ref-study.mjs';

const spec = {
  media: { width: 1920, height: 1080 }, fps: 30, duration: 4,
  shots: [
    { t0: 0, t1: 1.5, palette: [{ hex: '#101010', share: 0.8 }, { hex: '#ff3300', share: 0.2 }],
      elements: [{ from: [0, 0], to: [10, 0], easing: { css: 'cubic-bezier(0.2, 0, 0, 1)', durMs: 300 } }] },
    { t0: 1.5, t1: 4, palette: [{ hex: '#101010', share: 0.5 }, { hex: '#00aa88', share: 0.5 }],
      elements: [{ from: [0, 0], to: [200, 0], easing: { css: 'cubic-bezier(0.1, 0.9, 0.2, 1)', durMs: 450 } }, { from: [0, 0], to: [300, 0] }] },
  ],
};

test('study has the documented shape', () => {
  const s = studyOf(spec, 'ref-a');
  assert.deepEqual(s, {
    id: 'ref-a', durationS: 4, fps: 30, aspect: '16:9',
    shots: [{ startS: 0, endS: 1.5 }, { startS: 1.5, endS: 4 }],
    palette: ['#101010', '#00aa88', '#ff3300'],
    keyMove: { curve: 'cubic-bezier(0.1, 0.9, 0.2, 1)', durationS: 0.45 },
  });
});

test('an unmeasured value is an omitted key, never a default', () => {
  const s = studyOf({ media: { width: 1000, height: 700 }, fps: 24, duration: 2, shots: [{ t0: 0, t1: 2, palette: [], elements: [] }] }, 'x');
  assert.deepEqual(Object.keys(s), ['id', 'durationS', 'fps', 'shots']);
});

test('light appears only when the measure carries it', () => {
  assert.equal('light' in studyOf(spec, 'a'), false);
  assert.deepEqual(studyOf({ ...spec, light: { direction: { x: -0.6, y: -0.8 }, softness: 0.4 } }, 'a').light, { direction: { x: -0.6, y: -0.8 }, softness: 0.4 });
});

test('study css is valid custom properties', () => {
  const css = studyCss(studyOf(spec, 'ref-a'));
  const body = css.match(/^:root \{\n([\s\S]*)\n\}$/)[1].split('\n');
  for (const line of body) assert.match(line, /^ {2}--study-[a-z0-9-]+: [^;]+;$/);
  assert.match(css, /--study-palette-1: #101010;/);
  assert.match(css, /--study-shot-2: 1\.5;/);
  assert.match(css, /--study-key-duration: 0\.45s;/);
});

test('study css carries the light as three properties', () => {
  const css = studyCss(studyOf({ ...spec, light: { direction: { x: -0.6, y: -0.8 }, softness: 0.4 } }, 'a'));
  assert.match(css, /--study-light-x: -0\.6;/);
  assert.match(css, /--study-light-y: -0\.8;/);
  assert.match(css, /--study-light-softness: 0\.4;/);
});

test('keep and swap rows exist only for measured keys, swap cell blank', () => {
  const rows = keepSwapRows(studyOf({ ...spec, light: { direction: { x: -0.6, y: -0.8 }, softness: 0.4 } }, 'a'));
  assert.deepEqual(rows.map((r) => r[0]), ['shots', 'palette', 'key move', 'light']);
  assert.match(rows[0][1], /^KEEP 2 shots, median 2\.5 s each, 4 s in all$/);
  assert.match(rows[3][1], /top-left/);
  assert.ok(rows.every((r) => r[2] === ''));
});

test('an omitted key leaves no row', () => {
  const rows = keepSwapRows(studyOf({ media: { width: 1000, height: 700 }, fps: 24, duration: 2, shots: [{ t0: 0, t1: 2, palette: [], elements: [] }] }, 'x'));
  assert.deepEqual(rows.map((r) => r[0]), ['shots']);
  assert.deepEqual(keepSwapRows({}), []);
});
