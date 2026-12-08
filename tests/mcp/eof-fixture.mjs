// A server whose vawe_ui_skills call hangs on a child process: for the test that closing stdin ends the server and its children.
import { spawn } from 'node:child_process';
import { serve } from '../../harness/mcp/server.mjs';

const slow = async () => {
  const child = spawn('sleep', ['60'], { stdio: 'ignore' });
  process.on('exit', () => child.kill());
  process.stderr.write(`${child.pid}\n`);
  await new Promise(() => {});
};

await serve({ runUiSkills: slow });
