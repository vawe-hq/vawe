// studio/page-server.mjs: the live AE-style Visual Monitor and human editor for a page film.
//   vawe dev films/<name>/page.html --studio [--port 8799] [--watch]
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { openFile } from '../harness/lib/open-file.mjs';
import { serveRepo, REPO_ROOT, insideRoot } from '../harness/lib/render-harness.mjs';
import { resolveLength } from '../harness/media/page-duration.mjs';
import { readLiveState } from '../harness/lib/live-preview.mjs';
import { writeStudioState, clearStudioState } from '../harness/lib/studio-daemon.mjs';
import { filmKeyOf } from '../harness/lib/runlog.mjs';
import { installPageClock } from '../core/engine/page-clock.js';
import { installPageFrame, installPageReady, awaitReady } from '../core/engine/page-seek.js';
import { ASPECTS, aspectDims } from '../core/layout/aspects.js';
import { PAGE_EASE_VARS } from '../core/motion/presets.js';
import { dataScript } from '../harness/lib/page-params.mjs';
import { parsePage } from './page-source.mjs';
import { createEditor } from './save-edits.mjs';
import { chatRoutes } from './chat.mjs';
import { buildMonitorState } from './monitor-data.mjs';

const args = process.argv.slice(2);
const WATCH = args.includes('--watch');
const pageArg = process.env.PAGE || args.find((a) => !a.startsWith('--'));
const FALLBACK_PAGE = path.join(REPO_ROOT, 'films/examples/colour-sting/page.html');
const WORK_ROOT = process.env.VAWE_WORK ? path.resolve(process.env.VAWE_WORK) : REPO_ROOT;

function newestIn(dir, skip = new Set()) {
  let best = null, bestMs = 0;
  try {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      if (!e.isDirectory() || skip.has(e.name)) continue;
      const p = path.join(dir, e.name, 'page.html');
      try {
        const ms = fs.statSync(p).mtimeMs;
        if (ms > bestMs) { bestMs = ms; best = p; }
      } catch { /* no page.html in this folder */ }
    }
  } catch { /* directory missing */ }
  return best;
}

function newestFilmPage(root) {
  const filmsDir = path.join(root, 'films');
  return newestIn(filmsDir, new Set(['examples'])) ?? newestIn(path.join(filmsDir, 'examples'));
}

function resolveInitialPage() {
  if (pageArg && fs.existsSync(pageArg)) return path.resolve(pageArg);
  if (WATCH) return newestFilmPage(WORK_ROOT) ?? (fs.existsSync(FALLBACK_PAGE) ? FALLBACK_PAGE : null);
  return null;
}

let pageFile = resolveInitialPage();
if (!pageFile) { console.error('usage: vawe dev films/<name>/page.html --studio [--port 8799]'); process.exit(2); }
const relOf = (file) => path.relative(WORK_ROOT, file).split(path.sep).join('/');
if (relOf(pageFile).startsWith('..')) { console.error('the page must sit inside the repo'); process.exit(2); }

const PORT = Number(process.env.PORT) || 8799;
const UI = path.join(REPO_ROOT, 'studio/ui');
const ASSETS = new Set([
  'page-studio.html', 'studio.css', 'page-studio.css', 'page-studio.js',
  'page-model.js', 'page-edit.js', 'page-eases.js', 'dom.js', 'page-ease-menu.js',
  'page-overlays.js', 'page-monitor.js',
]);
const DOWNLOAD_TYPES = {
  '.mp4': 'video/mp4',
  '.mov': 'video/quicktime',
  '.zip': 'application/zip',
  '.html': 'text/html; charset=utf-8',
  '.png': 'image/png',
};

let editor = createEditor(pageFile);
let lastWatchCheck = 0;

const chat = chatRoutes({
  cwd: WORK_ROOT,
  tools: () => `Read,Glob,Grep,Edit(${relOf(pageFile)})`,
  context: () => [
    `You are editing one page film: ${relOf(pageFile)}. Change only that file.`,
    'A film is one HTML page. Tunable numbers are literals in the page: [[frame, value], ...] tables, @keyframes stops,',
    'element.animate keyframes and :root custom properties. Change those literals in place and keep the page\'s own structure and style.',
    'The studio reloads the page when the file changes. Do not render. Reply in one or two short sentences.',
  ].join(' '),
});

