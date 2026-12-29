// A page open in the Rust engine: `vawe-engine session` as a child process, one JSON line per request and one per answer.
// A page is loaded and settled when open() resolves. The engine ends by itself when this process ends, because its stdin closes.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { engineBin } from './engine-locate.mjs';
import { EXIT, ExitError } from './exit-codes.mjs';

const ENGINE_EXIT_CODES = new Set([EXIT.USAGE, EXIT.CONTRACT, EXIT.IO]);

const HEADLINE = /^the page cannot be drawn faithfully:$|^.* uses \d+ unsupported css propert.* page problem\(s\)/;
const SCRIPT_STACK = /^ +at /;

/** One line per problem in what the engine printed. The headline and the general `fix:` stay only when no line names a problem. */
function problemsIn(said) {
  const lines = said.split('\n').map((l) => l.replace(/^error: /, ''));
  const named = lines.filter((l) => !HEADLINE.test(l) && !SCRIPT_STACK.test(l) && !l.startsWith('fix: '));
  return (named.length ? named : lines).join('\n');
}

/** The error a dead engine leaves: one line per problem it named, with the exit code vawe gives that cause. */
export function engineFailure({ code, signal, stderr }) {
  const said = stderr.trim();
  const how = signal ? `was stopped by ${signal}` : `exited ${code}`;
  return new ExitError(ENGINE_EXIT_CODES.has(code) ? code : EXIT.ENGINE, said ? problemsIn(said) : `vawe-engine ${how} and said nothing`);
}

export class EnginePage {
  #child;
  #dir;
  #waiting = new Map();
  #requests = 0;
  #stderr = '';
  #failure = null;
  #ready;

  /** `scale` is output pixels per CSS pixel. */
  constructor(child, { dir, scale }) {
    this.#child = child;
    this.#dir = dir;
    this.scale = scale;
    this.#ready = new Promise((resolve, reject) => this.#waiting.set('ready', { resolve, reject }));
    child.stdin.on('error', () => {});
    child.stderr.setEncoding('utf8').on('data', (text) => { this.#stderr += text; });
    createInterface({ input: child.stdout }).on('line', (line) => this.#answer(JSON.parse(line)));
    child.on('error', (e) => this.#fail(new ExitError(EXIT.ENGINE, `cannot start vawe-engine: ${e.message}`)));
    child.on('close', (code, signal) => this.#fail(engineFailure({ code, signal, stderr: this.#stderr })));
  }

  /** Opens `pagePath` at `width`x`height` output pixels, seeking as a film of `fps` frames a second. `params` are key=value strings, `init` is script that runs before the page's own. */
  static async open(pagePath, { width, height, aspect, scale = 1, params = [], duration, fps, init = '', root, bin = engineBin() }) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-page-'));
    const args = ['session', path.resolve(pagePath), '--size', `${width}x${height}`, ...params.flatMap((p) => ['--param', p])];
    if (aspect) args.push('--aspect', aspect);
    if (root) args.push('--root', root);
    if (duration !== undefined) args.push('--duration', String(duration));
    if (fps !== undefined) args.push('--fps', String(fps));
    if (init) {
      const file = path.join(dir, 'init.js');
      fs.writeFileSync(file, init);
      args.push('--init', file);
    }
    const page = new EnginePage(spawn(bin, args, { stdio: 'pipe' }), { dir, scale });
    try { await page.#ready; } catch (e) { await page.close(); throw e; }
    return page;
  }

  #answer({ id, ready, value, error }) {
    const key = ready ? 'ready' : id;
    const request = this.#waiting.get(key);
    this.#waiting.delete(key);
    if (error === undefined) request?.resolve(value);
    else request?.reject(new Error(error));
  }

  #fail(failure) {
    this.#failure ??= failure;
    for (const { reject } of this.#waiting.values()) reject(this.#failure);
    this.#waiting.clear();
  }

  #ask(request) {
    if (this.#failure) return Promise.reject(this.#failure);
    const id = ++this.#requests;
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve, reject });
      this.#child.stdin.write(`${JSON.stringify({ id, ...request })}\n`);
    });
  }

  /** What `fn(...args)`, or the expression in a string, gives in the page; a promise is awaited. The answer and the arguments travel as JSON. */
  evaluate(fn, ...args) {
    const code = typeof fn === 'function' ? `(${fn})(${args.map((a) => JSON.stringify(a)).join(',')})` : fn.trim().replace(/;$/, '');
    return this.#ask({ op: 'eval', code });
  }

  /** Moves the film to `seconds`. With `layout` the page may skip drawing pixels: only its boxes and text are read. */
  seek(seconds, { layout = false } = {}) {
    return this.#ask({ op: 'seek', t: seconds, layout });
  }

  /** A PNG of the page as it stands: written to `path`, else returned. `clip` is { x, y, width, height } in CSS pixels; `clear` keeps the ground transparent. */
  async screenshot({ path: file, clip, clear = false } = {}) {
    const out = path.resolve(file ?? path.join(this.#dir, `shot-${this.#requests}.png`));
    const box = clip && [clip.x, clip.y, clip.width, clip.height].map((v) => v * this.scale);
    await this.#ask({ op: 'still', out, clip: box, alpha: clear });
    if (file) return undefined;
    const png = fs.readFileSync(out);
    fs.rmSync(out);
    return png;
  }

  /** Adds a style sheet and returns the call that takes it out again. */
  async addStyle(css) {
    const id = `vawe-tool-style-${++this.#requests}`;
    await this.evaluate((name, text) => {
      const style = document.createElement('style');
      style.id = name;
      style.textContent = text;
      document.head.appendChild(style);
    }, id, css);
    return () => this.evaluate((name) => { document.getElementById(name).remove(); }, id);
  }

  /** { problems, console }: one line per script error, missing file or font, and the page's console calls as [level, text]. */
  errors() {
    return this.#ask({ op: 'errors' });
  }

  async close() {
    if (this.#child.exitCode === null && this.#child.signalCode === null && this.#child.pid) {
      const gone = new Promise((resolve) => { this.#child.once('close', resolve); });
      this.#child.kill();
      await gone;
    }
    fs.rmSync(this.#dir, { recursive: true, force: true });
  }
}
