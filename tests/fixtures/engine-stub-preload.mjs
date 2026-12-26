// Windows cannot start a #!/bin/sh file, so there the fake engine of engine-choice.test.mjs is node itself with this module preloaded.
// A call `node check|render ...` runs the sh body named by VAWE_ENGINE_STUB with the same arguments and exit code; any other node process is left alone.
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const verb = path.basename(process.argv[1] ?? '');
if (process.env.VAWE_ENGINE_STUB && ['check', 'render'].includes(verb)) {
  const r = spawnSync('sh', [process.env.VAWE_ENGINE_STUB, verb, ...process.argv.slice(2)], { stdio: 'inherit' });
  process.exit(r.status ?? 1);
}