function switchToPage(target) {
  const abs = path.resolve(WORK_ROOT, target);
  if (!fs.existsSync(abs) || abs === pageFile) return false;
  if (relOf(abs).startsWith('..')) return false;
  pageFile = abs;
  editor = createEditor(pageFile);
  chat.reset();
  return true;
}

function syncWatchedPage(force = false) {
  if (!WATCH) return;
  const now = Date.now();
  if (!force && now - lastWatchCheck < 2000) return;
  lastWatchCheck = now;
  const latest = newestFilmPage(WORK_ROOT);
  if (latest) switchToPage(latest);
}

const send = (res, code, type, body) => { res.writeHead(code, { 'Content-Type': type, 'Cache-Control': 'no-store' }); res.end(body); };
const sendJson = (res, code, body) => send(res, code, 'application/json', JSON.stringify(body));
const readBody = (req, cb) => {
  let raw = '';
  req.on('data', (c) => { raw += c; if (raw.length > 1e6) req.destroy(); });
  req.on('end', () => { try { cb(JSON.parse(raw || '{}')); } catch (e) { cb(null, e); } });
};

const mtime = (p) => { try { const s = fs.statSync(p); return `${s.mtimeMs}:${s.size}`; } catch { return '0'; } };
const revOf = () => mtime(pageFile);

const pageModel = async () => {
  syncWatchedPage();
  const model = parsePage(fs.readFileSync(pageFile, 'utf8'));
  const length = await resolveLength(pageFile);
  if (length.auto) model.meta.duration = String(length.seconds);
  return { path: relOf(pageFile), rev: revOf(), undo: editor.depth(), aspect: model.meta.aspect || '16:9', aspects: ASPECTS, model };
};

async function framedPage(aspect) {
  syncWatchedPage();
  const length = await resolveLength(pageFile, { aspect });
  const [width, height] = aspectDims(aspect);
  const boot = `<script>${dataScript()}(${installPageClock})();(${installPageFrame})(${JSON.stringify({ aspect, width, height, eases: PAGE_EASE_VARS, duration: length.auto ? length.seconds : undefined }).replace(/</g, '\\u003c')});(${installPageReady})();window.__pageReady = ${awaitReady};</script>`;
  const html = fs.readFileSync(pageFile, 'utf8');
  const at = html.match(/<head[^>]*>/i) || html.match(/<html[^>]*>/i) || html.match(/<!doctype[^>]*>/i);
  if (!at) return boot + html;
  const i = at.index + at[0].length;
  return html.slice(0, i) + boot + html.slice(i);
}

// ---- actions: the same vawe verbs an agent runs ------------------------------------------------------
const ACTIONS = {
  draft: (aspect) => ({ bin: 'bin/vawe', args: ['dev', relOf(pageFile), ...(aspect ? ['--aspect', aspect] : [])] }),
  final: () => ({ bin: 'bin/vawe', args: ['ship', relOf(pageFile), '--wait'] }),
  prores: () => ({ bin: 'bin/vawe', args: ['ship', relOf(pageFile), '--master', 'prores', '--wait'] }),
  critique: () => ({ bin: 'bin/vawe', args: ['critique', relOf(pageFile)] }),
  storyboard: () => ({ bin: 'bin/vawe', args: ['frame', relOf(pageFile), '--board'] }),
  aeLight: () => ({ bin: 'bin/vawe-dev', args: ['template', relOf(pageFile), '--light'] }),
  aeFull: () => ({ bin: 'bin/vawe-dev', args: ['template', relOf(pageFile)] }),
};
let job = null;
function startJob(kind, aspect) {
  syncWatchedPage();
  const spec = ACTIONS[kind](aspect);
  const child = spawn(process.execPath, [path.join(REPO_ROOT, spec.bin), ...spec.args], { cwd: WORK_ROOT });
  job = { kind, cmd: `${path.basename(spec.bin)} ${spec.args.join(' ')}`, lines: [], code: null, child };
  const take = (chunk) => { job.lines.push(...String(chunk).split('\n').filter(Boolean)); job.lines = job.lines.slice(-200); };
  child.stdout.on('data', take);
  child.stderr.on('data', take);
  child.on('error', (e) => { job.lines.push(e.message); job.code = -1; });
  child.on('close', (code) => { job.code = code; });
}
const jobView = () => (job ? { kind: job.kind, cmd: job.cmd, lines: job.lines, code: job.code, running: job.code === null } : null);

