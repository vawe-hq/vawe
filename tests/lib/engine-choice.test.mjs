import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { VERBS } from '../../harness/cli/verbs.mjs';
import { parseArgs, UsageError } from '../../harness/cli/parse.mjs';
import { parseEngine, engineBin, engineAvailable, unsupportedFeatures, decideEngine, nativeArgs, nativeRuns, defaultOut, outputSize, renderStep, wantsSound } from '../../harness/cli/engine.mjs';
import { resolveFrame } from '../../harness/media/render-page.mjs';
import { probeEngine } from '../../harness/media/engine-render.mjs';
import { paramsFilm, renderEnv } from '../../harness/lib/page-params.mjs';
import { readLiveState } from '../../harness/lib/live-preview.mjs';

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
    assert.equal(parseEngine(parseArgs(verb(name), [page]).values.engine, 'chrome'), 'chrome');
    assert.equal(parseArgs(verb(name), [page, '--engine', 'auto']).values.engine, 'auto');
    assert.equal(parseArgs(verb(name), [page, '--engine=native']).values.engine, 'native');
  }
  assert.throws(() => parseEngine('gpu'), (e) => e instanceof UsageError && /valid: chrome native auto/.test(e.message));
  assert.throws(() => parseArgs(verb('dev'), [page, '--engine']), UsageError);
});

test('dev defaults to auto, ship to chrome', () => {
  assert.equal(parseEngine(parseArgs(verb('dev'), [page]).values.engine, 'auto'), 'auto');
  assert.equal(parseEngine(parseArgs(verb('ship'), [page]).values.engine), 'chrome');
});

test('the binary is VAWE_ENGINE_BIN, else the build in engine/, the package, or vawe-engine on PATH', () => {
  assert.equal(engineBin({ VAWE_ENGINE_BIN: '/x/ve' }), '/x/ve');
  assert.equal(engineBin({}, () => { throw new Error('absent'); }, () => false), 'vawe-engine');
  assert.equal(engineBin({}, (id) => `/n/${id}`, () => false), `/n/@vawe/engine-${process.platform}-${process.arch}/bin/vawe-engine`);
  assert.equal(engineBin({ VAWE_ENGINE_BIN: '/x/ve' }, () => '/never'), '/x/ve');
  const built = engineBin({}, () => '/never', (p) => p.endsWith('/engine/target/release/vawe-engine'));
  assert.ok(built.endsWith('/engine/target/release/vawe-engine'));
});

test('chrome keeps the Chrome step untouched', () => {
  const chrome = { script: 'harness/media/render-page.mjs', args: [page] };
  assert.equal(renderStep({ engine: 'chrome', chrome, kind: 'dev', v: {}, page, name: 'x' }), chrome);
  const step = renderStep({ engine: 'auto', chrome, kind: 'dev', v: { from: 2, to: 6, silent: true }, page, name: 'x' });
  assert.equal(step.script, 'harness/media/engine-render.mjs');
  const plan = JSON.parse(step.args[0]);
  assert.deepEqual(plan.chrome, chrome);
  assert.deepEqual(plan.runs, [{ native: ['render', page, '--draft', '--fps', '30', '--size', '960x540', '--from', '2', '--to', '6', '--out', 'out/x-draft-2-6.mp4'], out: 'out/x-draft-2-6.mp4' }]);
});

test('native arguments for ship and the default output names follow the Chrome pipeline', () => {
  assert.deepEqual(nativeArgs('ship', { aspect: '9:16' }, page, 'x'), ['render', page, '--final', '--fps', '60', '--blur', '16', '--size', '1080x1920', '--out', 'out/x-9x16.mp4']);
  assert.equal(defaultOut('dev', 'x', {}), 'out/x-draft.mp4');
  assert.notEqual(defaultOut('dev', 'x', { param: ['style=pop'] }), defaultOut('dev', 'x', {}));
  assert.equal(defaultOut('dev', 'x', { param: ['style=pop'] }), `out/${paramsFilm('x', renderEnv({ param: ['style=pop'] }))}-draft.mp4`);
  assert.equal(nativeArgs('dev', { out: 'o.mp4' }, page, 'x').at(-1), 'o.mp4');
});

