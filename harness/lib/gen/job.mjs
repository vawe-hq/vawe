// The network half of `vawe gen`. A key goes only to the service's own https origins; a test may replace them with one localhost origin.

const LOCAL = new Set(['127.0.0.1', 'localhost', '[::1]']);
export const LIMITS = { image: 50 * 1024 * 1024, video: 500 * 1024 * 1024 };

export class GenError extends Error {
  /** `charged`: false when the service surely made nothing, true or null when it may have. */
  constructor(message, { charged = null, exit = 1 } = {}) {
    super(message);
    this.charged = charged;
    this.exitCode = exit;
  }
}

export function testBase(env) {
  if (!env.VAWE_GEN_BASE) return null;
  const url = new URL(env.VAWE_GEN_BASE);
  if (!LOCAL.has(url.hostname)) throw new GenError('VAWE_GEN_BASE is for tests and takes a localhost address only', { exit: 2 });
  return url.origin;
}

const safeTarget = (url, base) => (base ? url.origin === base : url.protocol === 'https:' && !url.username && !url.password);

const why = (j) => j.error?.message ?? j.msg ?? (typeof j.detail === 'string' ? j.detail : j.detail && JSON.stringify(j.detail)) ?? '';

const HINT = { 401: 'the key was not accepted', 402: 'the account has no credit', 403: 'not allowed (check the key and the credit)', 429: 'too many requests; try again later' };

async function send(url, init, timeoutMs) {
  try {
    return await fetch(url, { ...init, redirect: 'manual', signal: AbortSignal.timeout(timeoutMs) });
  } catch (e) {
    throw new GenError(`cannot reach ${new URL(url).host}: ${e.cause?.code ?? e.name}`);
  }
}

async function readJson(provider, res, host) {
  let json;
  try { json = await res.json(); } catch { json = null; }
  const status = json ? provider.status?.(json, res.status) ?? res.status : res.status;
  if (status >= 200 && status < 300 && json) return json;
  if (json && provider.refusal?.(json)) throw new GenError(`refused for content: ${why(json)}`, { charged: false });
  const said = json ? why(json) : 'the answer is not JSON';
  const err = new GenError(`${host} answered ${status}${HINT[status] ? `, ${HINT[status]}` : ''}${said ? `: ${said}` : ''}`, { charged: status >= 400 && status < 500 ? false : null });
  err.status = status;
  err.retryAfter = Number(res.headers.get('retry-after')) || null;
  throw err;
}

export function client(provider, keys, env) {
  const base = testBase(env);
  const swap = (u) => {
    const url = new URL(u, provider.base);
    return base && [provider.base, ...(provider.alsoKeyed ?? [])].includes(url.origin) ? new URL(url.pathname + url.search, base) : url;
  };
  const own = base ? [base] : [provider.base, ...(provider.alsoKeyed ?? [])];
  const keyed = (u) => {
    const url = swap(u);
    if (!safeTarget(url, base) || !own.includes(url.origin)) throw new GenError(`the key stays here: ${url.host} is not a ${provider.label} host`);
    return url;
  };
  return {
    base,
    async api(u, body, { headers = {}, timeoutMs = 600000 } = {}) {
      const url = keyed(u);
      const init = { method: body ? 'POST' : 'GET', headers: { ...provider.auth(keys), ...headers, ...(body ? { 'Content-Type': 'application/json' } : {}) }, body: body && JSON.stringify(body) };
      return readJson(provider, await send(url, init, timeoutMs), url.host);
    },
    async put(u, headers, bytes) {
      const url = new URL(u);
      if (!safeTarget(url, base)) throw new GenError('refusing an upload address that is not https', { charged: false });
      const res = await send(url, { method: 'PUT', headers, body: bytes }, 300000);
      if (!res.ok) throw new GenError(`upload to ${url.host} answered ${res.status}`, { charged: false });
    },
    /** The bytes at a result URL. The key goes along only to the service's own origin, for a file the service keeps behind it. */
    async download(u, limit) {
      let url = swap(u);
      for (let hop = 0; hop < 5; hop++) {
        if (!safeTarget(url, base)) throw new GenError(`refusing a download that is not https: ${url.protocol}//${url.host}`);
        const res = await send(url, { headers: own.includes(url.origin) ? provider.auth(keys) : {} }, 600000);
        if (res.status >= 300 && res.status < 400 && res.headers.get('location')) { url = new URL(res.headers.get('location'), url); continue; }
        if (!res.ok) throw new GenError(`download from ${url.host} answered ${res.status}`);
        return readCapped(res, limit);
      }
      throw new GenError('the download redirects too many times');
    },
  };
}

async function readCapped(res, limit) {
  const chunks = [];
  let size = 0;
  for await (const chunk of res.body) {
    size += chunk.length;
    if (size > limit) throw new GenError(`the file is over the ${limit / 1048576} MB limit`);
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const passing = (e) => e.status === undefined || e.status === 429 || e.status >= 500;

/** Asks for the state until the job ends. A lost connection, a 429 or a 5xx is tried again; the job stays on disk. */
export async function poll(provider, http, job, env) {
  const unit = http.base ? Number(env.VAWE_GEN_WAIT_MS ?? 3000) : 3000;
  const until = Date.now() + unit * 400;
  let wait = unit;
  let misses = 0;
  while (Date.now() < until) {
    try {
      const got = provider.read(await http.api(job.statusUrl, null, { timeoutMs: 60000 }));
      if (got.state === 'fetch') return provider.result(await http.api(job.resultUrl, null, { timeoutMs: 60000 }));
      if (got.state !== 'wait') return got;
      misses = 0;
    } catch (e) {
      if (!passing(e) || ++misses > 5) throw e;
      wait = Math.max(wait, (e.retryAfter ?? 0) * unit / 3);
    }
    await sleep(wait);
    wait = Math.min(wait * 1.5, unit * 5);
  }
  throw new GenError('the job is not done yet; run the same command again to pick it up');
}

/** Sends the request. Returns { job } to poll, or { result } when the service answers at once. */
export async function submit(provider, http, { path, body }, idem) {
  const headers = idem ? { 'Idempotency-Key': idem } : {};
  const json = await http.api(path, body, { headers });
  if (provider.sync) return { result: provider.read(json) };
  const job = provider.started(json);
  if (!job) throw new GenError('the answer holds no job id');
  return { job };
}
