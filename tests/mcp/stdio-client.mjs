// A minimal MCP client for tests: spawns a stdio server and speaks newline-delimited JSON-RPC to it.
import { spawn } from 'node:child_process';
import readline from 'node:readline';

export class StdioClient {
  #child;
  #nextId = 1;
  #waiting = new Map();

  constructor(command, args, options = {}) {
    this.#child = spawn(command, args, { stdio: ['pipe', 'pipe', 'ignore'], ...options });
    readline.createInterface({ input: this.#child.stdout }).on('line', (line) => {
      const message = JSON.parse(line);
      this.#waiting.get(message.id)?.(message);
      this.#waiting.delete(message.id);
    });
  }

  send(message) {
    this.#child.stdin.write(`${JSON.stringify(message)}\n`);
  }

  sendRaw(line) {
    this.#child.stdin.write(`${line}\n`);
  }

  /** The whole JSON-RPC response (result or error) to one request. */
  request(method, params, id = this.#nextId++) {
    return new Promise((resolve) => {
      this.#waiting.set(id, resolve);
      this.send({ jsonrpc: '2.0', id, method, ...(params !== undefined && { params }) });
    });
  }

  /** The first response with the given id, for a request sent by hand with sendRaw. */
  responseTo(id) {
    return new Promise((resolve) => this.#waiting.set(id, resolve));
  }

  async rpc(method, params) {
    const response = await this.request(method, params);
    if (response.error) throw new Error(`${method}: ${response.error.message}`);
    return response.result;
  }

  async connect() {
    const init = await this.rpc('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo: { name: 'test', version: '1' } });
    this.send({ jsonrpc: '2.0', method: 'notifications/initialized' });
    return init;
  }

  listTools() {
    return this.rpc('tools/list');
  }

  callTool({ name, arguments: args }) {
    return this.rpc('tools/call', { name, arguments: args });
  }

  async close() {
    this.#child.stdin.end();
    await new Promise((resolve) => this.#child.once('exit', resolve));
  }
}
