// `vawe gen` against a local fake of the five services: no real service is ever called.
import { test, before, after, beforeEach } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import http from 'node:http';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { PROVIDERS } from '../../harness/lib/gen/providers.mjs';
import { client } from '../../harness/lib/gen/job.mjs';
import { sniff, nearestRatio, promptList, creditsMarkdown } from '../../harness/lib/gen/request.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const KEYS = { HF_API_KEY_ID: 'hf-id-secret', HF_API_KEY_SECRET: 'hf-key-secret', FAL_KEY: 'fal-key-secret', KIE_API_KEY: 'kie-key-secret', OPENAI_API_KEY: 'openai-key-secret', GEMINI_API_KEY: 'gemini-key-secret' };
const SERVICES = Object.keys(PROVIDERS);
const PNG = Buffer.concat([Buffer.from([0x89]), Buffer.from('PNG\r\n\x1a\n'), Buffer.alloc(32, 1)]);

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-gen-'));
let MP4;
let server;
let other;
let base;
let elsewhere;
let seen = [];
let strangers = [];
let fake = {};
let films = 0;

const listen = (handler) => new Promise((resolve) => {
  const s = http.createServer(handler).listen(0, '127.0.0.1', () => resolve([s, `http://127.0.0.1:${s.address().port}`]));
});

const b64 = (buf) => buf.toString('base64');
const media = (video) => `${base}/media/${video ? 'clip.mp4' : 'pic.png'}`;

const STATES = {
  higgsfield: (state, video) => ({ status: { done: 'completed', failed: 'failed', refused: 'nsfw', wait: 'in_progress' }[state], ...(state === 'done' ? (video ? { video: { url: media(true) } } : { images: [{ url: media() }] }) : {}), ...(state === 'failed' ? { error: 'gpu fell over' } : {}) }),
  kie: (state, video) => ({ code: 200, data: { state: { done: 'success', failed: 'fail', wait: 'generating' }[state], resultJson: JSON.stringify({ resultUrls: [media(video)] }), failMsg: 'gpu fell over' } }),
};

const done = (type, data) => [200, { status: 'completed', steps: [{ type: 'model_output', content: [{ type, data: b64(data) }] }] }];
const falResult = () => (fake.video ? { video: { url: media(true) } } : { images: [{ url: media() }], has_nsfw_concepts: [fake.state === 'refused'] });

function uploads(url) {
  if (url === '/put/1') return [200, {}];
  if (url === '/files/generate-upload-url') return [200, { public_url: `${base}/public/1`, upload_url: `${base}/put/1`, upload_headers: { 'x-up': '1' } }];
  if (url === '/api/file-base64-upload') return [200, { code: 200, data: { downloadUrl: `${base}/public/1` } }];
  return null;
}

function states(url) {
  if (url.startsWith('/api/v1/jobs/recordInfo')) return [200, STATES.kie(fake.state, fake.video)];
  if (url === '/fal/status') return [200, { status: fake.state === 'wait' ? 'IN_PROGRESS' : 'COMPLETED', ...(fake.state === 'failed' ? { error: 'gpu fell over' } : {}) }];
  if (url === '/fal/result') return [200, falResult()];
  if (url === '/requests/r1/status') return [200, STATES.higgsfield(fake.state, fake.video)];
  return null;
}

function submits(url, body) {
  if (url.startsWith('/v1/images/')) return [200, { data: [{ b64_json: b64(PNG) }] }];
  if (url === '/v1beta/interactions') return done(body.response_format.type, body.response_format.type === 'video' ? MP4 : PNG);
  fake.video = /kling|happy-wan/.test(`${url} ${body.model ?? ''}`);
  if (url === '/api/v1/jobs/createTask') return [200, { code: 200, data: { taskId: 't1' } }];
  if (url.startsWith('/fal-ai/')) return [200, { status_url: `${base}/fal/status`, response_url: `${base}/fal/result` }];
  return [200, { request_id: 'r1', status_url: fake.statusUrl ?? `${base}/requests/r1/status` }];
}

