import * as THREE from 'three';
import { RoundedBoxGeometry } from './RoundedBoxGeometry.js';

const std = (color, roughness, metalness = 0, extra = {}) => new THREE.MeshStandardMaterial({ color, roughness, metalness, ...extra });
const box = (w, h, d, r) => new RoundedBoxGeometry(w, h, d, 5, r);
const cyl = (r, h, n = 48) => new THREE.CylinderGeometry(r, r, h, n);
const add = (parent, geo, mat, x = 0, y = 0, z = 0) => {
  const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); m.castShadow = true; m.receiveShadow = true; parent.add(m); return m;
};
const canvasTex = (w, h, draw) => {
  const c = document.createElement('canvas'); c.width = w; c.height = h;
  const g = c.getContext('2d'); draw(g, w, h);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8; t.userData = { g, w, h };
  return t;
};

function light(renderer, scene) {
  const room = new THREE.Scene(), cube = new THREE.BoxGeometry();
  for (const [color, k, pos, size] of [
    ['#8d877d', 0.5, [0, 0, 0], [20, 20, 20]],
    ['#ffffff', 4.5, [-5, 6, 6], [6, 5, 0.1]],
    ['#fff3e4', 2.2, [9.5, 1, 2], [0.1, 9, 2]],
    ['#dfe8ff', 1.4, [-9.5, -1, -2], [0.1, 7, 3]],
    ['#ffffff', 2.5, [0, 9.5, 0], [8, 0.1, 5]],
  ]) {
    const m = new THREE.Mesh(cube, new THREE.MeshBasicMaterial({ color: new THREE.Color(color).multiplyScalar(k), side: THREE.DoubleSide }));
    m.position.set(...pos); m.scale.set(...size); room.add(m);
  }
  scene.environment = new THREE.PMREMGenerator(renderer).fromScene(room, 0.02).texture;
  scene.environmentIntensity = 0.75;
  const key = new THREE.DirectionalLight('#fff6e8', 2.4); key.position.set(-4, 6, 8); key.castShadow = true;
  key.shadow.mapSize.set(2048, 2048); key.shadow.radius = 5; key.shadow.bias = -0.0005; key.shadow.normalBias = 0.02;
  Object.assign(key.shadow.camera, { left: -7, right: 7, top: 7, bottom: -7, near: 1, far: 30 });
  const rim = new THREE.DirectionalLight('#ffffff', 2.2); rim.position.set(6, 2, -5);
  scene.add(key, rim, new THREE.HemisphereLight('#ffffff', '#8a8276', 0.35));
}

function materials(rnd) {
  const brushed = canvasTex(512, 512, (g, w, h) => {
    g.fillStyle = '#c9c4b8'; g.fillRect(0, 0, w, h);
    for (let i = 0; i < 2600; i++) { g.fillStyle = rnd() > 0.5 ? 'rgba(255,255,255,.10)' : 'rgba(60,50,40,.08)'; g.fillRect(rnd() * w - 60, rnd() * h, 40 + rnd() * 160, 1); }
  });
  return {
    graphite: std('#34322f', 0.42, 0.75), dark: std('#121110', 0.55, 0.3), silver: std('#e4e0d8', 0.28, 0.95),
    face: std('#ffffff', 0.38, 0.55, { map: brushed }), red: new THREE.MeshPhysicalMaterial({ color: '#ff3d12', roughness: 0.3, clearcoat: 1, emissive: '#ff2a00', emissiveIntensity: 0 }),
  };
}

function drawLabel(g, w, h, words) {
  g.clearRect(0, 0, w, h); g.fillStyle = '#14120f';
  g.textAlign = 'left'; g.font = '900 78px Any'; g.fillText(words.maker.toUpperCase(), 14, 88);
  g.textAlign = 'right'; g.font = '500 44px Mono'; g.fillText(words.model, w - 14, 88);
}

function front(body, m, words) {
  add(body, box(1.6, 2.5, 0.5, 0.17), m.graphite);
  add(body, box(1.46, 1.24, 0.06, 0.028), m.face, 0, -0.52, 0.245);
  add(body, box(1.46, 1.08, 0.04, 0.019), std('#0a0a09', 0.12, 0.2), 0, 0.64, 0.252);
  const screen = canvasTex(560, 400, () => {});
  add(body, new THREE.PlaneGeometry(1.34, 0.957), new THREE.MeshBasicMaterial({ map: screen, toneMapped: false }), 0, 0.64, 0.2735).castShadow = false;
  const label = canvasTex(730, 120, (g, w, h) => drawLabel(g, w, h, words));
  add(body, new THREE.PlaneGeometry(1.32, 0.217), std('#ffffff', 0.5, 0.2, { map: label, transparent: true }), 0, -0.05, 0.2765).castShadow = false;
  const relabel = () => { const { g, w, h } = label.userData; drawLabel(g, w, h, words); label.needsUpdate = true; };
  return { screen, relabel };
}

function grille(body, m) {
  const holes = new THREE.InstancedMesh(cyl(0.027, 0.02, 14), m.dark, 100), M = new THREE.Matrix4();
  const q = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(1, 0, 0), Math.PI / 2), one = new THREE.Vector3(1, 1, 1);
  let n = 0;
  for (let r = 0; r < 11; r++) for (let c = 0; c < 10; c++) {
    const x = -0.63 + c * 0.072 + (r % 2) * 0.036, y = -0.29 - r * 0.066;
    if (Math.hypot((x + 0.33) / 0.36, (y + 0.6) / 0.34) > 1) continue;
    M.compose(new THREE.Vector3(x, y, 0.272), q, one); holes.setMatrixAt(n++, M);
  }
  holes.count = n; body.add(holes);
}

