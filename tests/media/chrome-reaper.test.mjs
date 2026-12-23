// A Chrome whose render process died is killed by the next render; one whose owner lives is left alone.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { reapOrphanBrowsers, unownedChromePids } from '../../harness/lib/render-harness.mjs';
import { killTree } from '../../harness/lib/kill-tree.mjs';

const fakeChrome = () => spawn(process.execPath, ['-e', 'setTimeout(()=>{},60000)', 'puppeteer_dev_chrome_profile-test'], { stdio: 'ignore', detached: true });
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };
const gone = async (pid) => { for (let i = 0; i < 50 && alive(pid); i++) await new Promise((r) => setTimeout(r, 100)); return !alive(pid); };

test('reapOrphanBrowsers kills the Chrome of a dead owner and keeps the Chrome of a live one', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chrome-reap-'));
  const orphan = fakeChrome(), kept = fakeChrome();
  const deadOwner = spawn(process.execPath, ['-e', ''], { stdio: 'ignore' });
  await new Promise((r) => deadOwner.on('exit', r));
  fs.writeFileSync(path.join(dir, String(orphan.pid)), String(deadOwner.pid));
  fs.writeFileSync(path.join(dir, String(kept.pid)), String(process.pid));
  assert.equal(reapOrphanBrowsers(dir, ''), 1);
  assert.ok(await gone(orphan.pid));
  assert.ok(alive(kept.pid));
  assert.deepEqual(fs.readdirSync(dir), [String(kept.pid)]);
  killTree(kept.pid, 'SIGKILL');
  fs.rmSync(dir, { recursive: true });
});

test('unownedChromePids names only a main puppeteer Chrome whose parent is init', () => {
  const ps = [
    '  101     1 /x/Google Chrome for Testing --user-data-dir=/T/puppeteer_dev_chrome_profile-a',
    '  102     1 /x/Google Chrome Helper --type=renderer --user-data-dir=/T/puppeteer_dev_chrome_profile-a',
    '  103  4242 /x/Google Chrome for Testing --user-data-dir=/T/puppeteer_dev_chrome_profile-b',
    '  104     1 /Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  ].join('\n');
  assert.deepEqual(unownedChromePids(ps), [101]);
});
