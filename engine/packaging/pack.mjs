// node packaging/pack.mjs <platform> <binary> <version> <outdir> --third-party <THIRD-PARTY.md> [--angle <dir>]
// Writes the npm package folder @vawe/engine-<platform>. darwin-arm64 needs --angle: the folder engine/scripts/build-angle.sh
// installs, with the ANGLE license beside it as LICENSE-ANGLE. The engine loads ANGLE from the folder of its binary.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { PLATFORMS } from './platforms.mjs';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const ANGLE_FILES = ['libEGL.dylib', 'libGLESv2.dylib', 'REVISION'];

const angleRevision = () => /ANGLE_REVISION: &str = "([0-9a-f]{40})"/.exec(fs.readFileSync(path.join(ROOT, 'crates/ve-js/src/webgl.rs'), 'utf8'))[1];

const { positionals, values } = parseArgs({ allowPositionals: true, options: { angle: { type: 'string' }, 'third-party': { type: 'string' } } });
const [platform, binary, version, outdir] = positionals;
if (!PLATFORMS[platform] || !binary || !version || !outdir || !values['third-party']) {
  console.error(`usage: pack.mjs <${Object.keys(PLATFORMS).join('|')}> <binary> <version> <outdir> --third-party <file> [--angle <dir>]`);
  process.exit(2);
}
if (platform === 'darwin-arm64' && !values.angle) {
  console.error('pack.mjs: darwin-arm64 needs --angle <dir>, or its WebGL pages are refused');
  process.exit(2);
}
if (values.angle && !fs.readFileSync(path.join(values.angle, 'REVISION'), 'utf8').split(/[^0-9a-zA-Z]+/).includes(angleRevision())) {
  console.error(`pack.mjs: ${values.angle}/REVISION does not name ${angleRevision()}, the ANGLE this engine loads`);
  process.exit(1);
}

const dir = path.join(outdir, `engine-${platform}`);
const bin = path.join(dir, 'bin');
fs.rmSync(dir, { recursive: true, force: true });
fs.mkdirSync(bin, { recursive: true });
fs.copyFileSync(binary, path.join(bin, 'vawe-engine'));
fs.chmodSync(path.join(bin, 'vawe-engine'), 0o755);
if (values.angle) {
  for (const f of ANGLE_FILES) fs.copyFileSync(path.join(values.angle, f), path.join(bin, f));
  fs.copyFileSync(path.join(values.angle, 'LICENSE-ANGLE'), path.join(dir, 'LICENSE-ANGLE'));
}
for (const f of ['LICENSE', 'NOTICE']) fs.copyFileSync(path.join(ROOT, f), path.join(dir, f));
fs.copyFileSync(values['third-party'], path.join(dir, 'THIRD-PARTY.md'));
fs.writeFileSync(path.join(dir, 'README.md'), `# @vawe/engine-${platform}\n\nThe native renderer of [vawe](https://github.com/vawe-hq/vawe) for ${platform}. Install \`@vawe/cli\`, not this package.\n`);
fs.writeFileSync(path.join(dir, 'package.json'), `${JSON.stringify({
  name: `@vawe/engine-${platform}`,
  version,
  description: `The vawe-engine binary for ${platform}`,
  ...PLATFORMS[platform],
  files: ['bin', 'NOTICE', 'THIRD-PARTY.md', 'LICENSE-ANGLE'],
  license: 'Apache-2.0',
  repository: { type: 'git', url: 'git+https://github.com/vawe-hq/vawe.git', directory: 'engine' },
  publishConfig: { access: 'public' },
}, null, 2)}\n`);
console.log(dir);