function buttons(body, m) {
  add(body, cyl(0.29, 0.07), m.silver, 0.36, -0.62, 0.29).rotation.x = Math.PI / 2;
  const button = add(body, cyl(0.215, 0.12), m.red, 0.36, -0.62, 0.33); button.rotation.x = Math.PI / 2;
  for (const x of [-0.42, -0.14, 0.14, 0.42]) add(body, box(0.2, 0.08, 0.06, 0.028), m.graphite, x, -1.06, 0.285);
  return button;
}

function knob(body, m, r, h, x, y) {
  const g = new THREE.Group(); g.position.set(x, y, 0); g.rotation.z = Math.PI / 2; body.add(g);
  const spin = new THREE.Group(); g.add(spin);
  add(spin, cyl(r * 0.9, h), m.silver);
  for (let i = 0; i < 36; i++) {
    const a = i / 36 * Math.PI * 2;
    add(spin, box(0.03, h * 0.94, 0.045, 0.012), m.silver, Math.cos(a) * r * 0.91, 0, Math.sin(a) * r * 0.91).rotation.y = -a;
  }
  for (const s of [-1, 1]) add(spin, box(0.035, 0.02, r * 0.8, 0.008), m.red, 0, s * (h / 2 + 0.005), r * 0.4);
  return spin;
}

function capsules(body, m) {
  const mesh = canvasTex(256, 256, (g, w) => {
    g.fillStyle = '#6d6a64'; g.fillRect(0, 0, w, w); g.fillStyle = '#121110';
    for (let y = 0; y < w; y += 12) for (let x = 0; x < w; x += 12) { g.beginPath(); g.arc(x + (y % 24 ? 6 : 0), y, 4.2, 0, 7); g.fill(); }
  });
  mesh.wrapS = mesh.wrapT = THREE.RepeatWrapping; mesh.repeat.set(3, 1.4);
  const grid = std('#ffffff', 0.35, 0.8, { map: mesh });
  for (const s of [-1, 1]) {
    const mic = new THREE.Group(); mic.position.set(s * 0.34, 1.22, 0); mic.rotation.z = -s * 0.5; body.add(mic);
    add(mic, cyl(0.17, 0.2), m.dark, 0, 0.1, 0);
    add(mic, cyl(0.235, 0.07), m.silver, 0, 0.23, 0);
    add(mic, cyl(0.22, 0.26), grid, 0, 0.39, 0);
    add(mic, new THREE.SphereGeometry(0.22, 40, 16, 0, Math.PI * 2, 0, Math.PI / 2), grid, 0, 0.52, 0);
  }
}

function wrist(body, m) {
  const braid = canvasTex(64, 64, (g, w) => {
    g.fillStyle = '#e8481f'; g.fillRect(0, 0, w, w); g.strokeStyle = '#7d2008'; g.lineWidth = 9;
    for (let i = -w; i < w * 2; i += 22) { g.beginPath(); g.moveTo(i, 0); g.lineTo(i + w / 2, w / 2); g.lineTo(i, w); g.stroke(); }
  });
  braid.wrapS = braid.wrapT = THREE.RepeatWrapping; braid.repeat.set(70, 1);
  const cord = new THREE.Group(); cord.position.set(-0.62, -1.18, -0.05); body.add(cord);
  const loop = new THREE.CatmullRomCurve3([[0, 0, 0], [-0.3, -0.32, 0.05], [-0.62, -0.95, 0.1], [-0.6, -1.65, 0.05], [-0.2, -1.9, 0], [0.08, -1.55, -0.05], [-0.08, -0.85, -0.05], [-0.12, -0.35, -0.05], [0.04, -0.02, 0]].map((p) => new THREE.Vector3(...p)));
  add(cord, new THREE.TubeGeometry(loop, 260, 0.038, 12), std('#ffffff', 0.75, 0, { map: braid }));
  add(cord, box(0.13, 0.22, 0.13, 0.04), m.silver, -0.62, -1.28, 0.08);
  add(cord, new THREE.TorusGeometry(0.09, 0.025, 12, 32), m.silver);
  return cord;
}

// Body units: 1.6 wide, 2.5 tall (3.05 with the capsules), front face at z = +0.25.
export function buildDevice(renderer, words, rnd) {
  const scene = new THREE.Scene();
  light(renderer, scene);
  const m = materials(rnd);
  const dev = new THREE.Group(); scene.add(dev);
  const body = new THREE.Group(); body.position.y = -0.22; dev.add(body);
  const { screen, relabel } = front(body, m, words);
  grille(body, m);
  const button = buttons(body, m);
  const gain = knob(body, m, 0.25, 0.17, 0.87, 0.52), level = knob(body, m, 0.17, 0.13, -0.855, -0.1);
  capsules(body, m);
  const cord = wrist(body, m);
  const wall = add(scene, new THREE.PlaneGeometry(40, 30), new THREE.ShadowMaterial({ opacity: 0.22 }), 0, 0, -1.6);
  wall.castShadow = false;
  return { scene, dev, body, cord, gain, level, button, glow: m.red, screen, wall, relabel };
}