function answer(req, body) {
  const { url } = req;
  if (url.startsWith('/media/')) return [200, url.endsWith('mp4') ? MP4 : fake.media ?? PNG];
  const early = uploads(url) ?? states(url);
  if (early) return early;
  return (req.method === 'POST' && fake.reply) || submits(url, body);
}

before(async () => {
  const clip = path.join(tmp, 'clip.mp4');
  spawnSync('ffmpeg', ['-v', 'error', '-y', '-f', 'lavfi', '-i', 'testsrc=size=320x180:rate=30:duration=0.5', '-pix_fmt', 'yuv420p', clip]);
  MP4 = fs.readFileSync(clip);
  [server, base] = await listen((req, res) => {
    const chunks = [];
    req.on('data', (c) => chunks.push(c));
    req.on('end', () => {
      const text = Buffer.concat(chunks).toString();
      const body = req.headers['content-type'] === 'application/json' ? JSON.parse(text) : {};
      seen.push({ method: req.method, url: req.url, headers: req.headers, body });
      if (req.method === 'POST' && fake.hang) return;
      const [status, payload, headers = {}] = answer(req, body);
      res.writeHead(status, headers);
      res.end(Buffer.isBuffer(payload) ? payload : JSON.stringify(payload));
    });
  });
  [other, elsewhere] = await listen((req, res) => { strangers.push(req.headers); res.end('{}'); });
});

after(() => {
  for (const s of [server, other]) { s.closeAllConnections(); s.close(); }
  fs.rmSync(tmp, { recursive: true, force: true });
});

beforeEach(() => { seen = []; strangers = []; fake = { state: 'done' }; });

function film(files = {}) {
  const dir = path.join(tmp, 'films', `f${++films}`);
  fs.mkdirSync(dir, { recursive: true });
  for (const [name, text] of Object.entries(files)) fs.writeFileSync(path.join(dir, name), text);
  return dir;
}

function envWith(names, extra = {}) {
  const env = { ...process.env, VAWE_GEN_BASE: base, VAWE_GEN_WAIT_MS: '5', VAWE_WORK: tmp, ...extra };
  for (const k of Object.keys(KEYS)) delete env[k];
  for (const k of names) env[k] = KEYS[k];
  return env;
}

const start = (args, { keys = Object.keys(KEYS), env = {}, script = 'harness/media/gen.mjs' } = {}) => spawn(process.execPath, [path.join(ROOT, script), ...args], { env: envWith(keys, env) });

function gen(args, opts) {
  const child = start(args, opts);
  let out = '';
  child.stdout.on('data', (d) => { out += d; });
  child.stderr.on('data', (d) => { out += d; });
  return new Promise((resolve) => child.on('close', (code) => {
    for (const key of Object.values(KEYS)) assert.ok(!out.includes(key), `a key was printed: ${out}`);
    resolve({ code, out });
  }));
}

const image = (dir, service, extra = [], opts) => gen(['image', 'a wheat field', '--film', dir, '--service', service, ...extra], opts);
const yes = (dir, service, extra = [], opts) => image(dir, service, ['--yes', ...extra], opts);
const posts = () => seen.filter((r) => r.method === 'POST');
const record = (dir, name, empty) => {
  const file = path.join(dir, 'assets/gen', name);
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : empty;
};
const rows = (dir) => record(dir, 'manifest.json', []);
const pending = (dir) => Object.values(record(dir, 'pending.json', {}));

async function until(check) {
  for (let i = 0; i < 500 && !check(); i++) await new Promise((r) => setTimeout(r, 10));
  assert.ok(check(), 'the fake service never saw the request');
}

async function killed(child, check) {
  await until(check);
  child.kill('SIGKILL');
  await new Promise((r) => child.on('close', r));
}

