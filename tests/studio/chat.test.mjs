import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { claudeChat } from '../../studio/chat.mjs';
import { pidAlive } from '../../harness/lib/pid-alive.mjs';
import { fakeCli, withOnlyPath, until } from '../fixtures/fake-cli.mjs';

const TOOLS = 'Read,Glob,Grep,Edit(films/a b/page.html)';
const CONTEXT = 'You edit one page & nothing else.\nReply in "one" sentence, 100%.';
const REPLY = 'console.log(JSON.stringify({ type: "assistant", session_id: "s-1", message: { content: [{ type: "text", text: "done" }] } }));';

async function withChat(dir, fn) {
  const chat = claudeChat();
  const server = http.createServer((req, res) => {
    let raw = '';
    req.on('data', (c) => { raw += c; });
    req.on('end', () => {
      if (req.url === '/stop') { chat.stop(); return res.end(); }
      chat.run(res, { ...JSON.parse(raw), context: CONTEXT, page: 'films/a b/page.html', hosts: [], readDirs: [], cwd: dir, finish: () => ({}) });
    });
  });
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  const post = (url, body = {}) => fetch(`http://127.0.0.1:${server.address().port}${url}`, { method: 'POST', body: JSON.stringify(body) }).then((r) => r.text());
  try { return await withOnlyPath(dir, () => fn(post)); } finally { chat.stop(); server.close(); }
}

const valueOf = (argv, flag) => argv[argv.indexOf(flag) + 1];
const systemPrompt = ({ argv, files }) => files['--append-system-prompt-file'] ?? valueOf(argv, '--append-system-prompt');

test('a chat run gives an npm claude the prompt on stdin and the system prompt whole, then resumes the session', async () => {
  const { dir, calls } = fakeCli('claude', REPLY);
  const prompt = 'make it "blue"\n& bold %PATH%';
  await withChat(dir, async (post) => {
    const stream = await post('/run', { prompt });
    assert.match(stream, /event: text\ndata: \{"text":"done"\}/);
    assert.match(stream, /event: done\ndata: \{"code":0,"error":null\}/);
    await post('/run', { prompt: 'again' });
  });
  const [first, second] = calls();
  assert.equal(first.stdin, prompt);
  assert.ok(!first.argv.includes(prompt));
  assert.equal(systemPrompt(first), CONTEXT);
  assert.equal(valueOf(first.argv, '--allowedTools'), TOOLS);
  assert.ok(!first.argv.includes('--resume'));
  assert.equal(valueOf(second.argv, '--resume'), 's-1');
});

test('a chat run with no claude on PATH says claude is not there', async () => {
  const { dir } = fakeCli('codex');
  await withChat(dir, async (post) => assert.match(await post('/run', { prompt: 'hi' }), /"error":"Claude Code was not found on this computer"/));
});

test('stopping a chat run ends claude itself', async () => {
  const { dir, calls } = fakeCli('claude', 'setTimeout(() => {}, 60000);');
  await withChat(dir, async (post) => {
    const run = post('/run', { prompt: 'hi' });
    assert.ok(await until(() => calls().length), 'claude did not start');
    await post('/stop');
    assert.ok(await until(() => !pidAlive(calls()[0].pid)), 'claude runs on');
    await run;
  });
});
