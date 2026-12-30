// studio/ai-providers.mjs: BYO AI subscription CLI router and page.html snapshot manager.
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';

const PROVIDER_SPECS = [
  { id: 'claude', name: 'Claude Code', subtitle: 'Claude Pro / Max subscription', cmd: 'claude' },
  { id: 'codex', name: 'OpenAI Codex', subtitle: 'ChatGPT Plus / Pro subscription', cmd: 'codex' },
  { id: 'gemini', name: 'Gemini CLI', subtitle: 'Google AI subscription', cmd: 'gemini' },
  { id: 'ollama', name: 'Ollama Local', subtitle: 'Local OpenAI-compatible endpoint (localhost:11434)', cmd: 'ollama' },
];

export const PROVIDER_IDS = PROVIDER_SPECS.map((p) => p.id);

const MAX_SNAPSHOTS = 10;
const DEFAULT_TIMEOUT_MS = 120000;
const DEFAULT_OLLAMA_URL = 'http://localhost:11434/v1';
let snapshotSeq = 0;

function isExecutableFile(filePath) {
  try {
    if (!fs.statSync(filePath).isFile()) return false;
    fs.accessSync(filePath, fs.constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function findBin(cmd, env = process.env) {
  const pathEnv = env?.PATH || env?.Path || '';
  if (!pathEnv) return null;
  const exts = process.platform === 'win32'
    ? (env?.PATHEXT || '.EXE;.CMD;.BAT').split(';').filter(Boolean)
    : [''];
  for (const dir of pathEnv.split(path.delimiter)) {
    if (!dir) continue;
    for (const ext of exts) {
      const candidate = path.join(dir, `${cmd}${ext}`);
      if (isExecutableFile(candidate)) return candidate;
    }
  }
  return null;
}

const DETECT_TTL_MS = 30000;
let detectCache = null;

export function detectProviders(env) {
  const useCache = env === undefined || env === process.env;
  const targetEnv = env ?? process.env;
  const pathKey = targetEnv?.PATH || targetEnv?.Path || '';
  const now = Date.now();
  if (useCache && detectCache && detectCache.pathKey === pathKey && now - detectCache.at < DETECT_TTL_MS) {
    return detectCache.value;
  }
  const providers = PROVIDER_SPECS.map((spec) => {
    const bin = findBin(spec.cmd, targetEnv);
    return {
      id: spec.id,
      name: spec.name,
      subtitle: spec.subtitle,
      available: Boolean(bin),
      bin,
    };
  });
  const first = providers.find((p) => p.available);
  const result = {
    active: first ? first.id : 'claude',
    providers,
  };
  if (useCache) detectCache = { at: now, pathKey, value: result };
  return result;
}

function cliSpec(provider, fullPrompt) {
  if (provider === 'claude') return { cmd: 'claude', args: ['-p', fullPrompt] };
  if (provider === 'codex') return { cmd: 'codex', args: ['exec', fullPrompt] };
  if (provider === 'gemini') return { cmd: 'gemini', args: ['-p', fullPrompt] };
  return null;
}

function runCliProvider({ provider, fullPrompt, cwd, timeoutMs, signal }) {
  const spec = cliSpec(provider, fullPrompt);
  if (!spec) {
    return Promise.resolve({ ok: false, provider, reply: '', error: `unknown AI provider: ${provider}` });
  }
  return new Promise((resolve) => {
    let settled = false;
    let stdout = '';
    let stderr = '';
    const finish = (result) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(result);
    };
    const child = spawn(spec.cmd, spec.args, { cwd, signal, stdio: ['ignore', 'pipe', 'pipe'] });
    const timer = setTimeout(() => {
      try { child.kill('SIGTERM'); } catch { /* already gone */ }
      finish({ ok: false, provider, reply: stdout.trim(), error: `${provider} timed out after ${timeoutMs}ms` });
    }, timeoutMs);
    child.stdout.on('data', (c) => { stdout += c; });
    child.stderr.on('data', (c) => { stderr += c; });
    child.on('error', (e) => {
      const msg = e.code === 'ENOENT' ? `${provider} CLI not found on PATH` : e.message;
      finish({ ok: false, provider, reply: '', error: msg });
    });
    child.on('close', (code) => {
      if (code === 0) return finish({ ok: true, provider, reply: stdout.trim(), error: null });
      const errText = (stderr || stdout).trim().slice(0, 500) || `${provider} exited with code ${code}`;
      finish({ ok: false, provider, reply: stdout.trim(), error: errText });
    });
  });
}

async function runOllamaProvider({ prompt, context, timeoutMs, signal }) {
  const base = (process.env.VAWE_OLLAMA_URL || DEFAULT_OLLAMA_URL).replace(/\/+$/, '');
  const model = process.env.VAWE_OLLAMA_MODEL || process.env.OLLAMA_MODEL || 'qwen2.5-coder';
  const messages = [];
  if (context) messages.push({ role: 'system', content: String(context) });
  messages.push({ role: 'user', content: String(prompt || '') });
  try {
    const res = await fetch(`${base}/chat/completions`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ model, messages }),
      signal: AbortSignal.any([AbortSignal.timeout(timeoutMs), ...(signal ? [signal] : [])]),
    });
    if (!res.ok) {
      const body = await res.text().catch(() => '');
      return { ok: false, provider: 'ollama', reply: '', error: `ollama HTTP ${res.status}: ${body.slice(0, 200)}` };
    }
    const data = await res.json();
    const reply = String(data?.choices?.[0]?.message?.content || '').trim();
    return { ok: true, provider: 'ollama', reply, error: null };
  } catch (e) {
    return { ok: false, provider: 'ollama', reply: '', error: e.message || String(e) };
  }
}