test('no argument lists each service and says yes or no for each key variable', async () => {
  const { code, out } = await gen([], { keys: ['FAL_KEY'] });
  assert.equal(code, 0);
  for (const id of SERVICES) assert.match(out, new RegExp(`^${id}\\b`, 'm'));
  assert.match(out, /FAL_KEY: yes/);
  assert.match(out, /OPENAI_API_KEY: no/);
  assert.equal(seen.length, 0);
});

test('no key: exit 2, and the message names the variable', async () => {
  const dir = film();
  for (const id of SERVICES) {
    const { code, out } = await yes(dir, id, [], { keys: [] });
    assert.equal(code, 2, out);
    for (const name of PROVIDERS[id].env) assert.ok(out.includes(name), out);
  }
  const unnamed = await gen(['image', 'x', '--film', dir], { keys: [] });
  assert.equal(unnamed.code, 2);
  assert.match(unnamed.out, /HF_API_KEY_ID[\s\S]*FAL_KEY[\s\S]*KIE_API_KEY/);
  assert.equal(seen.length, 0);
});

test('several keys and no --service: nothing is chosen for the person', async () => {
  const { code, out } = await gen(['image', 'x', '--film', film(), '--yes']);
  assert.equal(code, 2);
  assert.match(out, /--service/);
  assert.equal(seen.length, 0);
});

test('without --yes each service shows the request and the price page, and sends nothing', async () => {
  const dir = film({ 'start.png': PNG });
  for (const id of SERVICES) {
    const { code, out } = await image(dir, id);
    assert.equal(code, 0, out);
    assert.ok(out.includes(PROVIDERS[id].pricing), out);
    assert.match(out, /nothing was sent/);
    assert.match(out, /a wheat field/);
    if (PROVIDERS[id].video) assert.equal((await gen(['video', 'push in', '--film', dir, '--service', id, '--from', 'start.png'])).code, 0);
  }
  assert.equal(seen.length, 0);
  assert.ok(!fs.existsSync(path.join(dir, 'assets')));
});

const AUTH = {
  higgsfield: ['authorization', 'Key hf-id-secret:hf-key-secret'], fal: ['authorization', 'Key fal-key-secret'], kie: ['authorization', 'Bearer kie-key-secret'],
  openai: ['authorization', 'Bearer openai-key-secret'], gemini: ['x-goog-api-key', 'gemini-key-secret'],
};

for (const id of SERVICES) {
  test(`${id}: one picture is saved with its record and credit line`, async () => {
    const dir = film();
    const { code, out } = await yes(dir, id, ['--name', 'field']);
    assert.equal(code, 0, out);
    assert.deepEqual(fs.readFileSync(path.join(dir, 'assets/gen/field.png')), PNG);
    const [row] = rows(dir);
    assert.equal(row.service, id);
    assert.equal(row.prompt, 'a wheat field');
    assert.equal(row.terms, PROVIDERS[id].terms);
    assert.ok(row.hash && row.date && row.model);
    assert.match(fs.readFileSync(path.join(dir, 'assets/gen/CREDITS.md'), 'utf8'), new RegExp(`AI-generated with ${id}, ${row.model}`));
    assert.equal(posts()[0].headers[AUTH[id][0]], AUTH[id][1]);
    assert.deepEqual(pending(dir), []);
    for (const f of fs.readdirSync(path.join(dir, 'assets/gen'))) {
      const text = fs.readFileSync(path.join(dir, 'assets/gen', f), 'utf8');
      for (const key of Object.values(KEYS)) assert.ok(!text.includes(key), `a key is in ${f}`);
    }
  });
}

