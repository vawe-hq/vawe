// A film as a looping animated webp, for places that play an image and no video, such as a GitHub README.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { ffmpegOrDie } from '../lib/scratch.mjs';
import { EXIT, fail } from '../lib/exit-codes.mjs';

const ENCODER = 'libwebp_anim';
const [input, out, width = '850', fps = '15'] = process.argv.slice(2);

const encoders = spawnSync('ffmpeg', ['-hide_banner', '-encoders'], { encoding: 'utf8' });
if (encoders.error) fail(EXIT.ERROR, `loop: could not run ffmpeg (${encoders.error.message}); run bin/vawe-dev doctor`);
if (!encoders.stdout.includes(ENCODER)) fail(EXIT.ERROR, `loop: this ffmpeg has no ${ENCODER} encoder; install an ffmpeg built with libwebp`);

// ffmpeg writes beside the target, so a failed run leaves an earlier file as it was.
const part = `${out}.${process.pid}.part.webp`;
fs.mkdirSync(path.dirname(path.resolve(out)), { recursive: true });
try {
  ffmpegOrDie(['-v', 'error', '-y', '-i', input, '-an', '-vf', `fps=${fps},scale=${width}:-2:flags=lanczos`,
    '-c:v', ENCODER, '-quality', '85', '-compression_level', '3', '-loop', '0', part], part, 'loop');
  fs.renameSync(part, out);
} finally {
  fs.rmSync(part, { force: true });
}
console.log(`wrote ${out}: ${width} px wide, ${fps} fps, ${(fs.statSync(out).size / 1e6).toFixed(2)} MB`);