// ---- live SSE watcher -------------------------------------------------------------------------------
const sseClients = new Set();
function monitorSigs() {
  syncWatchedPage();
  const film = filmKeyOf(pageFile);
  const brief = path.join(path.dirname(pageFile), 'brief.md');
  const live = path.join(WORK_ROOT, 'out', `${film}.live.json`);
  const runs = path.join(WORK_ROOT, 'out', `${film}.runs.jsonl`);
  return {
    page: [relOf(pageFile), mtime(pageFile), mtime(brief), mtime(runs)].join('|'),
    live: mtime(live),
  };
}
let lastSigs = monitorSigs();

setInterval(() => {
  if (!sseClients.size) return;
  const cur = monitorSigs();
  const pageChanged = cur.page !== lastSigs.page;
  const liveChanged = cur.live !== lastSigs.live;
  if (!pageChanged && !liveChanged) return;
  lastSigs = cur;
  const ev = pageChanged ? 'page' : 'live';
  const payload = `event: ${ev}\ndata: ${JSON.stringify({ rev: revOf(), page: relOf(pageFile) })}\n\n`;
  for (const res of sseClients) {
    try { res.write(payload); } catch { sseClients.delete(res); }
  }
}, 300).unref();

function safeOutFile(candidate) {
  try {
    const realOut = fs.realpathSync(path.join(WORK_ROOT, 'out'));
    const realFile = fs.realpathSync(path.resolve(WORK_ROOT, candidate));
    if (!insideRoot(realOut, realFile) || !fs.statSync(realFile).isFile()) return null;
    return realFile;
  } catch { return null; }
}

function serveLiveFrame(res) {
  syncWatchedPage();
  const live = readLiveState(filmKeyOf(pageFile), WORK_ROOT);
  const realFile = live?.latestFrame ? safeOutFile(live.latestFrame) : null;
  if (!realFile || !/\.(png|jpe?g)$/i.test(realFile)) {
    res.writeHead(204, { 'Cache-Control': 'no-store' });
    res.end();
    return;
  }
  const type = realFile.toLowerCase().endsWith('.png') ? 'image/png' : 'image/jpeg';
  fs.promises.readFile(realFile).then(
    (buf) => send(res, 200, type, buf),
    () => { res.writeHead(204, { 'Cache-Control': 'no-store' }); res.end(); },
  );
}

function serveDownload(res, rel) {
  if (!rel || typeof rel !== 'string') return send(res, 400, 'text/plain', 'missing file parameter');
  const realFile = safeOutFile(rel);
  if (!realFile) return send(res, 404, 'text/plain', 'export file not found');
  const ext = path.extname(realFile).toLowerCase();
  const type = DOWNLOAD_TYPES[ext];
  if (!type) return send(res, 403, 'text/plain', 'file type not downloadable');
  const name = path.basename(realFile).replace(/[^\w.-]/g, '_');
  res.writeHead(200, { 'Content-Type': type, 'Content-Disposition': `attachment; filename="${name}"`, 'Cache-Control': 'no-store' });
  fs.createReadStream(realFile).pipe(res);
}

function handleSse(req, res) {
  res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store', Connection: 'keep-alive' });
  res.write(`event: ready\ndata: ${JSON.stringify({ rev: revOf(), page: relOf(pageFile) })}\n\n`);
  sseClients.add(res);
  const drop = () => sseClients.delete(res);
  req.on('close', drop);
  res.on('close', drop);
  res.on('error', drop);
}

function handleEditApi(req, res, url) {
  if (req.method === 'POST' && url === '/api/edit') {
    readBody(req, async (body, err) => {
      if (!body || !Array.isArray(body.edits)) return sendJson(res, 400, { ok: false, error: err ? String(err.message) : 'no edits' });
      if (body.path && body.path !== relOf(pageFile)) return sendJson(res, 409, { ok: false, error: 'active page changed, reload first' });
      try { sendJson(res, 200, { ok: true, ...await editor.save(body.edits, pageModel) }); } catch (e) { sendJson(res, 409, { ok: false, error: String(e.message) }); }
    });
    return true;
  }
  if (req.method === 'POST' && url === '/api/undo') {
    editor.undo().then(pageModel).then((m) => sendJson(res, 200, { ok: true, ...m }), (e) => sendJson(res, 200, { ok: false, error: String(e.message) }));
    return true;
  }
  return false;
}

