// A capture step that never resolves is caught by the stall watchdog: the first stall names the worker,
// frame and step and retries the slice; SLICE_ATTEMPTS stalls on the same slice are an error. The stall limit is a
// multiple of a calibration render of the same page without the stall, so a loaded machine scales both. Needs Chrome.
//   node --test tests/media/render-stall.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import http from 'node:http';
import { renderPage, InvariantError, SLICE_ATTEMPTS, stallLimitMs, stallCause } from '../../harness/media/render-page.mjs';

// Each slice opens its own browser for a page outside the repo, so the count of stalls lives in this process:
// the page asks a local counter, and `once` stalls only on the first ask.
const page = (stall, once, port) => `<!doctype html><html><head><meta charset="utf-8"><meta name="duration" content="0.5">
<style>body{margin:0;background:#123}</style></head><body><script>
window.seek = (t) => {
  document.body.style.background = 'rgb(' + Math.round(t * 400) + ',40,90)';
  if (!${stall} || t < 0.2) return;
  const ask = new XMLHttpRequest();
  ask.open('GET', 'http://127.0.0.1:${port}/stall', false);
  ask.send();
  if (${once} && ask.responseText !== '1') return;
  return new Promise(() => {});
};
</script></body></html>`;

// A slice opens its page and runs 15 frames in the calibration capture; one step is far shorter than all of it.
const STALL_PER_CAPTURE = 2;
const STALL_FLOOR_MS = 1500;

async function render(name, { stall = true, once = false, stallMs = STALL_FLOOR_MS, stallFloorMs }, dir) {
  let asks = 0;
  const counter = http.createServer((req, res) => {
    res.writeHead(200, { 'Access-Control-Allow-Origin': '*' });
    res.end(String(++asks));
  });
  await new Promise((r) => counter.listen(0, '127.0.0.1', r));
  fs.mkdirSync(path.join(dir, name));
  const pagePath = path.join(dir, name, 'page.html');
  fs.writeFileSync(pagePath, page(stall, once, counter.address().port));
  const logged = [];
  const error = console.error;
  console.error = (line) => logged.push(String(line));
  try {
    return { r: await renderPage(pagePath, path.join(dir, `${name}.mp4`), { fps: 30, workers: 1, stallMs, stallFloorMs }), logged };
  } catch (e) { return { e, logged }; } finally { console.error = error; counter.close(); }
}

async function stallLimit(dir) {
  const { r, e } = await render('calibrate', { stall: false }, dir);
  assert.equal(e, undefined, e && e.message);
  return Math.max(STALL_FLOOR_MS, STALL_PER_CAPTURE * r.captureMs);
}

