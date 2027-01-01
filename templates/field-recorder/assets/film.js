import * as THREE from 'three';
import '../../../core/engine/page-api.js';
import { buildDevice } from './device.js';
import { buildType } from './type.js';
import { buildBars } from './bars.js';
import { drawPlace, drawLine } from './places.js';
import { amp, hash } from './wave.js';

const W = window.WORDS, $ = (id) => document.getElementById(id);
const cl = (x) => Math.min(1, Math.max(0, x)), mix = (a, b, k) => a + (b - a) * k, pr = (t, a, b) => cl((t - a) / (b - a));
const io = (k) => k < 0.5 ? 4 * k ** 3 : 1 - Math.pow(-2 * k + 2, 3) / 2;
const PX = 216.6;

// Device keys: [second, centre x, centre y, body height in px, rx, ry, rz]
const POSE = [
  [2.7, 760, 1600, 620, 0.5, -3.6, -0.5], [3.7, 850, 640, 590, 0.12, -0.55, -0.1], [5.35, 870, 630, 610, 0.06, -0.25, -0.07],
  [6.0, 1420, 820, 1220, 0.04, 0.42, 0.06], [7.0, 1430, 800, 1260, 0.02, 0.28, 0.05],
  [7.8, 1540, 720, 620, -0.1, -0.52, 0.09], [11.2, 1510, 700, 650, -0.06, -0.3, 0.07],
  [12.0, 400, 660, 650, 0.05, 0.55, -0.1], [15.1, 420, 640, 680, 0.02, 0.34, -0.08],
  [15.9, 1500, 600, 660, 0.06, -0.48, 0.04], [18.6, 1480, 580, 690, 0.02, -0.28, 0.02],
  [19.7, 1500, 720, 400, 0.04, -0.34, -0.04], [22.5, 1490, 712, 415, 0.03, -0.2, -0.03],
  [23.15, 1040, 590, 900, 0, 0, 0], [23.62, 1040, 590, 930, 0, 0.02, 0],
  [24.4, 1610, 790, 520, 0.08, -0.6, 0.12], [27.3, 1590, 780, 540, 0.04, -0.35, 0.08],
  [28.3, 500, 520, 600, 0.06, 0.62, -0.08], [30.6, 490, 520, 650, 0.03, 0.1, -0.04], [33, 490, 515, 690, 0, -0.34, 0.01],
];
function pose(t) {
  let i = 0;
  while (i < POSE.length - 2 && t >= POSE[i + 1][0]) i++;
  const a = POSE[i], b = POSE[i + 1], k = io(pr(t, a[0], b[0]));
  return a.map((v, n) => mix(v, b[n], k));
}

const heard = (t) => t < 7.2 ? ['READY', 'voice'] : t < 11.4 ? [W.rain, 'rain'] : t < 15.4 ? [W.market, 'market'] : t < 18.9 ? [W.forest, 'forest'] : t < 23.4 ? [W.harbour, 'harbour'] : t < 28 ? ['REC', 'train'] : ['SAVED', 'voice'];
function drawScreen(tex, t) {
  const { g, w, h } = tex.userData, [name, kind] = heard(t), rec = t > 7.2 && t < 28;
  g.fillStyle = '#0b0b0a'; g.fillRect(0, 0, w, h);
  g.font = '500 46px Mono'; g.fillStyle = '#e8e3d8'; g.textAlign = 'left'; g.fillText(name.toUpperCase(), 30, 66);
  g.fillStyle = '#ff4b1f'; if (rec && Math.floor(t * 2) % 2 === 0) { g.beginPath(); g.arc(w - 44, 50, 15, 0, 7); g.fill(); }
  g.fillStyle = t >= 23.4 && t < 28 ? '#ff4b1f' : '#e8e3d8';
  for (let i = 0; i < 46; i++) { const v = 6 + amp(kind, i / 46, t) * 190 * (t < 28 ? 1 : 1 - pr(t, 29, 31)); g.fillRect(30 + i * 11, 200 - v / 2, 6, v); }
  g.fillStyle = '#ff4b1f'; g.fillRect(w / 2 - 1, 94, 3, 214);
  const s = t < 7.2 ? 0 : Math.min(t, 28) - 7.2;
  g.fillStyle = '#e8e3d8'; g.font = '500 58px Mono'; g.textAlign = 'center';
  g.fillText(`00:${String(Math.floor(s)).padStart(2, '0')}.${Math.floor(s * 10) % 10}`, w / 2, 372);
  tex.needsUpdate = true;
}

const tiles = Array.from({ length: 4 }, (_, n) => {
  const c = document.createElement('canvas'); c.width = 480; c.height = 270;
  const g = c.getContext('2d'), d = g.createImageData(480, 270);
  for (let i = 0; i < d.data.length; i += 4) { const v = Math.floor(hash(i / 4, n + 1) * 255); d.data.set([v, v, v, 255], i); }
  g.putImageData(d, 0, 0);
  return c;
});
function flicker(t) {
  const g = $('grain').getContext('2d'), f = Math.floor(t * 24);
  for (let i = 0; i < 16; i++) g.drawImage(tiles[(i + f) % 4], (i % 4) * 480, Math.floor(i / 4) * 270);
}

