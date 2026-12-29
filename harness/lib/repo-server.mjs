// A static file server over the repo for the studio, and the repo's own root folder.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const REPO_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

// The union of every table the 22 copies carried; a narrower table served a real file as application/octet-stream, which is how a .mp4 or an .otf silently failed to play or load.
export const MIME = {
  '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json',
  '.css': 'text/css', '.woff2': 'font/woff2', '.woff': 'font/woff', '.ttf': 'font/ttf', '.otf': 'font/otf',
  '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg',
  '.webp': 'image/webp', '.gif': 'image/gif', '.mp4': 'video/mp4', '.webm': 'video/webm',
};

// Every copy wrote `p.startsWith(root)`, which also accepts a SIBLING whose name merely begins with the root's (/repo passes for /repo-evil); path.relative answers the question that was meant: is p at or below root.
export function insideRoot(root, p) {
  const rel = path.relative(root, p);
  return rel === '' || (!rel.startsWith('..' + path.sep) && rel !== '..' && !path.isAbsolute(rel));
}

const isFile = (p) => fs.existsSync(p) && !fs.statSync(p).isDirectory();

/** The file a request path is served from, or null: a mount's folder first when the path is under its prefix, then `root`. */
export function servedFile(root, mounts, rel) {
  for (const { prefix, dir } of mounts) {
    const inner = prefix === '' ? rel : rel.startsWith(`${prefix}/`) ? rel.slice(prefix.length + 1) : null;
    const p = inner === null ? null : path.join(dir, inner);
    if (p && insideRoot(dir, p) && isFile(p)) return p;
  }
  const p = path.join(root, rel);
  return insideRoot(root, p) && isFile(p) ? p : null;
}

// Any site open in the person's browser can reach 127.0.0.1: through DNS rebinding (a foreign Host)
// or a cross-site POST, which browsers send with no preflight (a foreign Origin).
export function localRequest(req, port) {
  const hosts = [`127.0.0.1:${port}`, `localhost:${port}`];
  if (!hosts.includes(req.headers.host)) return false;
  const origin = req.headers.origin;
  return origin === undefined || hosts.some((h) => origin === `http://${h}`);
}

// One `bytes=a-b`, `bytes=a-` or `bytes=-n` range. Null serves the whole file (no header, or a form we do not answer: a multi-range
// request gets a full 200, which RFC 9110 allows); 'unsatisfiable' is a 416.
export function parseRange(header, size) {
  const m = /^bytes=(\d*)-(\d*)$/.exec(header ?? '');
  if (!m || (m[1] === '' && m[2] === '')) return null;
  let start, end;
  if (m[1] === '') { const n = Number(m[2]); if (n === 0) return 'unsatisfiable'; start = Math.max(0, size - n); end = size - 1; }
  else { start = Number(m[1]); end = m[2] === '' ? size - 1 : Math.min(Number(m[2]), size - 1); }
  return start >= size || start > end ? 'unsatisfiable' : { start, end };
}

/**
 * serveRepo({ root, port, route, mounts }) → { server, port, close }
 * A static file server over `root`, bound to 127.0.0.1. `port` 0 (the default) takes any free port.
 * `route(req, res)` is the hook for a virtual path a caller serves from memory: return true when it
 * answered the request, anything falsy to fall through to the static handler.
 * `mounts` is a list of { prefix, dir }: a path under `prefix` (any path when it is '') is read from `dir` when the file is there,
 * so a page outside `root` keeps its own files beside root's core/ and assets/.
 */
export async function serveRepo({ root = REPO_ROOT, port = 0, route = null, mounts = [] } = {}) {
  const server = http.createServer((req, res) => {
    if (!localRequest(req, server.address().port)) { res.writeHead(403); return res.end(); }
    if (route && route(req, res)) return;
    let rel;
    try { rel = decodeURIComponent(req.url.split('?')[0]).replace(/^\/+/, ''); } catch { res.writeHead(400); return res.end(); }
    const p = servedFile(root, mounts, rel);
    if (!p) { res.writeHead(404); return res.end(); }
    const headers = { 'Content-Type': MIME[path.extname(p)] || 'application/octet-stream', 'Accept-Ranges': 'bytes' };
    const size = fs.statSync(p).size;
    const range = parseRange(req.headers.range, size);
    if (range === 'unsatisfiable') { res.writeHead(416, { ...headers, 'Content-Range': `bytes */${size}` }); return res.end(); }
    if (!range) { res.writeHead(200, { ...headers, 'Content-Length': size }); return fs.createReadStream(p).pipe(res); }
    res.writeHead(206, { ...headers, 'Content-Range': `bytes ${range.start}-${range.end}/${size}`, 'Content-Length': range.end - range.start + 1 });
    fs.createReadStream(p, range).pipe(res);
  });
  await new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => { server.removeListener('error', reject); resolve(); });
  });
  return { server, port: server.address().port, close: () => server.close() };
}