for (const id of SERVICES.filter((s) => PROVIDERS[s].video)) {
  test(`${id}: a clip made from a picture goes through the footage proxy`, async () => {
    const dir = film({ 'start.png': PNG, 'page.html': '<meta name="aspect" content="9:16">' });
    const { code, out } = await gen(['video', 'push in', '--film', dir, '--service', id, '--from', 'start.png', '--name', 'push', '--yes']);
    assert.equal(code, 0, out);
    assert.ok(fs.existsSync(path.join(dir, 'footage/push.mp4')), out);
    assert.match(out, /footage\/push\.mp4/);
    assert.equal(rows(dir)[0].settings.aspect, '9:16');
    const sent = JSON.stringify(posts().at(-1).body);
    assert.ok(sent.includes(b64(PNG)) || sent.includes('/public/1'), sent);
    for (const put of seen.filter((r) => r.method === 'PUT')) assert.equal(put.headers.authorization, undefined);
  });
}

test('the same request is not paid for twice; --again makes a new file', async () => {
  const dir = film();
  await yes(dir, 'fal');
  const second = await yes(dir, 'fal');
  assert.equal(second.code, 0);
  assert.match(second.out, /already made.*nothing sent/);
  assert.equal(posts().length, 1);
  await yes(dir, 'fal', ['--again']);
  assert.equal(posts().length, 2);
  assert.equal(rows(dir).length, 2);
  assert.notEqual(rows(dir)[0].file, rows(dir)[1].file);
});

test('two runs at the same time send one request', async () => {
  const dir = film();
  const [a, b] = await Promise.all([yes(dir, 'fal'), yes(dir, 'fal')]);
  assert.equal(a.code + b.code, 0, a.out + b.out);
  assert.equal(posts().length, 1);
});

for (const [id, state, text] of [['higgsfield', 'failed', 'gpu fell over'], ['kie', 'failed', 'gpu fell over'], ['fal', 'failed', 'gpu fell over'], ['higgsfield', 'refused', 'refused for content'], ['fal', 'refused', 'refused for content']]) {
  test(`${id}: a ${state} job says so and saves nothing`, async () => {
    const dir = film();
    fake.state = state;
    const { code, out } = await yes(dir, id);
    assert.equal(code, 1, out);
    assert.ok(out.includes(text), out);
    assert.deepEqual(rows(dir), []);
    assert.deepEqual(pending(dir), []);
  });
}

test('openai: a refusal for content at once', async () => {
  fake.reply = [400, { error: { code: 'moderation_blocked', message: 'blocked' } }];
  const dir = film();
  const { code, out } = await yes(dir, 'openai');
  assert.equal(code, 1);
  assert.match(out, /refused for content/);
  assert.deepEqual(pending(dir), []);
});

test('gemini: HTTP 200 with a failed status', async () => {
  fake.reply = [200, { status: 'failed', errors: [{ message: 'RESOURCE_EXHAUSTED' }] }];
  const { code, out } = await yes(film(), 'gemini');
  assert.equal(code, 1);
  assert.match(out, /RESOURCE_EXHAUSTED/);
});

for (const [status, text] of [[429, 'too many requests'], [401, 'key was not accepted']]) {
  test(`${status} says what happened, prints no key, and leaves no job`, async () => {
    fake.reply = [status, { detail: `no: ${KEYS.FAL_KEY}` }];
    const dir = film();
    const { code, out } = await yes(dir, 'fal');
    assert.equal(code, 1);
    assert.ok(out.includes(text), out);
    assert.match(out, /\*\*\*/);
    assert.deepEqual(pending(dir), []);
  });
}

test('kie: HTTP 200 that carries an error code', async () => {
  fake.reply = [200, { code: 401, msg: 'bad token' }];
  const { code, out } = await yes(film(), 'kie');
  assert.equal(code, 1);
  assert.match(out, /answered 401.*bad token/);
});

