// Background Studio daemon manager: tracks .vawe/studio.json and starts/reuses studio/page-server.mjs without duplicates.
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { ENGINE } from './workspace.mjs';
import { writeFileAtomic } from './atomic-write.mjs';
import { openFile } from './open-file.mjs';
import { pidAlive } from './pid-alive.mjs';

export const DEFAULT_STUDIO_PORT = 8799;

export const studioStatePath = (root) => path.join(root, '.vawe', 'studio.json');

/** Reads `.vawe/studio.json` and verifies whether the recorded Studio process is alive. */
export function studioStatus(root = process.cwd()) {
  try {
    const info = JSON.parse(fs.readFileSync(studioStatePath(root), 'utf8'));
    if (!pidAlive(info.pid)) return { running: false };
    return { running: true, ...info };
  } catch { return { running: false }; }
}

/** Records the running Studio server metadata to `.vawe/studio.json`. */
export function writeStudioState(root, info) {
  const file = studioStatePath(root);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  writeFileAtomic(file, `${JSON.stringify(info, null, 2)}\n`);
}

/** Removes `.vawe/studio.json` when it still belongs to `pid`. */
export function clearStudioState(root, pid = process.pid) {
  try {
    const cur = JSON.parse(fs.readFileSync(studioStatePath(root), 'utf8'));
    if (cur.pid === pid) fs.rmSync(studioStatePath(root), { force: true });
  } catch { /* already gone */ }
}

async function waitForHealth(port, timeoutMs = 2500) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/api/health`);
      if (res.ok) return true;
    } catch { /* server still starting */ }
    await new Promise((r) => setTimeout(r, 120));
  }
  return false;
}

function portFree(port) {
  return new Promise((resolve) => {
    const srv = net.createServer();
    srv.once('error', () => resolve(false));
    srv.listen(port, '127.0.0.1', () => srv.close(() => resolve(true)));
  });
}

async function findFreePort(start = DEFAULT_STUDIO_PORT, maxTries = 25) {
  for (let p = start; p < start + maxTries; p += 1) {
    if (await portFree(p)) return p;
  }
  return start;
}

/** Returns the running Studio URL, or spawns studio/page-server.mjs detached in background. */
export async function ensureStudio({ page = null, port = null, root = process.cwd(), watch = true, open = false } = {}) {
  const existing = studioStatus(root);
  if (existing.running && await waitForHealth(existing.port, 400)) {
    if (page) {
      try {
        await fetch(`http://127.0.0.1:${existing.port}/api/switch`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ page }),
        });
      } catch { /* keep existing page if switch fails */ }
    }
    if (open) openFile(existing.url);
    return { ...existing, started: false };
  }
  const chosenPort = port ?? await findFreePort(DEFAULT_STUDIO_PORT);
  const args = [path.join(ENGINE, 'studio', 'page-server.mjs')];
  if (watch) args.push('--watch');
  if (page) args.push(page);
  const child = spawn(process.execPath, args, {
    cwd: root,
    env: { ...process.env, PORT: String(chosenPort), ...(open ? {} : { NOOPEN: '1' }) },
    stdio: 'ignore',
    detached: true,
  });
  child.unref();
  const ready = await waitForHealth(chosenPort, 3000);
  const url = `http://127.0.0.1:${chosenPort}/studio`;
  return { running: ready, started: ready, pid: child.pid, port: chosenPort, url, page, watch };
}
