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
import { PROVIDER_IDS, detectProviders, runProviderPrompt, saveSnapshot, restoreLatestSnapshot } from './ai-providers.mjs';
import { ENGINES, engineAvailable } from '../harness/cli/engine.mjs';
import { checkInstall } from '../harness/lib/install-check.mjs';
import { freshChecks } from '../harness/lib/tool-probe.mjs';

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
let activeProvider = detectProviders().active;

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
  invalidateFilmsCache();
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
const readBody = (req, cb, maxBytes = 1e6) => {
  let raw = '';
  req.on('data', (c) => { raw += c; if (raw.length > maxBytes) req.destroy(); });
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

function scanFilmsIn(dir, example) {
  const items = [];
  try {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      if (!e.isDirectory() || (!example && e.name === 'examples')) continue;
      const p = path.join(dir, e.name, 'page.html');
      if (fs.existsSync(p)) items.push({ name: e.name, page: relOf(p), example });
    }
  } catch { /* directory missing */ }
  return items.sort((a, b) => a.name.localeCompare(b.name));
}

const FILMS_TTL_MS = 10000;
let filmsCache = null;
function invalidateFilmsCache() { filmsCache = null; }

function listFilms() {
  const now = Date.now();
  const current = relOf(pageFile);
  if (filmsCache && filmsCache.current === current && now - filmsCache.at < FILMS_TTL_MS) {
    return filmsCache.value;
  }
  const filmsDir = path.join(WORK_ROOT, 'films');
  const value = {
    current,
    films: [...scanFilmsIn(filmsDir, false), ...scanFilmsIn(path.join(filmsDir, 'examples'), true)],
  };
  filmsCache = { at: now, current, value };
  return value;
}

const ENGINE_TTL_MS = 30000;
let engineCache = null;
function cachedEngineAvailable() {
  const now = Date.now();
  if (engineCache && now - engineCache.at < ENGINE_TTL_MS) return engineCache.value;
  const value = engineAvailable();
  engineCache = { at: now, value };
  return value;
}

const engineInfo = () => {
  const info = cachedEngineAvailable();
  return { ...info, defaultEngine: info.available ? 'auto' : 'chrome' };
};

let doctorCache = null;
const doctorInfo = () => {
  const now = Date.now();
  if (doctorCache && now - doctorCache.at < ENGINE_TTL_MS) return doctorCache.value;
  const value = {
    ...checkInstall({ root: WORK_ROOT, engine: REPO_ROOT }),
    checks: freshChecks(REPO_ROOT, now),
    engine: cachedEngineAvailable(),
  };
  doctorCache = { at: now, value };
  return value;
};

const resolveEngine = (requested) => (requested && ENGINES.includes(requested) ? requested : cachedEngineAvailable().available ? 'auto' : 'chrome');

