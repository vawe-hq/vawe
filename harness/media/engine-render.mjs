// Runs one render on the engine that --engine picked. argv[2] is the plan built by harness/cli/engine.mjs `renderStep`.
// Exit codes pass through: the vawe-engine binary uses the numbers of harness/lib/exit-codes.mjs.
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { EXIT } from '../lib/exit-codes.mjs';
import { decideEngine, engineBin } from '../cli/engine.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');

export function probeEngine(bin, page) {
  const r = spawnSync(bin, ['check', page], { encoding: 'utf8' });
  if (r.error?.code === 'ENOENT') return { missing: true, status: null, output: '' };
  return { missing: false, status: r.status, output: `${r.stdout ?? ''}${r.stderr ?? ''}` };
}

function main() {
  const plan = JSON.parse(process.argv[2]);
  const bin = engineBin();
  const decision = decideEngine({ mode: plan.mode, blockers: plan.blockers, probe: () => probeEngine(bin, plan.page) });
  if (decision.use === 'refuse') {
    console.error(`vawe: ${decision.line}`);
    process.exit(EXIT.USAGE);
  }
  if (decision.line) console.log(decision.line);
  const run = decision.use === 'native'
    ? spawnSync(bin, plan.native, { stdio: 'inherit' })
    : spawnSync(process.execPath, [path.join(ROOT, plan.chrome.script), ...plan.chrome.args], { stdio: 'inherit' });
  process.exit(run.status ?? EXIT.ERROR);
}

if (import.meta.url === `file://${process.argv[1]}`) main();
