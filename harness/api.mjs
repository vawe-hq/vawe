// The Node API: render a page from a script or a workflow without a shell.
//   import { render } from '@vawe/cli/api';
//   const result = await render({ page: 'films/my-film/page.html', data: 'rows/42.json' });
// It runs `bin/vawe dev|ship --json` and returns that line as an object, so it fails and warns exactly as the CLI does.
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { EXIT } from './lib/exit-codes.mjs';

const BIN = fileURLToPath(new URL('../bin/vawe', import.meta.url));

/**
 * @typedef {object} RenderOptions
 * @property {string} page The page, `films/<name>/page.html`, relative to `cwd`.
 * @property {string} [out] Output file; the default name comes from the page, aspect and data.
 * @property {string} [data] A JSON file the page reads as `window.VAWE_DATA`.
 * @property {string} [aspect] A W:H ratio of whole numbers, or `all` with `final`.
 * @property {boolean} [final] A final render (verb `ship`, waited for): set `VAWE_UNATTENDED=1` in `env` for a job with no reviewer. Default is a draft (`dev`).
 * @property {string} [cwd] The directory the page path is relative to. Default: the current directory.
 * @property {Record<string, string>} [env] Extra environment for the render.
 */

/**
 * @typedef {object} RenderResult The `--json` line of the verb.
 * @property {boolean} ok
 * @property {string} verb `dev` or `ship`.
 * @property {string} [page]
 * @property {string} [out] Absolute path of the video.
 * @property {number} exitCode 0 to 6, see harness/lib/exit-codes.mjs.
 * @property {string | null} reason
 * @property {number} durationSec
 * @property {number} [frames]
 * @property {string[]} warnings
 * @property {string} [next]
 */

/** The `bin/vawe` argv for `options`. */
export function renderArgv({ page, out, data, aspect, final = false }) {
  if (!page) throw new TypeError('render: page is required');
  const flags = [...(out ? ['--out', out] : []), ...(data ? ['--data', data] : []), ...(aspect ? ['--aspect', aspect] : [])];
  return final ? ['ship', page, '--wait', ...flags, '--json'] : ['dev', page, '--no-judge', ...flags, '--json'];
}

/** Runs bin/vawe in a child process and collects its output. */
export function execVawe(argv, { cwd, env }) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [BIN, ...argv], { cwd, env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (d) => { stdout += d; });
    child.stderr.on('data', (d) => { stderr += d; });
    child.on('error', (e) => resolve({ code: EXIT.ERROR, stdout, stderr: `${stderr}${e.message}` }));
    child.on('close', (code) => resolve({ code: code ?? EXIT.ERROR, stdout, stderr }));
  });
}

const lastJsonLine = (text) => {
  for (const line of text.split('\n').reverse()) {
    if (!line.startsWith('{')) continue;
    try { return JSON.parse(line); } catch { /* not the result line: keep looking */ }
  }
  return null;
};

/**
 * Renders one page and resolves with the result; it never rejects for a failed render and never exits the process.
 * @param {RenderOptions} options
 * @param {{ exec?: typeof execVawe }} [hooks] `exec` replaces the child process, for tests.
 * @returns {Promise<RenderResult>}
 */
export async function render(options, { exec = execVawe } = {}) {
  const argv = renderArgv(options);
  const { code, stdout, stderr } = await exec(argv, { cwd: options.cwd ?? process.cwd(), env: options.env ?? {} });
  const result = lastJsonLine(stdout);
  if (result) return result;
  const reason = stderr.trim().split('\n').pop() || `vawe ${argv[0]} printed no result line`;
  return { ok: false, verb: argv[0], page: options.page, exitCode: code || EXIT.ERROR, reason, durationSec: 0, warnings: [] };
}
