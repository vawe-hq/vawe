// Ends a detached child and everything it started. POSIX signals the process group; Windows has no groups
// (process.kill(-pid) throws ESRCH there and the child runs on), so taskkill walks the tree. It cannot ask: /F ends them at once.
import { spawnSync } from 'node:child_process';
import path from 'node:path';

/** A Windows system program by its full path: the PATH of the caller does not have to hold the system folder. */
export const system32 = (...parts) => path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', ...parts);

/** Stops `pid` and its children. False when there was nothing to stop. */
export function killTree(pid, signal = 'SIGTERM') {
  if (process.platform === 'win32') return spawnSync(system32('taskkill.exe'), ['/PID', String(pid), '/T', '/F'], { windowsHide: true }).status === 0;
  try { process.kill(-pid, signal); return true; } catch { return false; }
}