test('a stalled seek retries its slice and the render finishes', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-stall-'));
  try {
    const { r, e, logged } = await render('once', { once: true, stallMs: await stallLimit(dir) }, dir);
    assert.equal(e, undefined, e && e.message);
    assert.equal(r.frames, 15);
    assert.deepEqual(r.restarted, ['0.00-0.50s']);
    assert.match(logged.join('\n'), new RegExp(String.raw`render stalled: worker 1, frame 6 \(0\.20 s\), in seek for \d+ s .*Likely cause: .*; retrying slice 0\.00-0\.50s on a fresh page \(attempt 2 of ${SLICE_ATTEMPTS}\)`));
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('a stall on every attempt of a slice is an error that names the step', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-stall-'));
  try {
    const { e } = await render('always', { stallMs: await stallLimit(dir) }, dir);
    assert.ok(e instanceof InvariantError, String(e));
    assert.match(e.message, new RegExp(String.raw`render stalled: worker 1, frame 6 \(0\.20 s\), in seek .*Likely cause: .*, ${SLICE_ATTEMPTS} times on slice 0\.00-0\.50s`));
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('stallLimitMs: 10 times the median frame, between the floor and the ceiling', () => {
  const fast = [100, 120, 90, 110, 100, 95];
  assert.equal(stallLimitMs([100, 120], 'seek', 60000), 60000);
  assert.equal(stallLimitMs(fast, 'open page', 60000), 60000);
  assert.equal(stallLimitMs(fast, 'screenshot', 60000), 15000);
  assert.equal(stallLimitMs([2000, 2400, 2200, 2100, 2300], 'screenshot', 60000), 22000);
  assert.equal(stallLimitMs([30000, 31000, 29000, 32000, 30000], 'seek', 60000), 60000);
  assert.equal(stallLimitMs(fast, 'seek', 5000), 5000);
  assert.match(stallCause('screenshot'), /GPU/);
});

test('a stall on a page with fast frames is caught at 10 times the median frame, not at the ceiling', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-stall-'));
  try {
    const started = Date.now();
    const { r, e, logged } = await render('adaptive', { once: true, stallMs: 120000, stallFloorMs: 500 }, dir);
    assert.equal(e, undefined, e && e.message);
    assert.deepEqual(r.restarted, ['0.00-0.50s']);
    assert.match(logged.join('\n'), /frame 6 \(0\.20 s\), in seek for \d+ s \(\d+\.\d s is 10 times the median frame of [\d.]+ s\)\. Likely cause: the page does heavy/);
    assert.ok(Date.now() - started < 60000, 'the 120 s ceiling was waited for');
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

test('the first frame of a page may take longer than 10 times the median frame', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-stall-'));
  const FIRST_SEEK_MS = 3000;
  const slow = http.createServer((req, res) => setTimeout(() => { res.writeHead(200, { 'Access-Control-Allow-Origin': '*' }); res.end(); }, FIRST_SEEK_MS));
  await new Promise((r) => slow.listen(0, '127.0.0.1', r));
  try {
    const pagePath = path.join(dir, 'page.html');
    fs.writeFileSync(pagePath, `<!doctype html><html><head><meta charset="utf-8"><meta name="duration" content="2.1"></head><body><script>
let ready = false;
window.seek = (t) => {
  document.body.style.background = 'rgb(' + Math.round(t * 100) + ',40,90)';
  if (ready) return;
  ready = true;
  const ask = new XMLHttpRequest();
  ask.open('GET', 'http://127.0.0.1:${slow.address().port}/', false);
  ask.send();
};
</script></body></html>`);
    const r = await renderPage(pagePath, path.join(dir, 'out.mp4'), { fps: 30, workers: 1, stallMs: 60000, stallFloorMs: 1500 });
    assert.equal(r.frames, 63);
    assert.deepEqual(r.restarted, []);
  } finally { slow.close(); fs.rmSync(dir, { recursive: true, force: true }); }
});

test('a font first shown mid-film whose file never arrives fails at the font wait within its 10 s limit', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-stall-'));
  const hang = http.createServer((req, res) => { res.writeHead(200, { 'Access-Control-Allow-Origin': '*', 'Content-Type': 'font/woff2' }); });
  await new Promise((r) => hang.listen(0, '127.0.0.1', r));
  try {
    const pagePath = path.join(dir, 'page.html');
    fs.writeFileSync(pagePath, `<!doctype html><html><head><meta charset="utf-8"><meta name="duration" content="0.2">
<style>@font-face{font-family:Never;src:url(http://127.0.0.1:${hang.address().port}/never.woff2)}body{margin:0;background:#123;color:#fff}p{display:none;font:80px Never}</style>
</head><body><p>Hi</p><script>window.seek = (t) => { document.querySelector('p').style.display = t > 0.1 ? 'block' : 'none'; };</script></body></html>`);
    const started = Date.now();
    await assert.rejects(renderPage(pagePath, path.join(dir, 'out.mp4'), { fps: 30, workers: 1 }), /font still loading after 10000 ms: Never/);
    assert.ok(Date.now() - started < 30000);
  } finally { hang.closeAllConnections(); hang.close(); fs.rmSync(dir, { recursive: true, force: true }); }
});