test('a native render takes its size from the aspect as the Chrome pipeline does, the page meta when no --aspect is given', () => {
  for (const aspect of ['16:9', '9:16', '1:1', '4:5', '4:3', '1200:630']) {
    const file = path.join(dir, `aspect-${aspect.replace(':', 'x')}.html`);
    fs.writeFileSync(file, `<meta name="duration" content="1"><meta name="aspect" content="${aspect}">`);
    for (const kind of ['dev', 'ship']) {
      const { outWidth, outHeight } = resolveFrame(file, { final: kind === 'ship' });
      assert.equal(outputSize(kind, aspect), `${outWidth}x${outHeight}`);
      const args = nativeArgs(kind, {}, file, 'x');
      assert.equal(args[args.indexOf('--size') + 1], `${outWidth}x${outHeight}`, `${kind} ${aspect}`);
    }
  }
});

test('--aspect all is one native render per aspect, with the Chrome file names; --out with it is refused', () => {
  const runs = nativeRuns('ship', { aspect: 'all' }, page, 'x');
  assert.deepEqual(runs.map((r) => r.out), ['out/x-16x9.mp4', 'out/x-9x16.mp4', 'out/x-1x1.mp4', 'out/x-4x5.mp4', 'out/x-4x3.mp4']);
  assert.deepEqual(runs[1].native, ['render', page, '--final', '--fps', '60', '--blur', '16', '--size', '1080x1920', '--out', 'out/x-9x16.mp4']);
  assert.throws(() => nativeRuns('ship', { aspect: 'all', out: 'o.mp4' }, page, 'x'), UsageError);
});

test('--data puts a hash in the default native output name, as on chrome', () => {
  const data = path.join(dir, 'data.json');
  fs.writeFileSync(data, '{"b":1,"a":2}');
  assert.match(defaultOut('dev', 'x', { data }), /^out\/x-data-[0-9a-f]{8}-draft\.mp4$/);
  assert.match(defaultOut('ship', 'x', { data, aspect: '9:16' }), /^out\/x-data-[0-9a-f]{8}_9x16\.mp4$/);
  assert.throws(() => defaultOut('dev', 'x', { data: path.join(dir, 'none.json') }), UsageError);
});

test('--param and --master prores reach the engine, and sound is wanted only where chrome would mix it', () => {
  const args = nativeArgs('ship', { param: ['look=riso', 'n=2'], master: 'prores' }, page, 'x');
  assert.deepEqual(args.slice(9, -2), ['--param', 'look=riso', '--param', 'n=2', '--prores']);
  const withAudio = path.join(dir, 'audio.html');
  fs.writeFileSync(withAudio, '<meta name="duration" content="1"><audio src="x.wav"></audio>');
  assert.equal(wantsSound('dev', {}, withAudio), true);
  assert.equal(wantsSound('ship', { silent: true }, withAudio), true);
  assert.equal(wantsSound('dev', { silent: true }, withAudio), false);
  assert.equal(wantsSound('dev', { from: 1 }, withAudio), false);
  assert.equal(wantsSound('dev', {}, page), false);
});

