import test from 'node:test';
import assert from 'node:assert/strict';
import { slopes, gradientShader } from '../../core/surfaces/gradient-field.js';
import { GRADIENT_LOOKS, LOOK_NOTES } from '../../core/surfaces/gradient-looks.js';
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

test('a look made for words keeps a calm side', () => {
  for (const [name, note] of Object.entries(LOOK_NOTES))
    assert.equal(Boolean(note.ink), Boolean(GRADIENT_LOOKS[name].calm), name);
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
  refuse({ ribbons: [{ points: [[0, 0]], ramp: RAMP }] }, /2 or more points/);
  refuse({ ribbons: [{ points: [[0, 0], [1, 1]], ramp: RAMP, travel: 0.5 }] }, /whole number/);
});
