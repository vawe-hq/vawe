import test from 'node:test';
import assert from 'node:assert/strict';
import { slopes, gradientField, gradientShader } from '../../core/surfaces/gradient-field.js';
import { GRADIENT_LOOKS, LOOK_NOTES } from '../../core/surfaces/gradient-looks.js';
import { lightMap } from '../../core/surfaces/gradient-review.js';
import { toOklab } from '../../core/color/oklab.js';

const RAMP = [[0, '#000000'], [1, '#ffffff']];
const near = (a, b, by = 1e-3) => assert.ok(Math.abs(a - b) < by, `${a} is not near ${b}`);

test('toOklab gives the published values for white, black and red', () => {
  toOklab('#ffffff').forEach((v, i) => near(v, [1, 0, 0][i]));
  toOklab('#000000').forEach((v) => near(v, 0));
  toOklab('#ff0000').forEach((v, i) => near(v, [0.628, 0.2249, 0.1258][i]));
});

test('slopes: flat at a peak and at the ends of a level run, so a curve never goes past its keys', () => {
  assert.deepEqual(slopes([[0, 0], [0.5, 1], [1, 0]]), [0, 0, 0]);
  assert.deepEqual(slopes([[0, 0], [0.5, 0], [1, 1]]), [0, 0, 0]);
  near(slopes([[0, 0], [0.5, 0.5], [1, 1]])[1], 1);
});

test('every look builds a shader with no broken number, and has a note', () => {
  assert.deepEqual(Object.keys(LOOK_NOTES).sort(), Object.keys(GRADIENT_LOOKS).sort());
  for (const [name, look] of Object.entries(GRADIENT_LOOKS))
    assert.doesNotMatch(gradientShader(look), /NaN|undefined|Infinity|\[object/, name);
});

// The luminance of a near-grey colour is close to the cube of its OKLab lightness.
const contrast = (l, ink) => { const y = l ** 3, i = ink === 'light' ? 1 : 0; return (Math.max(y, i) + 0.05) / (Math.min(y, i) + 0.05); };
const onSide = { left: (i) => i % 24 < 10, top: (i) => i < 24 * 6, bottom: (i) => i >= 24 * 9 };

test('a look made for words keeps 4.5:1 on their side', () => {
  for (const [name, { ink, side }] of Object.entries(LOOK_NOTES)) {
    if (!ink) continue;
    const worst = Math.min(...lightMap(GRADIENT_LOOKS[name]).filter((_, i) => onSide[side](i)).map((l) => contrast(l, ink)));
    assert.ok(worst >= 4.5, `${name}: ${worst.toFixed(1)} on the ${side}`);
  }
});

test('the shader reads time only through a value that repeats once per loop', () => {
  for (const [name, look] of Object.entries(GRADIENT_LOOKS)) {
    const uses = gradientShader(look).split('\n').filter((line) => line.includes('u_time'));
    for (const line of uses) assert.match(line, /u_time \/ LOOP/, `${name}: ${line}`);
  }
});

test('a wrong option stops with the choices that work', () => {
  const refuse = (extra, message) => assert.throws(() => gradientShader({ ramp: RAMP, ...extra }), message);
  refuse({ blur: 1 }, /no option "blur"/);
  refuse({ join: 'toString' }, /join "toString" is not known/);
  refuse({ join: 'add' }, /join "add" is not known.*mean/);
  refuse({ warp: { kind: 'swirl' } }, /warp\.kind "swirl"/);
  refuse({ across: [[0, 0], [0, 1]] }, /must go up/);
  refuse({ ramp: null }, /2 or more/);
  refuse({ loop: 0 }, /above 0/);
  refuse({ sound: { rise: ['drums', 0.2] } }, /level, bass, treble, hit/);
  refuse({ sound: { rise: ['bass'] } }, /band, amount/);
  refuse({ sound: { blur: ['bass', 1] } }, /no option "blur"/);
  refuse({ ribbons: [{ points: [[0, 0]], ramp: RAMP }] }, /2 or more points/);
  refuse({ ribbons: [{ points: [[0, 0], [1, 1]], ramp: RAMP, travel: 0.5 }] }, /whole number/);
});

test('a field that listens needs the levels of a track, and only then', () => {
  assert.throws(() => gradientField({ ramp: RAMP, sound: { rise: ['bass', 0.2] } }), /--levels/);
  assert.match(gradientShader({ ramp: RAMP, sound: { rise: ['bass', 0.2] } }), /0\.2 \* u_sound\.y/);
});
