const W = 1920, H = 1080;
export const pic = (name) => [...document.images].find((i) => i.src.endsWith('/' + name + '.webp'));

// Source rectangle that covers the frame, zoomed by z around (fx, fy).
export function cover(img, z = 1, fx = 0.5, fy = 0.5) {
  const s = Math.max(W / img.naturalWidth, H / img.naturalHeight) * z, sw = W / s, sh = H / s;
  return { sx: (img.naturalWidth - sw) * fx, sy: (img.naturalHeight - sh) * fy, sw, sh, s };
}