test('probeEngine names the signal that ended the check', () => {
  assert.equal(probeEngine(stub('kill -SEGV $$'), page).failure, 'killed by SIGSEGV');
  assert.equal(probeEngine(stub('exit 3'), page).failure, undefined);
  assert.equal(probeEngine(path.join(dir, 'none'), page).missing, true);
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
  const problem = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: 3, output: 'note: x\npage problem: cannot read module ../a.js: file is missing\nerror: p.html has 1 page problem(s)\nfix: y\n' }) });
  assert.deepEqual([problem.use, problem.line], ['chrome', 'engine auto: using chrome, native cannot draw this page: cannot read module ../a.js: file is missing']);
  const several = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: 3, output: 'page problem: cannot read module a.js\npage problem: cannot read module b.js\n' }) });
  assert.equal(several.line, 'engine auto: using chrome, native cannot draw this page: cannot read module a.js (and 1 more)');
  const split = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: 3, output: 'page problem: the page cannot be drawn faithfully:\nbackdrop-filter: sepia(1) (not drawn)\nerror: x\n' }) });
  assert.equal(split.line, 'engine auto: using chrome, native cannot draw this page: the page cannot be drawn faithfully: backdrop-filter: sepia(1) (not drawn)');
  const other = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: 6, output: 'error: cannot read p.html\nfix: y\n' }) });
  assert.equal(other.line, 'engine auto: using chrome, vawe-engine check exited 6: cannot read p.html');
  const crashed = decideEngine({ mode: 'auto', blockers: [], probe: () => ({ missing: false, status: null, output: '', failure: 'killed by SIGSEGV' }) });
  assert.deepEqual([crashed.use, crashed.line], ['chrome', 'engine auto: using chrome, vawe-engine check failed: killed by SIGSEGV']);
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
  const plan = { mode: 'auto', blockers: [], page, chrome, runs: [{ native: ['render', page], out: 'o.mp4' }] };
  const good = runDispatcher(plan, stub('[ "$1" = check ] && exit 0\necho "native $@"'));
  assert.equal(good.status, 0);
  assert.match(good.stdout, /engine auto: using native\nnative render /);
  const lacking = runDispatcher(plan, stub('[ "$1" = check ] && { echo "unsupported css property: translate"; exit 3; }\necho native'));
  assert.equal(lacking.status, 0);
  assert.match(lacking.stdout, /using chrome, native lacks css translate\nfrom-chrome/);
  const missing = runDispatcher(plan, path.join(dir, 'no-such-binary'));
  assert.match(missing.stdout, /using chrome\. vawe-engine was not found.*\nfrom-chrome/s);
});

test('auto falls back to chrome when the render refuses a page that check passed; native, and any other failure, do not', () => {
  const chrome = { script: 'tests/fixtures/engine-chrome-stub.mjs', args: ['from-chrome'] };
  const plan = { mode: 'auto', blockers: [], page, chrome, runs: [{ native: ['render', page], out: 'o.mp4' }] };
  const refuses = stub('[ "$1" = check ] && exit 0\necho "error: text-shadow is not supported" >&2\nexit 3');
  const auto = runDispatcher(plan, refuses);
  assert.equal(auto.status, 0, auto.stderr);
  assert.match(auto.stdout, /engine auto: using chrome, the native render refused the page\nfrom-chrome/);
  const native = runDispatcher({ ...plan, mode: 'native' }, refuses);
  assert.equal(native.status, 3);
  assert.doesNotMatch(native.stdout, /from-chrome/);
  const crashed = runDispatcher(plan, stub('[ "$1" = check ] && exit 0\nexit 4'));
  assert.equal(crashed.status, 4);
  assert.doesNotMatch(crashed.stdout, /from-chrome/);
});

