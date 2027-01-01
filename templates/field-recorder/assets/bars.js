import * as THREE from 'three';
import { amp, hash } from './wave.js';
import { pic, cover } from './pictures.js';

const cl = (x) => Math.min(1, Math.max(0, x)), pr = (t, a, b) => cl((t - a) / (b - a));
const io = (k) => k < 0.5 ? 4 * k ** 3 : 1 - Math.pow(-2 * k + 2, 3) / 2;
export const fallen = (t, i) => { const at = 27.25 + hash(i, 3) * 0.3; return cl((t - at) / 0.45) ** 2; };
const NX = 32, NY = 18, PX = 216.6, CW = 1920 / NX / PX, CH = 1080 / NY / PX, DEPTH = 0.5;
// [picture, second its wavefront starts crossing]
const PLACES = [['platform', 0, 1.3, 0.75, 0.95], ['market-stall', 25.3], ['forest', 26.0], ['harbour', 26.65]];

// The picture as a wall of square bars: flat it is the photograph, and the sound pushes each bar out of it.
export function buildBars() {
  const scene = new THREE.Scene(), wall = new THREE.Group(); scene.add(wall);
  const mats = PLACES.map(([name]) => {
    const tex = new THREE.Texture(pic(name)); tex.colorSpace = THREE.SRGBColorSpace; tex.needsUpdate = true;
    const front = new THREE.MeshBasicMaterial({ map: tex, toneMapped: false });
    const side = new THREE.MeshBasicMaterial({ map: tex, color: '#5a554e', toneMapped: false });
    return [side, front];
  });
  const crops = PLACES.map(([name, , z, fx, fy]) => { const img = pic(name), c = cover(img, z, fx, fy); return [c.sx / img.naturalWidth, c.sy / img.naturalHeight, c.sw / img.naturalWidth, c.sh / img.naturalHeight]; });
  const cells = [];
  for (let i = 0; i < NX; i++) for (let j = 0; j < NY; j++) {
    const geos = crops.map(([u0, v0, uw, vh]) => {
      const geo = new THREE.BoxGeometry(CW * 1.004, CH * 1.004, DEPTH), uv = geo.attributes.uv;
      for (let k = 0; k < uv.count; k++) uv.setXY(k, u0 + uw * (i + uv.getX(k)) / NX, 1 - v0 - vh * (j + 1 - uv.getY(k)) / NY);
      geo.clearGroups(); geo.addGroup(0, 24, 0); geo.addGroup(24, 6, 1); geo.addGroup(30, 6, 0);
      return geo;
    });
    const mesh = new THREE.Mesh(geos[0], mats[0]); wall.add(mesh);
    cells.push({ mesh, geos, i, j });
  }
  return (t) => {
    const push = io(pr(t, 23.9, 24.45)) * (1 - io(pr(t, 26.9, 27.35))), hit = io(pr(t, 24.82, 25.04)) * Math.exp(-Math.max(0, t - 25.04) * 3);
    const turn = io(pr(t, 24.0, 24.85)) * (1 - io(pr(t, 26.55, 27.4)));
    for (const { mesh, geos, i, j } of cells) {
      let p = 0;
      PLACES.forEach(([, at], n) => { if (n && t > at + i / NX * 0.35 + hash(i, j) * 0.06) p = n; });
      mesh.geometry = geos[p]; mesh.material = mats[p];
      const x = (i + 0.5) * CW - 1920 / PX / 2, y = 1080 / PX / 2 - (j + 0.5) * CH;
      const row = Math.exp(-(((j - NY / 2 + 0.5) / (NY * 0.34)) ** 2));
      const z = push * (amp('train', i / NX, t) * row * 1.7 + hash(i, j) * 0.1 + hit * row * 1.2);
      mesh.position.set(x, y - fallen(t, i) * 7, z - DEPTH / 2);
      mesh.scale.set(1 - push * 0.13, 1 - push * 0.07, 1);
    }
    wall.rotation.set(turn * -0.28, turn * -0.62 + Math.sin(t * 1.3) * 0.03 * turn, turn * 0.05);
    wall.scale.setScalar(1 + turn * 0.16);
    return scene;
  };
}
