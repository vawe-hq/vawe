// A fake CLI in a temporary folder, installed the way npm does it: <name>.cmd on Windows, an executable file elsewhere.
// Tests make that folder the only entry on PATH, so they can never start the person's real claude, codex or gemini.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

// The text npm's cmd-shim writes, with node named by its full path because PATH holds nothing else.
const cmdShim = (script) => `@ECHO off\r
GOTO start\r
:find_dp0\r
SET dp0=%~dp0\r
EXIT /b\r
:start\r
SETLOCAL\r
CALL :find_dp0\r
SET "_prog=${process.execPath}"\r
endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%"  "%dp0%\\${script}" %*\r
`;

/**
 * Installs a fake `name` whose body is `then` (module code, run after the call is recorded; `call` is in scope).
 * calls() lists every start as { argv, stdin, files, pid }: files holds the text of each --*-file argument, read while the tool ran.
 */
export function fakeCli(name, then = '', { dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-fake-cli-')) } = {}) {
  const log = path.join(dir, `${name}.calls.jsonl`);
  const script = `${name}.fake.mjs`;
  fs.writeFileSync(path.join(dir, script), `import fs from 'node:fs';
const argv = process.argv.slice(2);
const files = Object.fromEntries(argv.flatMap((a, i) => (/^--.*-file$/.test(a) ? [[a, fs.readFileSync(argv[i + 1], 'utf8')]] : [])));
const stdin = argv.includes('--version') ? '' : fs.readFileSync(0, 'utf8');
const call = { argv, stdin, files, pid: process.pid };
fs.appendFileSync(${JSON.stringify(log)}, JSON.stringify(call) + '\\n');
${then}
`);
  if (process.platform === 'win32') fs.writeFileSync(path.join(dir, `${name}.cmd`), cmdShim(script));
  else fs.writeFileSync(path.join(dir, name), `#!/bin/sh\nexec "${process.execPath}" "${path.join(dir, script)}" "$@"\n`, { mode: 0o755 });
  const calls = () => (fs.existsSync(log) ? fs.readFileSync(log, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)) : []);
  return { dir, calls };
}

/** Runs `fn` with `dir` as the only entry on PATH, then puts PATH back. */
export async function withOnlyPath(dir, fn) {
  const old = process.env.PATH;
  process.env.PATH = dir;
  try { return await fn(); } finally { process.env.PATH = old; }
}

/** Waits up to 10 s for `check` to be truthy and returns its value. */
export async function until(check) {
  for (let i = 0; i < 100 && !check(); i++) await new Promise((r) => setTimeout(r, 100));
  return check();
}
