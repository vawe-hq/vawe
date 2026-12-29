import { spawnSync } from 'node:child_process';

/** { width, height, pixels } of a PNG buffer: three bytes a pixel, row by row. */
export function decodePng(png) {
  const run = spawnSync('ffmpeg', ['-v', 'error', '-i', '-', '-pix_fmt', 'rgb24', '-f', 'rawvideo', '-'], { input: png, maxBuffer: 1 << 28 });
  if (run.status !== 0) throw new Error(String(run.stderr));
  return { width: png.readUInt32BE(16), height: png.readUInt32BE(20), pixels: run.stdout };
}

/** [r, g, b] of a PNG buffer at each [x, y], given as fractions of its size. */
export function pixelsAt(png, points) {
  const { width, height, pixels } = decodePng(png);
  return points.map(([x, y]) => {
    const at = 3 * (Math.floor(height * y) * width + Math.floor(width * x));
    return [...pixels.subarray(at, at + 3)];
  });
}