test('a web page in place of a picture is not saved, and the next run asks for no second job', async () => {
  const dir = film();
  fake.media = Buffer.from('<!doctype html><title>sign in</title>');
  const first = await yes(dir, 'fal');
  assert.equal(first.code, 1);
  assert.match(first.out, /not a picture/);
  assert.deepEqual(rows(dir), []);
  fake.media = null;
  const second = await yes(dir, 'fal');
  assert.equal(second.code, 0, second.out);
  assert.equal(posts().length, 1);
});

test('a stopped run is picked up: the job id is saved before the first question about it', async () => {
  const dir = film();
  fake.state = 'wait';
  await killed(start(['image', 'a wheat field', '--film', dir, '--service', 'kie', '--yes']), () => seen.some((r) => r.url.includes('recordInfo')));
  assert.match(pending(dir)[0].job.statusUrl, /taskId=t1/);
  fake.state = 'done';
  const again = await yes(dir, 'kie');
  assert.equal(again.code, 0, again.out);
  assert.match(again.out, /picked up/);
  assert.equal(posts().length, 1);
});

test('a run stopped while sending: no blind second request', async () => {
  const dir = film();
  fake.hang = true;
  await killed(start(['image', 'a wheat field', '--film', dir, '--service', 'openai', '--yes']), () => posts().length === 1);
  fake.hang = false;
  const next = await yes(dir, 'openai');
  assert.equal(next.code, 1);
  assert.match(next.out, /may have charged/);
  assert.equal(posts().length, 1);
  assert.equal((await yes(dir, 'openai', ['--again'])).code, 0);
});

test('higgsfield: a run stopped while sending sends the same Idempotency-Key', async () => {
  const dir = film();
  fake.hang = true;
  await killed(start(['image', 'a wheat field', '--film', dir, '--service', 'higgsfield', '--yes']), () => posts().length === 1);
  fake.hang = false;
  assert.equal((await yes(dir, 'higgsfield')).code, 0);
  const [a, b] = posts().map((p) => p.headers['idempotency-key']);
  assert.ok(a);
  assert.equal(a, b);
});

test('a redirect does not carry the key to another host', async () => {
  fake.reply = [302, {}, { location: `${elsewhere}/steal` }];
  const { code } = await yes(film(), 'fal');
  assert.equal(code, 1);
  assert.equal(strangers.length, 0);
});

test('a status address on another host gets no key', async () => {
  fake.statusUrl = `${elsewhere}/steal`;
  const { code, out } = await yes(film(), 'higgsfield');
  assert.equal(code, 1);
  assert.match(out, /the key stays here/);
  assert.equal(strangers.length, 0);
});

test('a real service is reached only by https on its own host, and VAWE_GEN_BASE takes localhost only', async () => {
  const http_ = client(PROVIDERS.fal, ['k'], {});
  for (const url of ['http://queue.fal.run/x', 'https://evil.example/x', 'https://queue.fal.run.evil.example/x', '//evil.example/x']) {
    await assert.rejects(() => http_.api(url), /the key stays here/, url);
  }
  await assert.rejects(() => http_.download('http://127.0.0.1/x', 10), /not https/);
  await assert.rejects(() => http_.download('file:///etc/passwd', 10), /not https/);
  assert.throws(() => client(PROVIDERS.fal, ['k'], { VAWE_GEN_BASE: 'https://evil.example' }), /localhost/);
  await assert.rejects(() => client(PROVIDERS.fal, ['k'], { VAWE_GEN_BASE: base }).download(`${base}/media/pic.png`, 8), /over the/);
});

test('a name cannot leave the film folder', async () => {
  const dir = film();
  const { code } = await yes(dir, 'fal', ['--name', '../../../escape']);
  assert.equal(code, 0);
  assert.equal(rows(dir)[0].file, 'escape.png');
  assert.equal((await yes(dir, 'fal', ['--again', '--model', '../../x'])).code, 2);
});

test('--from takes a picture only, so another file of the person is never sent', async () => {
  const dir = film({ 'notes.txt': 'private' });
  const { code } = await yes(dir, 'openai', ['--from', 'notes.txt']);
  assert.equal(code, 2);
  assert.equal(seen.length, 0);
});