// The roof footage arrives through a slit whose two edges are the rain's own waveform.
function rainWindow(t) {
  const el = $('rain'), on = t >= 6.98 && t < 12.6;
  el.style.visibility = on ? 'visible' : 'hidden';
  if (!on) return;
  const k = io(pr(t, 7.0, 7.75)), pts = (sign, n) => Array.from({ length: 49 }, (_, i) => {
    const x = (sign > 0 ? i : 48 - i) / 48, edge = (amp('rain', x * 0.5 + n, t) - 0.25) * 240 * (1 - k);
    return `${x * 1920}px ${540 - sign * (4 + k * 580 + edge)}px`;
  });
  el.style.clipPath = k >= 1 ? 'none' : `polygon(${[...pts(1, 0), ...pts(-1, 0.5)].join(',')})`;
  const near = t >= 9.5;
  $('raincam').style.transform = `scale(${near ? 2.15 + 0.12 * pr(t, 9.5, 11.9) : 1.22 - 0.1 * pr(t, 7, 9.5)})`;
  $('raincam').style.transformOrigin = near ? '24% 78%' : '55% 62%';
}

let G = null;
const loaded = () => [...document.images].every((i) => i.complete && i.naturalWidth) && document.fonts.check('900 60px Any') && document.fonts.check('500 40px Mono');
function build() {
  const r = new THREE.WebGLRenderer({ canvas: $('gl'), antialias: true, alpha: true, preserveDrawingBuffer: true });
  r.setPixelRatio(1); r.setSize(Math.round(innerWidth * (devicePixelRatio || 1)), Math.round(innerHeight * (devicePixelRatio || 1)), false);
  r.setClearColor(0, 0); r.autoClear = false; r.shadowMap.enabled = true; r.shadowMap.type = THREE.PCFShadowMap;
  r.toneMapping = THREE.ACESFilmicToneMapping; r.toneMappingExposure = 1.05;
  const camera = new THREE.PerspectiveCamera(28, 16 / 9, 0.1, 60); camera.position.z = 10;
  let seed = 11; const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const device = buildDevice(r, W, rnd);
  device.relabel();
  return { r, camera, device, bars: buildBars() };
}

function draw3D(t) {
  G ||= build();
  const { r, camera, device, bars } = G, [, x, y, h, rx, ry, rz] = pose(t);
  r.clear();
  if (t >= 23.62 && t < 27.98) { r.render(bars(t), camera); r.clearDepth(); }
  if (t < 2.7) return;
  const s = h / (2.5 * PX), float = Math.sin(t * 1.7) * 0.018;
  device.dev.position.set((x - 960) / PX, (540 - y) / PX + float, 0);
  device.dev.rotation.set(rx + Math.sin(t * 1.1) * 0.012, ry + Math.sin(t * 0.8) * 0.03, rz);
  device.dev.scale.setScalar(s);
  device.wall.position.z = -0.55 * s - 0.3;
  device.wall.visible = t < 23.62 || t >= 27.98;
  device.cord.rotation.z = Math.sin(t * 2.1) * 0.06 + Math.exp(-Math.max(0, t - 4) * 1.6) * Math.sin(t * 9) * 0.3 * (t > 3.4 ? 1 : 0);
  device.gain.rotation.y = io(pr(t, 4.3, 5.1)) * 2.4 + io(pr(t, 6.2, 6.8)) * 1.6 + t * 0.12;
  device.level.rotation.y = -io(pr(t, 4.6, 5.3)) * 2;
  const press = pr(t, 23.34, 23.42) - pr(t, 23.6, 23.8) * 0.6;
  device.button.position.z = 0.33 - press * 0.038;
  device.glow.emissiveIntensity = press * 0.9;
  drawScreen(device.screen, t);
  r.render(device.scene, camera);
}

const type = buildType(W);
function frame(t) {
  $('st').style.transform = `scale(${innerWidth / 1920})`;
  type(t);
  rainWindow(t);
  $('shade').style.visibility = (t >= 7.7 && t < 9.5) || (t >= 11.9 && t < 18.72) || (t >= 24.7 && t < 27.4) ? 'visible' : 'hidden';
  $('gl').style.filter = t > 7.2 && t < 23 ? 'drop-shadow(0 26px 34px rgba(0,0,0,.45))' : 'none';
  if (vawe.layoutSeek || !loaded()) return;
  drawPlace($('place').getContext('2d'), t);
  draw3D(t);
  drawLine($('line').getContext('2d'), t);
  flicker(t);
}
vawe.onFrame(frame);
