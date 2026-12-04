// A small MCP server over stdio: newline-delimited JSON-RPC 2.0, tools only.
// Spec: https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle (initialize, ping),
// .../server/tools (tools/list, tools/call, error handling), .../basic/transports (stdio framing).
// stdout carries protocol messages only; every log line goes to stderr.
import readline from 'node:readline';

// Newest first. The 2026-07-28 revision drops `initialize`; clients of it probe `server/discover`, get -32601 and fall back.
export const PROTOCOL_VERSIONS = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];

export const PARSE_ERROR = -32700;
export const INVALID_REQUEST = -32600;
export const METHOD_NOT_FOUND = -32601;
export const INVALID_PARAMS = -32602;
export const INTERNAL_ERROR = -32603;

const isObject = (v) => typeof v === 'object' && v !== null && !Array.isArray(v);
const rpcError = (id, code, message) => ({ jsonrpc: '2.0', id, error: { code, message } });
const rpcResult = (id, result) => ({ jsonrpc: '2.0', id, result });

const TYPE_CHECKS = {
  string: (v) => typeof v === 'string',
  number: (v) => typeof v === 'number' && Number.isFinite(v),
  integer: (v) => Number.isInteger(v),
  boolean: (v) => typeof v === 'boolean',
  array: Array.isArray,
  object: isObject,
};

/** The first way `value` breaks `schema` as "<path>: <why>", or null. Covers type, enum, pattern, minimum, minItems, items, properties and required. */
export function validate(value, schema, at = 'arguments') {
  if (schema.type && !TYPE_CHECKS[schema.type](value)) return `${at}: expected ${schema.type}`;
  if (schema.enum && !schema.enum.includes(value)) return `${at}: expected one of ${schema.enum.map((e) => JSON.stringify(e)).join(', ')}`;
  if (schema.pattern && !new RegExp(schema.pattern).test(value)) return `${at}: does not match ${schema.pattern}`;
  if (schema.minimum !== undefined && value < schema.minimum) return `${at}: must be at least ${schema.minimum}`;
  if (schema.minItems !== undefined && value.length < schema.minItems) return `${at}: needs at least ${schema.minItems} item(s)`;
  if (schema.items) {
    for (const [i, item] of value.entries()) {
      const bad = validate(item, schema.items, `${at}[${i}]`);
      if (bad) return bad;
    }
  }
  if (schema.type === 'object') return validateObject(value, schema, at);
  return null;
}

function validateObject(value, schema, at) {
  for (const key of schema.required ?? []) {
    if (value[key] === undefined) return `${at}.${key}: required`;
  }
  for (const [key, sub] of Object.entries(schema.properties ?? {})) {
    if (value[key] === undefined) continue;
    const bad = validate(value[key], sub, `${at}.${key}`);
    if (bad) return bad;
  }
  return null;
}

const toolText = (text) => ({ content: [{ type: 'text', text }], isError: true });

export class StdioMcpServer {
  #tools = new Map();

  constructor({ name, version }) {
    this.info = { name, version };
  }

  /** Adds a tool. `inputSchema` is a JSON Schema object; `handler(args)` returns `{ content, isError? }`. */
  registerTool(name, { description, inputSchema }, handler) {
    this.#tools.set(name, { name, description, inputSchema, handler });
  }

  listTools() {
    return [...this.#tools.values()].map(({ name, description, inputSchema }) => ({ name, description, inputSchema }));
  }

  /** Runs one tool. Bad arguments and a throwing handler come back as `isError` results so the model can retry; an unknown name returns null. */
  async callTool(name, args = {}) {
    const tool = this.#tools.get(name);
    if (!tool) return null;
    const bad = validate(args, tool.inputSchema);
    if (bad) return toolText(`Invalid arguments for tool ${name}: ${bad}`);
    try {
      return await tool.handler(args);
    } catch (err) {
      return toolText(err instanceof Error ? err.message : String(err));
    }
  }

  /** The JSON-RPC response for one parsed message, or undefined when none is due (a notification or a client response). */
  async handle(message) {
    if (!isObject(message) || message.jsonrpc !== '2.0') return rpcError(null, INVALID_REQUEST, 'not a JSON-RPC 2.0 message');
    const { id, method, params } = message;
    const isRequest = id !== undefined && id !== null;
    if (typeof method !== 'string') return isRequest && ('result' in message || 'error' in message) ? undefined : rpcError(isRequest ? id : null, INVALID_REQUEST, 'method must be a string');
    if (!isRequest) return undefined;
    if (typeof id !== 'string' && typeof id !== 'number') return rpcError(null, INVALID_REQUEST, 'id must be a string or a number');
    if (params !== undefined && !isObject(params)) return rpcError(id, INVALID_PARAMS, 'params must be an object');
    return this.#dispatch(id, method, params ?? {});
  }

  async #dispatch(id, method, params) {
    switch (method) {
      case 'initialize': return this.#initialize(id, params);
      case 'ping': return rpcResult(id, {});
      case 'tools/list': return rpcResult(id, { tools: this.listTools() });
      case 'tools/call': return this.#call(id, params);
      default: return rpcError(id, METHOD_NOT_FOUND, `method not found: ${method}`);
    }
  }

  #initialize(id, params) {
    if (typeof params.protocolVersion !== 'string') return rpcError(id, INVALID_PARAMS, 'protocolVersion must be a string');
    const protocolVersion = PROTOCOL_VERSIONS.includes(params.protocolVersion) ? params.protocolVersion : PROTOCOL_VERSIONS[0];
    return rpcResult(id, { protocolVersion, capabilities: { tools: { listChanged: false } }, serverInfo: this.info });
  }

  async #call(id, params) {
    if (typeof params.name !== 'string') return rpcError(id, INVALID_PARAMS, 'name must be a string');
    if (params.arguments !== undefined && !isObject(params.arguments)) return rpcError(id, INVALID_PARAMS, 'arguments must be an object');
    const result = await this.callTool(params.name, params.arguments);
    return result ? rpcResult(id, result) : rpcError(id, INVALID_PARAMS, `unknown tool: ${params.name}`);
  }

  /** Reads one JSON-RPC message per line from `input` and writes each response as one line to `output`. Resolves when `input` ends and every reply is written. */
  async serve({ input = process.stdin, output = process.stdout } = {}) {
    const pending = new Set();
    const send = (message) => output.write(`${JSON.stringify(message)}\n`);
    const onLine = async (line) => {
      if (!line.trim()) return;
      let message;
      try {
        message = JSON.parse(line);
      } catch {
        send(rpcError(null, PARSE_ERROR, 'parse error'));
        return;
      }
      try {
        const response = await this.handle(message);
        if (response) send(response);
      } catch (err) {
        process.stderr.write(`vawe-mcp: ${err.stack ?? err}\n`);
        send(rpcError(message?.id ?? null, INTERNAL_ERROR, 'internal error'));
      }
    };
    for await (const line of readline.createInterface({ input, crlfDelay: Infinity })) {
      const task = onLine(line).finally(() => pending.delete(task));
      pending.add(task);
    }
    await Promise.all(pending);
  }
}
