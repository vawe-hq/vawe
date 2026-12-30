// studio/asset-routes.mjs: the film's asset list, and the one upload route for assets and pasted material.
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { saveUpload } from './refs.mjs';
import { LIMITS } from './ui/refs-model.js';

const ASSET_KINDS = {
  '.png': 'image', '.jpg': 'image', '.jpeg': 'image', '.webp': 'image', '.gif': 'image',
  '.svg': 'svg',
  '.wav': 'audio', '.mp3': 'audio', '.m4a': 'audio', '.ogg': 'audio',
};
const ASSETS_TTL_MS = 5000;
const SHEET_TIMEOUT_MS = 60000;
const MAX_UPLOAD = Math.max(...Object.values(LIMITS));

const sendJson = (res, code, body) => { res.writeHead(code, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }); res.end(JSON.stringify(body)); };
const posix = (p) => p.split(path.sep).join('/');

function readBytes(req, res, cb) {
  const tooBig = () => sendJson(res, 413, { ok: false, error: `too big: the limit is ${MAX_UPLOAD / 1e6} MB` });
  if (Number(req.headers['content-length']) > MAX_UPLOAD) { req.resume(); return tooBig(); }
  const chunks = [];
  let size = 0;
  req.on('data', (chunk) => {
    size += chunk.length;
    if (size <= MAX_UPLOAD) chunks.push(chunk);
  });
  req.on('end', () => (size > MAX_UPLOAD ? tooBig() : cb(Buffer.concat(chunks))));
}

/** The still frames of a saved clip, the only form the agent can look at. Resolves false when none were made. */
function stillSheet(repo, root, file) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join(repo, 'bin/vawe'), 'frame', file, '--out', `${file}.sheet.png`], { cwd: root, stdio: 'ignore', timeout: SHEET_TIMEOUT_MS });
    child.on('error', () => resolve(false));
    child.on('close', (code) => resolve(code === 0 && fs.existsSync(`${file}.sheet.png`)));
  });
}

export function assetRoutes({ root, repo, pageFile }) {
  const cache = new Map();

  function scan(dir, filmDir, out, depth = 0) {
    if (depth > 4 || !fs.existsSync(dir)) return;
    let entries;
    try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
    for (const entry of entries) {
      if (entry.name.startsWith('.')) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) { scan(full, filmDir, out, depth + 1); continue; }
      const kind = ASSET_KINDS[path.extname(entry.name).toLowerCase()];
      if (!kind) continue;
      try {
        out.push({ name: entry.name, kind, relPath: posix(path.relative(filmDir, full)), url: `/${encodeURI(posix(path.relative(root, full)))}`, size: fs.statSync(full).size });
      } catch { /* unreadable file */ }
    }
  }

  function list() {
    const filmDir = path.dirname(pageFile());
    const hit = cache.get(filmDir);
    if (hit && Date.now() - hit.at < ASSETS_TTL_MS) return hit.value;
    const out = [];
    const own = path.join(filmDir, 'assets');
    const sibling = path.join(path.dirname(filmDir), 'assets');
    scan(own, filmDir, out);
    if (sibling !== own) scan(sibling, filmDir, out);
    const value = { assets: out.sort((a, b) => a.relPath.localeCompare(b.relPath)) };
    cache.set(filmDir, { at: Date.now(), value });
    return value;
  }

  async function upload(res, q, buf) {
    const filmDir = path.dirname(pageFile());
    const saved = saveUpload(filmDir, { dest: q.get('dest') || 'assets', name: q.get('name') || '', buf });
    if (!saved.ok) return sendJson(res, saved.status, { ok: false, error: saved.error });
    cache.delete(filmDir);
    const { asset } = saved;
    if (asset.kind === 'video') asset.sheet = await stillSheet(repo, root, path.join(filmDir, asset.relPath));
    return sendJson(res, 200, { ok: true, asset });
  }

  const handler = (req, res, url, q) => {
    if (req.method === 'GET' && url === '/api/assets') {
      sendJson(res, 200, list());
      return true;
    }
    if (req.method !== 'POST' || url !== '/api/assets/upload') return false;
    readBytes(req, res, (buf) => upload(res, q, buf).catch((e) => sendJson(res, 500, { ok: false, error: e.message })));
    return true;
  };
  return Object.assign(handler, { invalidate: (filmDir) => cache.delete(filmDir) });
}