export function runProviderPrompt({ provider = 'claude', prompt, context = '', cwd = process.cwd(), timeoutMs = DEFAULT_TIMEOUT_MS, signal }) {
  const cleanPrompt = String(prompt || '').trim();
  if (!cleanPrompt) {
    return Promise.resolve({ ok: false, provider, reply: '', error: 'empty prompt' });
  }
  if (provider === 'ollama') {
    return runOllamaProvider({ prompt: cleanPrompt, context, timeoutMs, signal });
  }
  const fullPrompt = context ? `${context}\n\n${cleanPrompt}` : cleanPrompt;
  return runCliProvider({ provider, fullPrompt, cwd, timeoutMs, signal });
}

function snapshotDirFor(pagePath) {
  return path.join(path.dirname(path.resolve(pagePath)), '.vawe', 'snapshots');
}

function listSnapshotFiles(dir) {
  try {
    return fs.readdirSync(dir)
      .filter((name) => name.endsWith('.html'))
      .sort();
  } catch {
    return [];
  }
}

export function saveSnapshot(pagePath) {
  if (!pagePath || !fs.existsSync(pagePath)) return null;
  const dir = snapshotDirFor(pagePath);
  fs.mkdirSync(dir, { recursive: true });
  const id = `${Date.now()}-${String(snapshotSeq++).padStart(4, '0')}.html`;
  const dest = path.join(dir, id);
  fs.writeFileSync(dest, fs.readFileSync(pagePath, 'utf8'));
  const files = listSnapshotFiles(dir);
  if (files.length > MAX_SNAPSHOTS) {
    for (const old of files.slice(0, files.length - MAX_SNAPSHOTS)) {
      try { fs.unlinkSync(path.join(dir, old)); } catch { /* already gone */ }
    }
  }
  return { id, path: dest };
}

export function restoreLatestSnapshot(pagePath) {
  if (!pagePath) return { ok: false, restored: null, error: 'missing page path' };
  const dir = snapshotDirFor(pagePath);
  const files = listSnapshotFiles(dir);
  if (!files.length) return { ok: false, restored: null, error: 'no snapshots available' };
  const latest = files.at(-1);
  const src = path.join(dir, latest);
  const content = fs.readFileSync(src, 'utf8');
  fs.writeFileSync(pagePath, content);
  try { fs.unlinkSync(src); } catch { /* already gone */ }
  return { ok: true, restored: latest };
}