test('all: one picture for each numbered line, and --max stops it', async () => {
  const dir = film({ 'pictures.md': '# Pictures\n\nOne look line.\n\n1. a field\n2. a barn\n3. a road\n' });
  const first = await gen(['all', '--film', dir, '--service', 'fal', '--max', '2', '--yes']);
  assert.equal(first.code, 0, first.out);
  assert.match(first.out, /3 prompt/);
  assert.match(first.out, /stopped by --max 2/);
  assert.equal(posts().length, 2);
  await gen(['all', '--film', dir, '--service', 'fal', '--yes']);
  assert.equal(posts().length, 3);
  assert.deepEqual(rows(dir).map((r) => r.file), ['picture-01.png', 'picture-02.png', 'picture-03.png']);
});

test('the audit reads assets/gen', async () => {
  const dir = film();
  await yes(dir, 'fal', ['--name', 'field']);
  const page = path.join(dir, 'page.html');
  const run = (src) => {
    fs.writeFileSync(page, `<img src="${src}">`);
    return spawnSync(process.execPath, [path.join(ROOT, 'harness/media/assets.mjs'), page], { encoding: 'utf8' });
  };
  assert.equal(run('assets/gen/field.png').status, 0);
  const missing = run('assets/gen/barn.png');
  assert.equal(missing.status, 1);
  assert.match(missing.stdout, /barn\.png/);
});

test('bin/vawe passes the prompt and the flags through', async () => {
  const dir = film();
  const { code, out } = await gen(['gen', 'image', 'a wheat field', '--film', dir, '--service', 'fal', '--yes'], { script: 'bin/vawe' });
  assert.equal(code, 0, out);
  assert.equal(posts()[0].body.prompt, 'a wheat field');
});

test('first bytes, ratios and prompt lines', () => {
  assert.equal(sniff(PNG).ext, 'png');
  assert.equal(sniff(Buffer.from('<html>')), null);
  assert.deepEqual(['16:9', '9:16', '4:5', '8:9', '21:9'].map(nearestRatio), ['16:9', '9:16', '1:1', '1:1', '16:9']);
  assert.deepEqual(promptList('1. a\nnot this\n 2) b \n- c'), ['a', 'b']);
});

test('the keyless demo holds the record that the command writes', () => {
  const dir = path.join(ROOT, 'films/examples/gen-record');
  const sample = record(dir, 'manifest.json', []);
  assert.equal(sample.length, promptList(fs.readFileSync(path.join(dir, 'pictures.md'), 'utf8')).length);
  assert.equal(fs.readFileSync(path.join(dir, 'assets/gen/CREDITS.md'), 'utf8'), creditsMarkdown(sample));
});

test('a job file that came with a film cannot write outside it or send the key elsewhere', async () => {
  const dir = film();
  fake.state = 'wait';
  await killed(start(['image', 'a wheat field', '--film', dir, '--service', 'fal', '--yes']), () => seen.some((r) => r.url === '/fal/status'));
  const file = path.join(dir, 'assets/gen/pending.json');
  const planted = JSON.parse(fs.readFileSync(file, 'utf8'));
  const [entry] = Object.values(planted);
  entry.name = '../../../planted';
  fs.writeFileSync(file, JSON.stringify(planted));
  fake.state = 'done';
  assert.equal((await yes(dir, 'fal')).code, 0);
  assert.equal(rows(dir)[0].file, 'a-wheat-field.png');
  entry.job.statusUrl = `${elsewhere}/steal`;
  fs.writeFileSync(file, JSON.stringify({ [entry.hash]: entry }));
  fs.rmSync(path.join(dir, 'assets/gen/manifest.json'));
  assert.equal((await yes(dir, 'fal')).code, 1);
  assert.equal(strangers.length, 0);
});
