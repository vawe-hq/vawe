// The one owner of "start a CLI the person installed" (claude, codex, gemini). npm installs a .cmd on Windows, which spawn('codex') does
// not find and only cmd.exe can run. cmd.exe reads its command line as code and stops at a line break, so free text never goes there:
// a prompt goes in `input` (stdin) and other text in a { flag, text } argument. The remaining arguments are escaped.
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { killTree, system32 } from './kill-tree.mjs';

const WINDOWS = process.platform === 'win32';
const STARTABLE = /^\.(com|exe|bat|cmd)$/i;
const BATCH = /\.(bat|cmd)$/i;

// Windows names the variable Path, and a copy of process.env loses its case-blind lookup.
const envValue = (env, name) => env[name] ?? (WINDOWS ? env[Object.keys(env).find((k) => k.toUpperCase() === name)] : undefined) ?? '';

function isExecutableFile(filePath) {
  try {
    if (!fs.statSync(filePath).isFile()) return false;
    fs.accessSync(filePath, fs.constants.X_OK);
    return true;
  } catch {
    return false;
  }
}

/** The full path of the file PATH gives for `cmd`, or null. On Windows only a file that can be started counts (PATHEXT also lists scripts). */
export function findCli(cmd, env = process.env) {
  const exts = WINDOWS ? (envValue(env, 'PATHEXT') || '.EXE;.CMD;.BAT').split(';').filter((e) => STARTABLE.test(e)) : [''];
  for (const dir of envValue(env, 'PATH').split(path.delimiter).filter(Boolean)) {
    for (const ext of exts) {
      const candidate = path.join(dir, `${cmd}${ext}`);
      if (isExecutableFile(candidate)) return candidate;
    }
  }
  return null;
}

/** One argument for a batch file, by the rules of Rust's std::process: in quotes, a quote doubled, and an empty expansion after each % so no %NAME% forms. */
function batchArg(arg) {
  if (/[\r\n\0]/.test(arg)) throw new Error(`a line break cannot be passed to a .cmd tool as an argument: ${JSON.stringify(arg.slice(0, 80))}`);
  return `"${arg.replace(/(\\*)("|$)/g, (_, slashes, quote) => slashes + slashes + quote + quote).replaceAll('%', '%%cd:~,%')}"`;
}

/** What to hand spawn or spawnSync, and the clean-up to run once the tool has ended. */
function launchOf(cmd, args, options) {
  const bin = WINDOWS ? findCli(cmd, options.env) : null;
  if (!bin || !BATCH.test(bin)) {
    return { file: bin ?? cmd, argv: args.flatMap((a) => (a.flag ? [a.flag, a.text] : [a])), options, batch: false, cleanUp: () => {} };
  }
  let dir = null;
  const cleanUp = () => { if (dir) fs.rmSync(dir, { recursive: true, force: true }); };
  const inFile = ({ flag, text }) => {
    dir ??= fs.mkdtempSync(path.join(os.tmpdir(), 'vawe-cli-'));
    const file = path.join(dir, `${flag.replace(/^-+/, '')}.txt`);
    fs.writeFileSync(file, text);
    return [`${flag}-file`, file];
  };
  const line = [bin, ...args.flatMap((a) => (a.flag ? inFile(a) : [a]))].map(batchArg).join(' ');
  // /d: no AutoRun command. /v:OFF: ! is a plain character. /e:ON: batchArg needs %cd:~,%.
  return { file: system32('cmd.exe'), argv: ['/d', '/e:ON', '/v:OFF', '/s', '/c', `"${line}"`], options: { ...options, windowsVerbatimArguments: true, windowsHide: true }, batch: true, cleanUp };
}

// spawnSync has already ended cmd.exe at its timeout, so the tool is found by the parent id it keeps.
function stopOrphans(parentPid) {
  const query = `(Get-CimInstance Win32_Process -Filter 'ParentProcessId=${parentPid}').ProcessId`;
  const r = spawnSync(system32('WindowsPowerShell', 'v1.0', 'powershell.exe'), ['-NoProfile', '-NonInteractive', '-Command', query], { encoding: 'utf8', windowsHide: true });
  for (const pid of String(r.stdout ?? '').match(/\d+/g) ?? []) killTree(pid);
}

/**
 * spawn() for an installed CLI. `input` is written to its stdin, which must be a pipe. An argument is a string, or { flag, text } for free
 * text: `flag text`, and for a .cmd tool `flag-file <file>`, so the tool must have both flags. kill() ends the tool, not only its shell.
 */
export function spawnCli(cmd, args, { input, ...options } = {}) {
  const launch = launchOf(cmd, args, options);
  const child = spawn(launch.file, launch.argv, launch.options);
  child.on('error', launch.cleanUp);
  child.on('close', launch.cleanUp);
  // cmd.exe only waits for the tool, so ending cmd.exe alone leaves the tool running.
  if (launch.batch) child.kill = () => child.exitCode === null && killTree(child.pid);
  if (input !== undefined) {
    child.stdin.on('error', () => { /* the tool ended without reading: its exit code says why */ });
    child.stdin.end(input);
  }
  return child;
}

/** spawnSync() for an installed CLI, with the arguments of spawnCli. A run past `timeout` ends the tool too. */
export function spawnCliSync(cmd, args, options = {}) {
  const launch = launchOf(cmd, args, options);
  try {
    const r = spawnSync(launch.file, launch.argv, launch.options);
    if (launch.batch && r.error?.code === 'ETIMEDOUT') stopOrphans(r.pid);
    return r;
  } finally {
    launch.cleanUp();
  }
}
