import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { VERBS } from '../../harness/cli/verbs.mjs';
import { parseArgs, UsageError } from '../../harness/cli/parse.mjs';
import { parseEngine, engineBin, nativeBlockers, unsupportedFeatures, decideEngine, nativeArgs, defaultOut, renderStep } from '../../harness/cli/engine.mjs';

const verb = (name) => VERBS.find((x) => x.name === name);
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-engine-'));
const page = path.join(dir, 'page.html');
fs.writeFileSync(page, '<meta name="duration" content="1"><section data-world="a"></section>');
const stub = (body) => {
  const file = path.join(dir, `stub-${Math.random().toString(36).slice(2)}`);
  fs.writeFileSync(file, `#!/bin/sh\n${body}\n`, { mode: 0o755 });
  return file;
};
const runDispatcher = (plan, bin) => spawnSync(process.execPath, ['harness/media/engine-render.mjs', JSON.stringify(plan)], { encoding: 'utf8', env: { ...process.env, VAWE_ENGINE_BIN: bin } });

test('--engine parses on dev and ship, defaults to chrome, and rejects a bad value', () => {
  for (const name of ['dev', 'ship']) {
    assert.equal(parseEngine(parseArgs(verb(name), [page]).values.engine), 'chrome');
    assert.equal(parseArgs(verb(name), [page, '--engine', 'auto']).values.engine, 'auto');
    assert.equal(parseArgs(verb(name), [page, '--engine=native']).values.engine, 'native');
  }
  assert.throws(() => parseEngine('gpu'), (e) => e instanceof UsageError && /valid: chrome native auto/.test(e.message));
  assert.throws(() => parseArgs(verb('dev'), [page, '--engine']), UsageError);
});

test('the binary is VAWE_ENGINE_BIN, else vawe-engine on PATH', () => {
  assert.equal(engineBin({ VAWE_ENGINE_BIN: '/x/ve' }), '/x/ve');
  assert.equal(engineBin({}), 'vawe-engine');
});

test('chrome keeps the Chrome step untouched', () => {
  const chrome = { script: 'harness/media/render-page.mjs', args: [page] };
  assert.equal(renderStep({ engine: 'chrome', chrome, kind: 'dev', v: {}, page, name: 'x' }), chrome);
  const step = renderStep({ engine: 'auto', chrome, kind: 'dev', v: { from: 2, to: 6, silent: true }, page, name: 'x' });
  assert.equal(step.script, 'harness/media/engine-render.mjs');
  const plan = JSON.parse(step.args[0]);
  assert.deepEqual(plan.chrome, chrome);
  assert.deepEqual(plan.native, ['render', page, '--draft', '--fps', '30', '--size', '960x540', '--from', '2', '--to', '6', '--out', 'out/x-draft-2-6.mp4']);
});

test('native arguments for ship and the default output names follow the Chrome pipeline', () => {
  assert.deepEqual(nativeArgs('ship', { aspect: '9:16' }, 'p.html', 'x'), ['render', 'p.html', '--final', '--fps', '60', '--blur', '16', '--aspect', '9:16', '--out', 'out/x-9x16.mp4']);
  assert.equal(defaultOut('dev', 'x', {}), 'out/x-draft.mp4');
  assert.equal(nativeArgs('dev', { out: 'o.mp4' }, 'p.html', 'x').at(-1), 'o.mp4');
});

test('what native cannot do is named, and sound only counts when it would play', () => {
  assert.deepEqual(nativeBlockers({ param: ['look=riso'], aspect: 'all' }, { hasAudio: false }), ['--param', '--aspect all']);
  assert.equal(nativeBlockers({}, { hasAudio: false }).length, 0);
  assert.match(nativeBlockers({}, { hasAudio: true })[0], /^audio/);
});

test('unsupportedFeatures reads the check output', () => {
  const out = 'note: x\nunsupported css property: translate\nunsupported dom api: ResizeObserver\n';
  assert.deepEqual(unsupportedFeatures(out), ['css translate', 'dom ResizeObserver']);
  assert.deepEqual(unsupportedFeatures('check ok: p.html'), []);
});

test('auto: native when check passes, chrome naming the features when it fails, chrome with a hint when the binary is missing', () => {
  const ok = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: 0, output: '' }) });
  assert.equal(ok.use, 'native');
  const bad = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: 3, output: 'unsupported css property: mask-image\n' }) });
  assert.deepEqual([bad.use, bad.line], ['chrome', 'engine auto: using chrome, native lacks css mask-image']);
  const gone = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: true }) });
  assert.equal(gone.use, 'chrome');
  assert.match(gone.line, /VAWE_ENGINE_BIN/);
  const blocked = decideEngine({ mode: 'auto', blockers: ['--param'], probe: () => assert.fail('no probe when a flag already rules native out') });
  assert.equal(blocked.use, 'chrome');
});

test('native refuses a call it cannot do and a missing binary, each with a fix', () => {
  assert.equal(decideEngine({ mode: 'native', blockers: ['--param'], probe: () => ({}) }).use, 'refuse');
  assert.equal(decideEngine({ mode: 'native', blockers: [], probe: () => ({ missing: true }) }).use, 'refuse');
  assert.equal(decideEngine({ mode: 'native', blockers: [], probe: () => ({ missing: false, status: 3, output: '' }) }).use, 'native');
});

test('the dispatcher runs a stub binary: native on check ok, chrome on check failure', () => {
  const chrome = { script: 'tests/fixtures/engine-chrome-stub.mjs', args: ['from-chrome'] };
  const plan = { mode: 'auto', blockers: [], page, chrome, native: ['render', page] };
  const good = runDispatcher(plan, stub('[ "$1" = check ] && exit 0\necho "native $@"'));
  assert.equal(good.status, 0);
  assert.match(good.stdout, /engine auto: using native\nnative render /);
  const lacking = runDispatcher(plan, stub('[ "$1" = check ] && { echo "unsupported css property: translate"; exit 3; }\necho native'));
  assert.equal(lacking.status, 0);
  assert.match(lacking.stdout, /using chrome, native lacks css translate\nfrom-chrome/);
  const missing = runDispatcher(plan, path.join(dir, 'no-such-binary'));
  assert.match(missing.stdout, /using chrome\. vawe-engine was not found.*\nfrom-chrome/s);
});

test('the dispatcher passes the exit code of the engine through, and native refuses with exit 2', () => {
  const plan = { mode: 'native', blockers: [], page, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, native: ['render'] };
  assert.equal(runDispatcher(plan, stub('[ "$1" = check ] && exit 0\nexit 4')).status, 4);
  const refused = runDispatcher({ ...plan, blockers: ['--param'] }, stub('exit 0'));
  assert.equal(refused.status, 2);
  assert.match(refused.stderr, /use --engine chrome/);
});
