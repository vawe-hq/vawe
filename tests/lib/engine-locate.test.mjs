import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { angleDir, cachedEngine, engineStatus, locateEngine } from '../../harness/lib/engine-locate.mjs';

const REPO = path.resolve(import.meta.dirname, '../../engine/target/release/vawe-engine');
const none = () => { throw new Error('not installed'); };

test('the engine is VAWE_ENGINE_BIN, then the build in the repo, then the package, then the download', () => {
  const env = { VAWE_ENGINE_CACHE: '/cache' };
  const pkg = () => '/pkg/bin/vawe-engine';
  assert.deepEqual(locateEngine({ ...env, VAWE_ENGINE_BIN: '/e/vawe-engine' }, pkg, () => true), { bin: '/e/vawe-engine', source: 'env' });
  assert.deepEqual(locateEngine(env, pkg, () => true), { bin: REPO, source: 'repo' });
  assert.deepEqual(locateEngine(env, pkg, () => false), { bin: '/pkg/bin/vawe-engine', source: 'package' });
  const cached = cachedEngine(env);
  assert.deepEqual(locateEngine(env, none, (f) => f === cached), { bin: cached, source: 'download' });
  assert.deepEqual(locateEngine(env, none, () => false), { bin: null, source: 'none' });
});

test('the folder of a downloaded engine has the version in its name', () => {
  assert.equal(cachedEngine({ VAWE_ENGINE_CACHE: '/cache' }, '2.1.0'), '/cache/2.1.0/bin/vawe-engine');
});

test('ANGLE is read from VE_ANGLE_DIR alone when set, else from the folder of the engine', () => {
  assert.equal(angleDir('/e/vawe-engine', { VE_ANGLE_DIR: '/a' }, (f) => f.startsWith('/a/')), '/a');
  assert.equal(angleDir('/e/vawe-engine', { VE_ANGLE_DIR: '/a' }, (f) => f.startsWith('/e/')), null);
  assert.equal(angleDir('/e/vawe-engine', {}, (f) => f.startsWith('/e/')), '/e');
  assert.equal(angleDir('/e/vawe-engine', {}, () => false), null);
});

test('engineStatus reports the version and WebGL, and an engine that does not answer as not found', () => {
  const env = { VAWE_ENGINE_BIN: '/e/vawe-engine', VE_ANGLE_DIR: '/a' };
  assert.deepEqual(engineStatus(env, () => 'vawe-engine 2.0.1\n', () => true), { found: true, bin: '/e/vawe-engine', source: 'env', version: 'vawe-engine 2.0.1', webgl: true });
  assert.equal(engineStatus(env, () => 'vawe-engine 2.0.1\n', () => false).webgl, false);
  assert.equal(engineStatus(env, () => null, () => true).found, false);
});
