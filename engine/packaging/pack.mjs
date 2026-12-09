// node packaging/pack.mjs <platform> <binary> <version> <outdir>
// Writes the npm package folder @vawe/engine-<platform>: package.json (os, cpu) and bin/vawe-engine.
import fs from 'node:fs';
import path from 'node:path';

const PLATFORMS = {
  'darwin-arm64': { os: 'darwin', cpu: 'arm64' },
  'darwin-x64': { os: 'darwin', cpu: 'x64' },
  'linux-x64': { os: 'linux', cpu: 'x64' },
  'linux-arm64': { os: 'linux', cpu: 'arm64' },
};

const [platform, binary, version, outdir] = process.argv.slice(2);
if (!PLATFORMS[platform] || !binary || !version || !outdir) {
  console.error(`usage: pack.mjs <${Object.keys(PLATFORMS).join('|')}> <binary> <version> <outdir>`);
  process.exit(2);
}

const dir = path.join(outdir, `engine-${platform}`);
fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });
fs.copyFileSync(binary, path.join(dir, 'bin', 'vawe-engine'));
fs.chmodSync(path.join(dir, 'bin', 'vawe-engine'), 0o755);
fs.writeFileSync(path.join(dir, 'package.json'), `${JSON.stringify({
  name: `@vawe/engine-${platform}`,
  version,
  description: `The vawe-engine binary for ${platform}`,
  ...PLATFORMS[platform],
  files: ['bin'],
  license: 'UNLICENSED',
  publishConfig: { access: 'public' },
}, null, 2)}\n`);
console.log(dir);