// ---- actions: the same vawe verbs an agent runs ------------------------------------------------------
const ACTIONS = {
  draft: (aspect, engine) => ({ bin: 'bin/vawe', args: ['dev', relOf(pageFile), ...(aspect ? ['--aspect', aspect] : []), '--engine', resolveEngine(engine)] }),
  final: (_aspect, engine) => ({ bin: 'bin/vawe', args: ['ship', relOf(pageFile), '--engine', resolveEngine(engine), '--wait'] }),
  prores: () => ({ bin: 'bin/vawe', args: ['ship', relOf(pageFile), '--master', 'prores', '--wait'] }),
  critique: () => ({ bin: 'bin/vawe', args: ['critique', relOf(pageFile)] }),
  storyboard: () => ({ bin: 'bin/vawe', args: ['frame', relOf(pageFile), '--board'] }),
  aeLight: () => ({ bin: 'bin/vawe-dev', args: ['template', relOf(pageFile), '--light'] }),
  aeFull: () => ({ bin: 'bin/vawe-dev', args: ['template', relOf(pageFile)] }),
};
let job = null;
function startJob(kind, aspect, engine) {
  syncWatchedPage();
  const spec = ACTIONS[kind](aspect, engine);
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
let pendingBroadcast = null;
let pendingPageChanged = false;

function flushSseBroadcast() {
  pendingBroadcast = null;
  if (!sseClients.size) { pendingPageChanged = false; return; }
  const ev = pendingPageChanged ? 'page' : 'live';
  pendingPageChanged = false;
  if (ev === 'page') {
    invalidateFilmsCache();
    invalidateAssetsCache(path.dirname(pageFile));
  }
  const payload = `event: ${ev}\ndata: ${JSON.stringify({ rev: revOf(), page: relOf(pageFile) })}\n\n`;
  for (const res of sseClients) {
    try { res.write(payload); } catch { sseClients.delete(res); }
  }
}

setInterval(() => {
  if (!sseClients.size) return;
  const cur = monitorSigs();
  const pageChanged = cur.page !== lastSigs.page;
  const liveChanged = cur.live !== lastSigs.live;
  if (!pageChanged && !liveChanged) return;
  lastSigs = cur;
  if (pageChanged) pendingPageChanged = true;
  clearTimeout(pendingBroadcast);
  pendingBroadcast = setTimeout(flushSseBroadcast, 80);
  pendingBroadcast.unref?.();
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

function streamFile(res, filePath, opts) {
  const stream = fs.createReadStream(filePath, opts);
  const cleanup = () => {
    if (!stream.destroyed) stream.destroy();
  };
  res.on('close', cleanup);
  stream.on('error', () => {
    cleanup();
    if (!res.headersSent) res.writeHead(500, { 'Content-Type': 'text/plain' });
    if (!res.writableEnded) res.end();
  });
  stream.pipe(res);
}

let previewJob = null;

const PREVIEW_STAGES = [
  { name: 'small', file: (film) => `out/${film}-preview.mp4`, flag: '--small' },
  { name: 'sharp', file: (film) => `out/${film}-preview-hq.mp4`, flag: '--sharp' },
];

function previewPathFor(film) {
  const [small, sharp] = PREVIEW_STAGES.map((st) => safeOutFile(st.file(film)));
  if (previewIsFresh(sharp)) return sharp;
  return small || sharp || safeOutFile(`out/${film}-draft.mp4`);
}

function previewIsFresh(realFile) {
  if (!realFile) return false;
  try {
    return fs.statSync(realFile).mtimeMs >= fs.statSync(pageFile).mtimeMs - 500;
  } catch { return false; }
}

function previewStatus() {
  syncWatchedPage();
  const film = filmKeyOf(pageFile);
  const realFile = previewPathFor(film);
  const sharpFile = safeOutFile(PREVIEW_STAGES[1].file(film));
  const fresh = previewIsFresh(realFile);
  const job = previewJob?.film === film ? previewJob : null;
  const rendering = Boolean(job && job.code === null);
  const mtime = realFile ? Math.round(fs.statSync(realFile).mtimeMs) : 0;
  return {
    film,
    ready: Boolean(realFile && (fresh || !rendering)),
    fresh,
    sharp: previewIsFresh(sharpFile),
    stage: rendering ? job.stage : null,
    rendering,
    rev: mtime,
    error: job?.error ?? null,
  };
}

function previewArgs(film, stage, aspect) {
  const args = [path.join(REPO_ROOT, 'bin/vawe'), 'dev', relOf(pageFile), '--engine', 'native', '--no-judge', stage.flag, '--out', stage.file(film)];
  if (aspect && /^\d+:\d+$/.test(aspect)) args.push('--aspect', aspect);
  return args;
}

function refusalOf(out) {
  const lines = out.trim().split('\n');
  const hit = lines.filter((l) => /^(error|fix):/.test(l)).slice(0, 2);
  return (hit.length ? hit : lines.slice(-2)).join(' ');
}

function runPreviewStage(entry, index, aspect) {
  const stage = PREVIEW_STAGES[index];
  entry.stage = stage.name;
  const child = spawn(process.execPath, previewArgs(entry.film, stage, aspect), {
    cwd: WORK_ROOT,
    env: { ...process.env, VAWE_WORK: WORK_ROOT, VAWE_ENGINE: REPO_ROOT },
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  entry.child = child;
  entry.out = '';
  const keep = (chunk) => { entry.out = (entry.out + chunk.toString()).slice(-2000); };
  child.stdout.on('data', keep);
  child.stderr.on('data', keep);
  child.on('exit', (code, signal) => {
    if (entry.cancelled) return;
    if (code === 0 && index + 1 < PREVIEW_STAGES.length) { runPreviewStage(entry, index + 1, aspect); return; }
    entry.code = code ?? (signal ? 1 : 0);
    if (entry.code !== 0) entry.error = refusalOf(entry.out) || `exit ${entry.code}`;
  });
}

function startPreviewRender(aspect) {
  syncWatchedPage();
  const film = filmKeyOf(pageFile);
  if (previewIsFresh(safeOutFile(PREVIEW_STAGES[1].file(film)))) return previewStatus();
  if (previewJob && previewJob.film === film && previewJob.code === null) return previewStatus();
  if (previewJob) previewJob.cancelled = true;
  try { previewJob?.child?.kill?.('SIGTERM'); } catch { /* already gone */ }
  const entry = { film, child: null, stage: null, cancelled: false, code: null, error: null, out: '' };
  previewJob = entry;
  runPreviewStage(entry, previewIsFresh(safeOutFile(PREVIEW_STAGES[0].file(film))) ? 1 : 0, aspect);
  return previewStatus();
}

function servePreviewMp4(req, res) {
  syncWatchedPage();
  const realFile = previewPathFor(filmKeyOf(pageFile));
  if (!realFile) return send(res, 404, 'text/plain', 'preview mp4 not found');
  const total = fs.statSync(realFile).size;
  const base = { 'Content-Type': 'video/mp4', 'Accept-Ranges': 'bytes', 'Cache-Control': 'no-store' };
  if (req.method === 'HEAD') {
    res.writeHead(200, { ...base, 'Content-Length': total });
    res.end();
    return;
  }
  const range = req.headers.range;
  if (!range) {
    res.writeHead(200, { ...base, 'Content-Length': total });
    streamFile(res, realFile);
    return;
  }
  const m = /^bytes=(\d*)-(\d*)$/.exec(String(range).trim());
  if (!m) { res.writeHead(416, { 'Content-Range': `bytes */${total}` }); res.end(); return; }
  const start = !m[1] && m[2] ? Math.max(0, total - Number(m[2])) : (m[1] ? Number(m[1]) : 0);
  const end = Math.min(m[2] && m[1] ? Number(m[2]) : total - 1, total - 1);
  if (start < 0 || start > end || start >= total) {
    res.writeHead(416, { 'Content-Range': `bytes */${total}` });
    res.end();
    return;
  }
  res.writeHead(206, { ...base, 'Content-Range': `bytes ${start}-${end}/${total}`, 'Content-Length': end - start + 1 });
  streamFile(res, realFile, { start, end });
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
  streamFile(res, realFile);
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

const ASSET_KINDS = {
  '.png': 'image', '.jpg': 'image', '.jpeg': 'image', '.webp': 'image', '.gif': 'image',
  '.svg': 'svg',
  '.wav': 'audio', '.mp3': 'audio', '.m4a': 'audio', '.ogg': 'audio',
};
const EASE_TARGET_RE = /^[a-zA-Z0-9_-]+$/;
const BEZIER_STR_RE = /^cubic-bezier\([^)<>{};]+\)$/;

function scanAssetDir(dir, filmDir, out, seen, depth = 0) {
  if (depth > 4 || !fs.existsSync(dir)) return;
  let entries;
  try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
  for (const entry of entries) {
    if (entry.name.startsWith('.')) continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      scanAssetDir(full, filmDir, out, seen, depth + 1);
      continue;
    }
    const kind = ASSET_KINDS[path.extname(entry.name).toLowerCase()];
    if (!kind || seen.has(full)) continue;
    seen.add(full);
    try {
      const size = fs.statSync(full).size;
      const relPath = path.relative(filmDir, full).split(path.sep).join('/');
      const url = `/${encodeURI(path.relative(WORK_ROOT, full).split(path.sep).join('/'))}`;
      out.push({ name: entry.name, kind, relPath, url, size });
    } catch { /* unreadable file */ }
  }
}

const ASSETS_TTL_MS = 5000;
const assetsCache = new Map();

function invalidateAssetsCache(filmDir) {
  if (filmDir) assetsCache.delete(filmDir);
  else assetsCache.clear();
}

function listAssets() {
  const filmDir = path.dirname(pageFile);
  const now = Date.now();
  const hit = assetsCache.get(filmDir);
  if (hit && now - hit.at < ASSETS_TTL_MS) return hit.value;
  const out = [];
  const seen = new Set();
  scanAssetDir(path.join(filmDir, 'assets'), filmDir, out, seen);
  const siblingAssets = path.join(path.dirname(filmDir), 'assets');
  if (siblingAssets !== path.join(filmDir, 'assets')) scanAssetDir(siblingAssets, filmDir, out, seen);
  const value = { assets: out.sort((a, b) => a.relPath.localeCompare(b.relPath)) };
  assetsCache.set(filmDir, { at: now, value });
  return value;
}

function parseBezier(raw) {
  if (Array.isArray(raw) && raw.length === 4) {
    const nums = raw.map(Number);
    if (nums.every(Number.isFinite)) return `cubic-bezier(${nums.join(', ')})`;
    return null;
  }
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    if (BEZIER_STR_RE.test(trimmed)) return trimmed;
  }
  return null;
}

function applyEasingToHtml(html, target, bezier) {
  const varRe = new RegExp(`(--ease-${target}\\s*:\\s*)([^;}\\n]+)`, 'g');
  if (varRe.test(html)) return html.replace(varRe, `$1${bezier}`);
  if (/:root\s*\{/.test(html)) return html.replace(/:root\s*\{/, `$& --ease-${target}: ${bezier}; `);
  if (/<\/style>/i.test(html)) return html.replace(/<\/style>/i, `:root { --ease-${target}: ${bezier}; }\n</style>`);
  return `${html}\n<style>:root { --ease-${target}: ${bezier}; }</style>\n`;
}

function buildAiPromptContext(pageRel, body) {
  const context = [
    `You are editing one Vawe page film: ${pageRel}. Change only that file.`,
    'Tunable numbers are literals in the page: CSS @keyframes stops, :root custom properties, element.animate keyframes, and [[frame, value]] tables.',
    'Keep time deterministic as a pure function of seek time. Do not render. Reply in one or two concise sentences.',
  ].join(' ');
  const meta = [];
  if (body.timestamp !== undefined && body.timestamp !== null && body.timestamp !== '') {
    meta.push(`@${String(body.timestamp).replace(/^@/, '')}`);
  }
  if (body.clip) meta.push(`clip:${String(body.clip)}`);
  if (Array.isArray(body.assets) && body.assets.length) {
    const names = body.assets.map((a) => (typeof a === 'string' ? a : a?.relPath || a?.name || '')).filter(Boolean);
    if (names.length) meta.push(`assets:[${names.join(', ')}]`);
  }
  const prefix = meta.length ? `[${meta.join(' ')}] ` : '';
  return { context, prompt: `${prefix}${String(body.prompt || '').trim()}` };
}

function handleAiApi(req, res, url) {
  if (req.method === 'GET' && url === '/api/ai/providers') {
    const info = detectProviders();
    const active = PROVIDER_IDS.includes(activeProvider) ? activeProvider : info.active;
    sendJson(res, 200, { ...info, active });
    return true;
  }
  if (req.method === 'POST' && url === '/api/ai/select') {
    readBody(req, (body, err) => {
      if (err || !body) return sendJson(res, 400, { ok: false, error: 'invalid JSON body' });
      const provider = String(body.provider || '').trim();
      if (!PROVIDER_IDS.includes(provider)) return sendJson(res, 400, { ok: false, error: 'unknown provider' });
      activeProvider = provider;
      return sendJson(res, 200, { ok: true, active: activeProvider });
    });
    return true;
  }
  if (req.method === 'POST' && url === '/api/ai/prompt') {
    readBody(req, async (body, err) => {
      if (err || !body) return sendJson(res, 400, { ok: false, error: 'invalid JSON body' });
      if (!String(body.prompt || '').trim()) return sendJson(res, 400, { ok: false, error: 'empty prompt' });
      syncWatchedPage();
      const snap = saveSnapshot(pageFile);
      const { context, prompt } = buildAiPromptContext(relOf(pageFile), body);
      const result = await runProviderPrompt({ provider: activeProvider, prompt, context, cwd: WORK_ROOT });
      return sendJson(res, result.ok ? 200 : 500, {
        ok: result.ok,
        provider: result.provider,
        reply: result.reply,
        snapshotId: snap?.id || null,
        error: result.error || null,
      });
    });
    return true;
  }
  return false;
}

function handleAssetApi(req, res, url) {
  if (req.method === 'GET' && url === '/api/assets') {
    syncWatchedPage();
    sendJson(res, 200, listAssets());
    return true;
  }
  if (req.method === 'POST' && url === '/api/assets/upload') {
    readBody(req, (body, err) => {
      if (err || !body) return sendJson(res, 400, { ok: false, error: 'invalid JSON body' });
      const safeName = path.basename(String(body.name || '')).replace(/[^a-zA-Z0-9._-]/g, '_').replace(/^\.+/, '');
      if (!safeName) return sendJson(res, 400, { ok: false, error: 'invalid asset name' });
      if (typeof body.dataBase64 !== 'string') return sendJson(res, 400, { ok: false, error: 'missing dataBase64' });
      syncWatchedPage();
      const rawB64 = body.dataBase64.replace(/^data:[^;]+;base64,/, '');
      const buf = Buffer.from(rawB64, 'base64');
      const assetsDir = path.join(path.dirname(pageFile), 'assets');
      fs.mkdirSync(assetsDir, { recursive: true });
      fs.writeFileSync(path.join(assetsDir, safeName), buf);
      invalidateAssetsCache(path.dirname(pageFile));
      const kind = ASSET_KINDS[path.extname(safeName).toLowerCase()] || 'other';
      return sendJson(res, 200, { ok: true, asset: { name: safeName, kind, relPath: `assets/${safeName}`, size: buf.length } });
    }, 10 * 1024 * 1024);
    return true;
  }
  return false;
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
  if (req.method === 'POST' && url === '/api/easing') {
    readBody(req, (body, err) => {
      if (err || !body) return sendJson(res, 400, { ok: false, error: 'invalid JSON body' });
      const target = String(body.target || '').trim();
      if (!EASE_TARGET_RE.test(target)) return sendJson(res, 400, { ok: false, error: 'invalid easing target' });
      const bezier = parseBezier(body.bezier);
      if (!bezier) return sendJson(res, 400, { ok: false, error: 'invalid bezier value' });
      syncWatchedPage();
      saveSnapshot(pageFile);
      const updated = applyEasingToHtml(fs.readFileSync(pageFile, 'utf8'), target, bezier);
      fs.writeFileSync(pageFile, updated);
      return sendJson(res, 200, { ok: true, bezier });
    });
    return true;
  }
  if (req.method === 'POST' && url === '/api/undo') {
    syncWatchedPage();
    const snap = restoreLatestSnapshot(pageFile);
    if (snap.ok) {
      pageModel().then(
        (m) => sendJson(res, 200, { ok: true, restored: snap.restored, ...m }),
        () => sendJson(res, 200, { ok: true, restored: snap.restored }),
      );
      return true;
    }
    if (editor.depth() > 0) {
      editor.undo().then(pageModel).then(
        (m) => sendJson(res, 200, { ok: true, restored: 'editor', ...m }),
        (e) => sendJson(res, 200, { ok: false, restored: null, error: String(e.message) }),
      );
      return true;
    }
    sendJson(res, 200, { ok: false, restored: null, error: snap.error || 'nothing to undo' });
    return true;
  }
  return false;
}

const FILM_NAME_RE = /^[a-z0-9][a-z0-9-]*$/;

function runNewFilm(name, request, aspect, res) {
  const cliArgs = ['new', name, '--request', String(request || name), '--defaults', ...(aspect ? ['--aspect', String(aspect)] : [])];
  const child = spawn(process.execPath, [path.join(REPO_ROOT, 'bin/vawe'), ...cliArgs], { cwd: WORK_ROOT });
  let errOut = '';
  let out = '';
  child.stdout.on('data', (c) => { out += c; });
  child.stderr.on('data', (c) => { errOut += c; });
  child.on('error', (e) => sendJson(res, 500, { ok: false, error: e.message }));
  child.on('close', (code) => {
    if (code !== 0) {
      const msg = (errOut || out).trim().split('\n').filter(Boolean).slice(-3).join(' ');
      return sendJson(res, 400, { ok: false, error: msg || `vawe new exited ${code}` });
    }
    invalidateFilmsCache();
    const target = path.join('films', name, 'page.html');
    if (!switchToPage(target)) return sendJson(res, 500, { ok: false, error: 'created film page not found' });
    return sendJson(res, 200, { ok: true, page: relOf(pageFile) });
  });
}

function handleFilmApi(req, res, url) {
  if (url === '/api/films') { sendJson(res, 200, listFilms()); return true; }
  if (req.method === 'POST' && url === '/api/new-film') {
    readBody(req, (body, err) => {
      if (err || !body) return sendJson(res, 400, { ok: false, error: 'invalid JSON body' });
      const name = String(body.name || '').trim();
      if (!FILM_NAME_RE.test(name)) return sendJson(res, 400, { ok: false, error: 'name must match ^[a-z0-9][a-z0-9-]*$' });
      const aspect = body.aspect ? String(body.aspect).trim() : '';
      if (aspect && !/^\d+:\d+$/.test(aspect)) return sendJson(res, 400, { ok: false, error: 'aspect must be W:H' });
      return runNewFilm(name, body.request, aspect, res);
    });
    return true;
  }
  if (req.method === 'POST' && url === '/api/switch') {
    readBody(req, (body) => {
      const ok = body?.page ? switchToPage(String(body.page)) : false;
      sendJson(res, ok ? 200 : 404, { ok, page: relOf(pageFile) });
    });
    return true;
  }
  return false;
}

function handleJobApi(req, res, url) {
  if (url !== '/api/job') return false;
  if (req.method !== 'POST') { sendJson(res, 200, { job: jobView() }); return true; }
  readBody(req, (body) => {
    if (job?.code === null) return sendJson(res, 409, { ok: false, error: 'a job is already running', job: jobView() });
    const kind = body?.kind || body?.action;
    if (!ACTIONS[kind]) return sendJson(res, 400, { ok: false, error: 'unknown action' });
    if (body?.engine !== undefined && body.engine !== '' && !ENGINES.includes(body.engine)) {
      return sendJson(res, 400, { ok: false, error: 'unknown engine' });
    }
    startJob(kind, body.aspect, body.engine);
    return sendJson(res, 200, { ok: true, job: jobView() });
  });
  return true;
}

function handleApi(req, res, url, q) {
  if (url === '/api/health') { sendJson(res, 200, { ok: true, pid: process.pid, port: PORT, page: relOf(pageFile), watch: WATCH }); return true; }
  if (url === '/api/engine') { sendJson(res, 200, engineInfo()); return true; }
  if (url === '/api/doctor') { sendJson(res, 200, doctorInfo()); return true; }
  if (url === '/api/monitor') { syncWatchedPage(); sendJson(res, 200, buildMonitorState({ pageFile, root: WORK_ROOT })); return true; }
  if (url === '/api/live-frame') { serveLiveFrame(res); return true; }
  if (url === '/api/preview-mp4') { servePreviewMp4(req, res); return true; }
  if (url === '/api/preview-status') { sendJson(res, 200, previewStatus()); return true; }
  if (url === '/api/preview-render' && req.method === 'POST') {
    readBody(req, (body) => sendJson(res, 200, { ok: true, ...startPreviewRender(body?.aspect) }));
    return true;
  }
  if (url === '/api/download') { serveDownload(res, q.get('file')); return true; }
  if (url === '/api/events') { handleSse(req, res); return true; }
  if (url === '/api/page') { pageModel().then((m) => sendJson(res, 200, m), (e) => sendJson(res, 500, { error: String(e.message) })); return true; }
  if (handleAiApi(req, res, url)) return true;
  if (handleAssetApi(req, res, url)) return true;
  if (handleFilmApi(req, res, url)) return true;
  if (handleEditApi(req, res, url)) return true;
  return handleJobApi(req, res, url);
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
  try { previewJob?.child?.kill?.(); } catch { /* already gone */ }
  try { chat.stop?.(); } catch { /* already gone */ }
  if (exit) process.exit(0);
};
for (const sig of ['SIGINT', 'SIGTERM', 'exit']) process.on(sig, () => shutdown(sig !== 'exit'));

console.log(`\n  vawe studio (${WATCH ? 'watch' : 'page'}): ${relOf(pageFile)}\n    open  ${url}\n    Ctrl-C to stop.\n`);
if (!process.env.NOOPEN) openFile(url);
