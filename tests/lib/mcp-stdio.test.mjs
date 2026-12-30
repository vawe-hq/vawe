// node --test tests/lib/mcp-stdio.test.mjs
// The own stdio MCP server (harness/mcp/stdio-server.mjs) spawned for real, plus its validator.
// tests/fixtures/mcp-tools-list.json is tools/list as the former SDK server printed it: names, descriptions and schemas must not drift.
// The SDK also added `execution: { taskSupport: 'forbidden' }` to each tool (the experimental tasks feature); the own server leaves it out.
// The client parses every stdout line as JSON, so a stray log line on stdout fails every test here.
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
import { StdioClient } from '../mcp/stdio-client.mjs';
import { validate, PROTOCOL_VERSIONS } from '../../harness/mcp/stdio-server.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const WORK = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-mcp-stdio-'));
const SDK_TOOLS = JSON.parse(fs.readFileSync(path.join(ROOT, 'tests/fixtures/mcp-tools-list.json'), 'utf8')).tools.map((t) => ({ name: t.name, description: t.description, inputSchema: t.inputSchema }));
let client;

before(() => {
  client = new StdioClient(process.execPath, [path.join(ROOT, 'harness/mcp/server.mjs')], { cwd: ROOT, env: { ...process.env, VAWE_WORK: WORK } });
});

after(async () => {
  await client.close();
  fs.rmSync(WORK, { recursive: true, force: true });
});

