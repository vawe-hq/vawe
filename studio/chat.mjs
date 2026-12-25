// studio/chat.mjs: the studio's chat backend for Claude Code. One prompt in, a headless `claude -p` run's output
// out as Server-Sent Events; --resume keeps one conversation until `reset`. One run at a time.
import { spawnCli } from '../harness/lib/cli-spawn.mjs';

export function eventStream(res) {
  res.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-store', Connection: 'keep-alive' });
  res.flushHeaders();
  return (event, data) => res.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`);
}

const DENIED_READS = 'Read(**/.env*),Read(**/*.key),Read(**/*.pem)';

// Pasted material reaches the agent, so it gets no shell, no MCP server, no user settings, the web only on linked hosts,
// and (--restricted) no file outside the film folder it runs in and readDirs.
export function claudeArgs({ context, page, hosts, readDirs, sessionId }) {
  const web = hosts.length ? ['WebFetch'] : [];
  const tools = ['Read', 'Glob', 'Grep', 'Edit', ...web];
  const allowed = ['Read', 'Glob', 'Grep', `Edit(${page})`, ...hosts.map((host) => `WebFetch(domain:${host})`)];
  const args = ['-p', '--output-format', 'stream-json', '--verbose', '--model', 'sonnet',
    '--restricted', '--strict-mcp-config', '--tools', tools.join(','), '--allowedTools', allowed.join(','),
    '--disallowedTools', DENIED_READS, { flag: '--append-system-prompt', text: context }, ...readDirs.flatMap((dir) => ['--add-dir', dir])];
  if (sessionId) args.push('--resume', sessionId);
  return args;
}

function eventOf(msg) {
  if (msg.type === 'result') return ['result', { result: msg.result, isError: !!msg.is_error }];
  if (msg.type !== 'assistant') return null;
  const text = (msg.message?.content || []).filter((b) => b.type === 'text').map((b) => b.text).join('');
  return text ? ['text', { text }] : null;
}

function lineReader(onMessage) {
  let buf = '';
  return (chunk) => {
    buf += chunk;
    const lines = buf.split('\n');
    buf = lines.pop();
    for (const line of lines) {
      let msg;
      try { msg = JSON.parse(line); } catch { continue; }
      onMessage(msg);
    }
  };
}

export function claudeChat() {
  let job = null;
  let sessionId = null;
  let sessionDir = null;
  const stop = () => { if (job) { try { job.kill(); } catch { /* already gone */ } job = null; } };
  const reset = () => { sessionId = null; };

  // finish() reports what the run did to the page; it is called once, also when the run is stopped.
  function run(res, { cwd, finish, ...message }) {
    const send = eventStream(res);
    if (job) { send('done', { error: 'a chat run is already going', ...finish() }); return res.end(); }
    if (cwd !== sessionDir) { reset(); sessionDir = cwd; }
    const child = spawnCli('claude', claudeArgs({ ...message, sessionId }), { cwd, input: message.prompt });
    job = child;
    let stderr = '';
    let ended = false;
    const end = (data) => {
      if (ended) return;
      ended = true;
      if (job === child) job = null;
      send('done', { ...data, ...finish() });
      res.end();
    };
    child.stdout.on('data', lineReader((msg) => {
      if (msg.session_id) sessionId = msg.session_id;
      const event = eventOf(msg);
      if (event) send(...event);
    }));
    child.stderr.on('data', (c) => { stderr += c; });
    child.on('error', (e) => end({ code: null, error: e.code === 'ENOENT' ? 'Claude Code was not found on this computer' : e.message }));
    child.on('close', (code) => end({ code, error: code !== 0 ? stderr.trim().slice(0, 500) || `claude stopped with code ${code}` : null }));
    // res, not req: req closes when the small POST body is read, which would kill the child at once.
    res.on('close', () => { if (job === child) stop(); });
  }

  return { run, reset, stop };
}