test('every native call names the vawe checkout as --root, so /core/ pages find the page clock', () => {
  const log = path.join(dir, 'args.log');
  const bin = stub(`echo "$@" >> ${log}\nexit 0`);
  const plan = { mode: 'native', blockers: [], page, sound: false, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render', page, '--out', path.join(dir, 'r.mp4')], out: path.join(dir, 'r.mp4') }] };
  assert.equal(runDispatcher(plan, bin).status, 0);
  const root = path.resolve('.');
  assert.deepEqual(fs.readFileSync(log, 'utf8').trim().split('\n'), [`check ${page} --root ${root}`, `render ${page} --out ${path.join(dir, 'r.mp4')} --root ${root}`]);
});

test('a draft passes --motion only to an engine whose help names it, and prints the pixel advice of the file it wrote', () => {
  const log = path.join(dir, 'motion-args.log');
  const out = path.join(dir, 'm-draft.mp4');
  const motion = path.join(dir, 'm.motion.json');
  const frames = Array.from({ length: 60 }, (_, i) => ({ t: i / 30, camera: { tx: 0, ty: 0, scale: 0, rot: 0 }, known_share: 0.9, groups: [] }));
  fs.writeFileSync(path.join(dir, 'motion.json.src'), JSON.stringify({ v: 1, fps: 30, w: 64, h: 36, grid: [4, 2], frames }));
  const plan = { mode: 'native', blockers: [], page, sound: false, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render', page, '--out', out], out, motion }] };
  const knows = stub(`case "$*" in *--help*) echo "  --motion <path>"; exit 0;; esac\necho "$@" >> ${log}\n[ "$1" = render ] && cp ${path.join(dir, 'motion.json.src')} ${motion}\nexit 0`);
  const r = runDispatcher(plan, knows);
  assert.equal(r.status, 0, r.stderr);
  assert.match(fs.readFileSync(log, 'utf8'), new RegExp(`--out ${out} --motion ${motion} --root`));
  assert.match(r.stdout, /advice: rule live-hold @0\.\d+s dead-hold: nothing moves/);
  fs.rmSync(log, { force: true });
  const old = stub(`case "$*" in *--help*) echo "usage: render <page>"; exit 0;; esac\necho "$@" >> ${log}\nexit 0`);
  assert.equal(runDispatcher(plan, old).status, 0);
  assert.doesNotMatch(fs.readFileSync(log, 'utf8'), /--motion/);
});

test('the dispatcher passes the exit code of the engine through, and native refuses with exit 2', () => {
  const plan = { mode: 'native', blockers: [], page, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render'], out: 'o.mp4' }] };
  assert.equal(runDispatcher(plan, stub('[ "$1" = check ] && exit 0\nexit 4')).status, 4);
  const refused = runDispatcher({ ...plan, blockers: ['--param'] }, stub('exit 0'));
  assert.equal(refused.status, 2);
  assert.match(refused.stderr, /^error: .*cannot render this call: --param\nfix: use --engine chrome/s);
});

test('native and auto add the page sound to the silent mp4 the engine wrote', () => {
  const film = path.join(dir, 'film');
  fs.mkdirSync(film);
  fs.writeFileSync(path.join(film, 'page.html'), '<meta name="duration" content="1"><section data-world="a"></section><audio src="tone.wav" data-at="0.2"></audio>');
  const tone = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'lavfi', '-i', 'sine=frequency=440:duration=0.5', path.join(film, 'tone.wav')]);
  assert.equal(tone.status, 0);
  const out = path.join(film, 'out.mp4');
  const engine = stub(`[ "$1" = check ] && exit 0\nffmpeg -y -loglevel error -f lavfi -i color=c=black:s=64x64:r=30:d=1 -c:v libx264 -pix_fmt yuv420p "${out}"`);
  const hasAudio = () => spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'a', '-show_entries', 'stream=codec_name', '-of', 'csv=p=0', out], { encoding: 'utf8' }).stdout.trim();
  for (const mode of ['native', 'auto']) {
    fs.rmSync(out, { force: true });
    const plan = { mode, blockers: [], page: path.join(film, 'page.html'), sound: true, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render'], out }] };
    const r = runDispatcher(plan, engine);
    assert.equal(r.status, 0, r.stderr);
    assert.equal(hasAudio(), 'aac');
  }
  fs.rmSync(out, { force: true });
  const silent = runDispatcher({ mode: 'native', blockers: [], page: path.join(film, 'page.html'), sound: false, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render'], out }] }, engine);
  assert.equal(silent.status, 0);
  assert.equal(hasAudio(), '');
});

test('native --data renders a sibling copy of the page that sets window.VAWE_DATA, and removes it; --small encodes the output again', () => {
  const film = path.join(dir, 'datafilm');
  fs.mkdirSync(film);
  const html = '<meta name="duration" content="1"><section data-world="a"></section>';
  fs.writeFileSync(path.join(film, 'page.html'), html);
  const seen = path.join(film, 'seen.html');
  const out = path.join(film, 'out.mp4');
  const engine = stub(`[ "$1" = check ] && exit 0\ncp "$2" "${seen}"\nffmpeg -y -loglevel error -f lavfi -i color=c=black:s=64x64:r=30:d=1 -c:v libx264 -pix_fmt yuv420p "${out}"`);
  const page = path.join(film, 'page.html');
  const plan = { mode: 'native', blockers: [], page, sound: false, small: true, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render', page, '--out', out], out }] };
  const r = spawnSync(process.execPath, ['harness/media/engine-render.mjs', JSON.stringify(plan)], { encoding: 'utf8', env: { ...process.env, VAWE_ENGINE_BIN: engine, VAWE_DATA: '{"a":"</script>"}' } });
  assert.equal(r.status, 0, r.stderr);
  assert.match(fs.readFileSync(seen, 'utf8'), /^<script>window\.VAWE_DATA = \{"a":"\\u003c\/script>"\};<\/script>\n<meta name="duration"/);
  assert.deepEqual(fs.readdirSync(film).filter((f) => f.startsWith('.vawe-data')), []);
  assert.ok(fs.statSync(out).size > 0);
});

test('native --lock-length writes the stated length back as the meta says, and says so when it is already a number', () => {
  const film = path.join(dir, 'lockfilm');
  fs.mkdirSync(film);
  const page = path.join(film, 'page.html');
  fs.writeFileSync(page, '<meta name="duration" content="1"><section data-world="a"></section>');
  const plan = { mode: 'native', blockers: [], page, sound: false, lockLength: true, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render'], out: path.join(film, 'o.mp4') }] };
  const r = runDispatcher(plan, stub('[ "$1" = check ] && exit 0\nexit 0'));
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /the length is already a number, nothing to lock/);
});

test('engineAvailable reports availability, bin, and source', () => {
  const okBin = stub('exit 0');
  assert.deepEqual(engineAvailable({ VAWE_ENGINE_BIN: okBin }), { available: true, bin: okBin, source: 'env' });
  const badBin = path.join(dir, 'missing-ve');
  assert.deepEqual(engineAvailable({ VAWE_ENGINE_BIN: badBin }), { available: false, bin: badBin, source: 'env' });
  const fallback = engineAvailable({ PATH: '' });
  assert.equal(typeof fallback.available, 'boolean');
  assert.ok(fallback.bin);
  assert.ok(fallback.source);
});

test('renderNative writes .live.json telemetry on success and error', () => {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-live-native-'));
  const filmDir = path.join(work, 'films', 'demo');
  fs.mkdirSync(filmDir, { recursive: true });
  const filmPage = path.join(filmDir, 'page.html');
  fs.writeFileSync(filmPage, '<meta name="duration" content="1"><section data-world="a"></section>');
  const out = path.join(work, 'out', 'demo-draft.mp4');
  const okPlan = { mode: 'native', blockers: [], page: filmPage, sound: false, chrome: { script: 'tests/fixtures/engine-chrome-stub.mjs', args: [] }, runs: [{ native: ['render', filmPage, '--out', out], out }] };
  const okRes = spawnSync(process.execPath, ['harness/media/engine-render.mjs', JSON.stringify(okPlan)], {
    encoding: 'utf8',
    env: { ...process.env, VAWE_WORK: work, VAWE_ENGINE_BIN: stub('[ "$1" = check ] && exit 0\nexit 0') },
  });
  assert.equal(okRes.status, 0, okRes.stderr);
  const doneLive = readLiveState('demo', work);
  assert.equal(doneLive.state, 'done');
  assert.equal(doneLive.engine, 'native');
  assert.equal(doneLive.outPath, out);

  const errRes = spawnSync(process.execPath, ['harness/media/engine-render.mjs', JSON.stringify(okPlan)], {
    encoding: 'utf8',
    env: { ...process.env, VAWE_WORK: work, VAWE_ENGINE_BIN: stub('[ "$1" = check ] && exit 0\nexit 4') },
  });
  assert.equal(errRes.status, 4);
  const errLive = readLiveState('demo', work);
  assert.equal(errLive.state, 'error');
  assert.equal(errLive.engine, 'native');
  assert.match(errLive.reason, /exited 4/);
  fs.rmSync(work, { recursive: true, force: true });
});

test('engineStatus reports the binary, its version and whether ANGLE is present', async () => {
  const { engineStatus, angleDir } = await import('../../harness/cli/engine.mjs');
  const run = (bin, args) => (bin === '/e/vawe-engine' && args[0] === '--version' ? 'vawe-engine 0.0.1\n' : null);
  const env = { VAWE_ENGINE_BIN: '/e/vawe-engine' };
  const both = (d) => new Set([`${d}/libEGL.dylib`, `${d}/libGLESv2.dylib`]);
  const withAngle = engineStatus({ ...env, VE_ANGLE_DIR: '/a' }, run, (p) => both('/a').has(p));
  assert.deepEqual(withAngle, { found: true, bin: '/e/vawe-engine', source: 'env', version: 'vawe-engine 0.0.1', webgl: true });
  assert.equal(engineStatus({ ...env, VE_ANGLE_DIR: '/a' }, run, () => false).webgl, false);
  assert.equal(angleDir('/e/vawe-engine', {}, (p) => both('/e').has(p)), '/e');
  assert.equal(engineStatus({ VAWE_ENGINE_BIN: '/none' }, run).found, false);
});