test('initialize echoes a supported version and declares the tools capability', async () => {
  const r = await client.request('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 't', version: '1' } });
  assert.equal(r.jsonrpc, '2.0');
  assert.deepEqual(r.result, { protocolVersion: '2025-06-18', capabilities: { tools: { listChanged: false } }, serverInfo: { name: 'vawe', version: '1.0.0' } });
});

test('initialize with an unknown version answers the newest supported one', async () => {
  const r = await client.request('initialize', { protocolVersion: '1999-01-01' });
  assert.equal(r.result.protocolVersion, PROTOCOL_VERSIONS[0]);
});

test('initialize without a protocolVersion is -32602', async () => {
  const r = await client.request('initialize', {});
  assert.equal(r.error.code, -32602);
});

test('notifications/initialized gets no reply, and ping answers {}', async () => {
  client.send({ jsonrpc: '2.0', method: 'notifications/initialized' });
  const r = await client.request('ping');
  assert.deepEqual(r.result, {});
});

test('tools/list matches what the SDK server printed, in the same order', async () => {
  const { tools } = await client.listTools();
  assert.deepEqual(tools.map((t) => t.name), SDK_TOOLS.map((t) => t.name));
  for (const [i, tool] of tools.entries()) assert.deepEqual(tool, SDK_TOOLS[i], tool.name);
});

test('tools/call returns a text content array and no isError for a good call', async () => {
  const r = await client.request('tools/call', { name: 'vawe_read_rules', arguments: { film: 'no-such-film', topic: 'kit' } });
  assert.equal(r.result.isError, false);
  assert.equal(r.result.content.length, 1);
  assert.equal(r.result.content[0].type, 'text');
  assert.equal(JSON.parse(r.result.content[0].text).ok, true);
});

test('a tool that refuses sets isError', async () => {
  const r = await client.request('tools/call', { name: 'vawe_status', arguments: { film: 'no-such-film' } });
  assert.equal(r.result.isError, true);
  assert.equal(JSON.parse(r.result.content[0].text).ok, false);
});

test('an unknown method is -32601', async () => {
  const r = await client.request('resources/list');
  assert.deepEqual(r.error, { code: -32601, message: 'method not found: resources/list' });
});

test('an unknown tool is -32602', async () => {
  const r = await client.request('tools/call', { name: 'nope', arguments: {} });
  assert.deepEqual(r.error, { code: -32602, message: 'unknown tool: nope' });
});

test('bad arguments come back as an isError result that names the field', async () => {
  const missing = await client.request('tools/call', { name: 'vawe_status', arguments: {} });
  assert.equal(missing.result.isError, true);
  assert.deepEqual(missing.result.content, [{ type: 'text', text: 'Invalid arguments for tool vawe_status: arguments.film: required' }]);
  const pattern = await client.request('tools/call', { name: 'vawe_status', arguments: { film: '../x' } });
  assert.match(pattern.result.content[0].text, /arguments\.film: does not match/);
  const wrongType = await client.request('tools/call', { name: 'vawe_frame', arguments: { film: 'a', mode: 'world', t: '3' } });
  assert.match(wrongType.result.content[0].text, /arguments\.t: expected number/);
  const enumBad = await client.request('tools/call', { name: 'vawe_frame', arguments: { film: 'a', mode: 'zoom' } });
  assert.match(enumBad.result.content[0].text, /arguments\.mode: expected one of/);
  const arrayBad = await client.request('tools/call', { name: 'vawe_look', arguments: { film: 'a', t: [] } });
  assert.match(arrayBad.result.content[0].text, /arguments\.t: needs at least 1/);
});

test('malformed params are -32602', async () => {
  assert.equal((await client.request('tools/call', { arguments: {} })).error.code, -32602);
  assert.equal((await client.request('tools/call', { name: 'vawe_status', arguments: [] })).error.code, -32602);
  assert.equal((await client.request('tools/list', [])).error.code, -32602);
});

test('a line that is not JSON is -32700 with a null id, and the server keeps going', async () => {
  const reply = client.responseTo(null);
  client.sendRaw('{not json');
  assert.deepEqual(await reply, { jsonrpc: '2.0', id: null, error: { code: -32700, message: 'parse error' } });
  assert.deepEqual((await client.request('ping')).result, {});
});

test('a message that is not a JSON-RPC request is -32600', async () => {
  for (const line of ['[]', '42', '{"id":9,"method":"ping"}']) {
    const reply = client.responseTo(null);
    client.sendRaw(line);
    assert.equal((await reply).error.code, -32600, line);
  }
  const nullId = client.responseTo(null);
  client.sendRaw('{"jsonrpc":"2.0","id":null,"method":"ping"}');
  assert.equal((await nullId).error.code, -32600);
  const reply = client.responseTo(7);
  client.sendRaw('{"jsonrpc":"2.0","id":7,"method":5}');
  assert.equal((await reply).error.code, -32600);
});

test('validate covers the schema keywords the tools use', () => {
  const schema = { type: 'object', required: ['a'], properties: { a: { type: 'string', pattern: '^x' }, b: { type: 'integer' }, c: { type: 'boolean' }, d: { type: 'array', items: { type: 'number', minimum: 0 } } } };
  assert.equal(validate({ a: 'xy', b: 2, c: true, d: [0, 1] }, schema), null);
  assert.equal(validate({ a: 'xy', extra: 1 }, schema), null);
  assert.equal(validate({ a: 1 }, schema), 'arguments.a: expected string');
  assert.equal(validate({ a: 'xy', b: 1.5 }, schema), 'arguments.b: expected integer');
  assert.equal(validate({ a: 'xy', c: 'yes' }, schema), 'arguments.c: expected boolean');
  assert.equal(validate({ a: 'xy', d: [1, -1] }, schema), 'arguments.d[1]: must be at least 0');
  assert.equal(validate({ a: 'xy', d: {} }, schema), 'arguments.d: expected array');
  assert.equal(validate({ a: 'xy', d: [NaN] }, schema), 'arguments.d[0]: expected number');
  assert.equal(validate(null, schema), 'arguments: expected object');
});

const isRunning = (pid) => {
  try { process.kill(pid, 0); return true; } catch (e) { if (e.code === 'ESRCH') return false; throw e; }
};

// A killed process keeps its pid until the system collects it.
const goneWithin = async (pid, ms) => {
  const end = Date.now() + ms;
  while (isRunning(pid) && Date.now() < end) await new Promise((r) => setTimeout(r, 20));
  return !isRunning(pid);
};

test('closing stdin mid-call exits the server and runs its exit handlers', async () => {
  const child = spawn(process.execPath, [path.join(ROOT, 'tests/mcp/eof-fixture.mjs')], { cwd: ROOT, stdio: ['pipe', 'pipe', 'pipe'] });
  const pid = new Promise((resolve) => child.stderr.once('data', (d) => resolve(Number(String(d).trim()))));
  child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'vawe_ui_skills', arguments: { action: 'start' } } })}\n`);
  const sleeper = await pid;
  const exited = new Promise((resolve) => child.once('exit', (code) => resolve(code)));
  child.stdin.end();
  assert.equal(await Promise.race([exited, new Promise((r) => setTimeout(() => r('hung'), 5000))]), 0);
  assert.ok(await goneWithin(sleeper, 5000), `process ${sleeper} still runs`);
});