function handleApi(req, res, url, q) {
  if (url === '/api/health') { sendJson(res, 200, { ok: true, pid: process.pid, port: PORT, page: relOf(pageFile), watch: WATCH }); return true; }
  if (url === '/api/monitor') { syncWatchedPage(); sendJson(res, 200, buildMonitorState({ pageFile, root: WORK_ROOT })); return true; }
  if (url === '/api/live-frame') { serveLiveFrame(res); return true; }
  if (url === '/api/download') { serveDownload(res, q.get('file')); return true; }
  if (url === '/api/events') { handleSse(req, res); return true; }
  if (url === '/api/page') { pageModel().then((m) => sendJson(res, 200, m), (e) => sendJson(res, 500, { error: String(e.message) })); return true; }
  if (req.method === 'POST' && url === '/api/switch') {
    readBody(req, (body) => {
      const ok = body?.page ? switchToPage(String(body.page)) : false;
      sendJson(res, ok ? 200 : 404, { ok, page: relOf(pageFile) });
    });
    return true;
  }
  if (handleEditApi(req, res, url)) return true;
  if (url === '/api/job') {
    if (req.method === 'POST') {
      readBody(req, (body) => {
        if (job?.code === null) return sendJson(res, 409, { ok: false, error: 'a job is already running', job: jobView() });
        if (!ACTIONS[body?.kind]) return sendJson(res, 400, { ok: false, error: 'unknown action' });
        startJob(body.kind, body.aspect);
        sendJson(res, 200, { ok: true, job: jobView() });
      });
      return true;
    }
    sendJson(res, 200, { job: jobView() });
    return true;
  }
  return false;
}

const routes = (req, res) => {
  const [url, query] = req.url.split('?');
  const q = new URLSearchParams(query || '');
  if (url === '/' || url === '/studio') {
    syncWatchedPage();
    send(res, 200, 'text/html', fs.readFileSync(path.join(UI, 'page-studio.html'), 'utf8').replaceAll('{{TITLE}}', relOf(pageFile)));
    return true;
  }
  if (url.startsWith('/studio/ui/') && ASSETS.has(url.slice('/studio/ui/'.length))) {
    const name = url.slice('/studio/ui/'.length);
    send(res, 200, name.endsWith('.css') ? 'text/css' : name.endsWith('.html') ? 'text/html' : 'text/javascript', fs.readFileSync(path.join(UI, name)));
    return true;
  }
  if (q.has('aspect') && url.endsWith('.html')) {
    syncWatchedPage();
    if (url === '/' + relOf(pageFile)) {
      if (!/^\d+:\d+$/.test(q.get('aspect'))) { send(res, 400, 'text/plain', 'aspect must be W:H'); return true; }
      framedPage(q.get('aspect')).then((html) => send(res, 200, 'text/html', html), (e) => send(res, 500, 'text/plain', String(e.message)));
      return true;
    }
  }
  if (handleApi(req, res, url, q)) return true;
  return chat(req, res, url);
};

const { server } = await serveRepo({ port: PORT, route: routes }).catch((e) => {
  console.error(e.code === 'EADDRINUSE' ? `port ${PORT} is busy, set a free one: vawe dev ${relOf(pageFile)} --studio --port 8800` : e.message);
  process.exit(1);
});
server.on('error', (e) => { console.error(e.message); process.exit(1); });

const url = `http://127.0.0.1:${PORT}/studio`;
writeStudioState(WORK_ROOT, { pid: process.pid, port: PORT, url, page: relOf(pageFile), watch: WATCH, startedAt: Date.now() });
const shutdown = (exit) => {
  clearStudioState(WORK_ROOT, process.pid);
  try { job?.child?.kill?.(); } catch { /* already gone */ }
  try { chat.stop?.(); } catch { /* already gone */ }
  if (exit) process.exit(0);
};
for (const sig of ['SIGINT', 'SIGTERM', 'exit']) process.on(sig, () => shutdown(sig !== 'exit'));

console.log(`\n  vawe studio (${WATCH ? 'watch' : 'page'}): ${relOf(pageFile)}\n    open  ${url}\n    Ctrl-C to stop.\n`);
if (!process.env.NOOPEN) openFile(url);
