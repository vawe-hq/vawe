import * as THREE from 'three';
import { RoundedBoxGeometry } from './RoundedBoxGeometry.js';

const clamp = (x) => Math.min(1, Math.max(0, x));
const mix = (a, b, k) => a + (b - a) * k;
const prog = (t, a, b) => clamp((t - a) / (b - a));
const inOut = (k) => k * k * k * (k * (k * 6 - 15) + 10);
const out = (k) => 1 - Math.pow(1 - k, 4);
const back = (k) => 1 + 2.2 * Math.pow(k - 1, 3) + 1.2 * Math.pow(k - 1, 2);

const std = (color, roughness = 0.6, extra = {}) => new THREE.MeshStandardMaterial({ color, roughness, ...extra });
const rbox = (w, h, d, r = 0.05) => new RoundedBoxGeometry(w, h, d, 4, r);
const canvasTex = (w, h, draw) => {
  const c = document.createElement('canvas'); c.width = w; c.height = h; const g = c.getContext('2d'); draw(g, w, h);
  const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; t.anisotropy = 8; t.userData = { g, w, h, draw }; return t;
};
const halftone = (g, w, h, c) => { g.fillStyle = c; for (let y = 0; y < h; y += 13) for (let x = 0; x < w; x += 13) { g.beginPath(); g.arc(x + (y % 26 ? 6 : 0), y, 5.6 * (y / h), 0, 7); g.fill(); } };
const star = (g, [cx, cy], R, r, n, c) => { g.fillStyle = c; g.beginPath(); for (let i = 0; i < n * 2; i++) { const a = i * Math.PI / n - Math.PI / 2, q = i % 2 ? r : R; g.lineTo(cx + Math.cos(a) * q, cy + Math.sin(a) * q); } g.fill(); };
const drawScreen = (g, w, h, k = 0) => {
  g.fillStyle = '#2440f5'; g.fillRect(0, 0, w, h); g.fillStyle = 'rgba(255,255,255,.10)'; for (let x = 0; x < w; x += 32) for (let y = 0; y < h; y += 32) if ((x + y) % 64) g.fillRect(x, y, 32, 32);
  g.fillStyle = '#ffd3e5'; g.fillRect(64, 48, w - 128, h - 96); g.fillStyle = '#ff3f8e'; g.fillRect(64, 48, w - 128, 42);
  g.fillStyle = '#fff'; g.font = 'bold 27px monospace'; g.fillText(window.WORDS.name, 80, 78); g.fillRect(w - 98, 57, 24, 24);
  const rows = ['..1...1..', '.111.111.', '111111111', '111111111', '.1111111.', '..11111..', '...111...', '....1....'], s = 21, ox = w / 2 - 4.5 * s; g.fillStyle = '#ff3f8e';
  rows.forEach((r, j) => [...r].forEach((c, i) => { if (c === '1' && (7 - j) / 8 < k + .02) g.fillRect(ox + i * s, 114 + j * s, s - 1, s - 1); }));
  g.strokeStyle = '#2440f5'; g.lineWidth = 5; g.strokeRect(96, h - 98, w - 192, 32); g.fillStyle = '#2440f5'; const n = Math.round(k * 16); for (let i = 0; i < n; i++) g.fillRect(103 + i * ((w - 206) / 16), h - 91, (w - 206) / 16 - 4, 18);
};

// what every part of the desk shares: the scene and one seeded random, so the order of the parts matters
function makeKit() {
  let seed = 7;
  const rnd = () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
  const scene = new THREE.Scene();
  const add = (geo, mat, x = 0, y = 0, z = 0, parent = scene) => {
    const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); m.castShadow = true; m.receiveShadow = true; parent.add(m); return m;
  };
  const group = (x, y, z, ry = 0) => { const g = new THREE.Group(); g.position.set(x, y, z); g.rotation.y = ry; scene.add(g); return g; };
  return { scene, add, group, rnd };
}

function addLight({ scene }, renderer) {
{ // a small bright room for reflections
  const room = new THREE.Scene(), b = new THREE.BoxGeometry();
  const p = (c, k, pos, s) => { const m = new THREE.Mesh(b, new THREE.MeshBasicMaterial({ color: new THREE.Color(c).multiplyScalar(k), side: THREE.DoubleSide })); m.position.set(...pos); m.scale.set(...s); room.add(m); };
  p('#e9a9c0', 0.55, [0, 0, 0], [20, 20, 20]); p('#ffffff', 5, [0, 4, -9.5], [8, 7, .1]); p('#ffe9d8', 2.5, [0, 9.5, 3], [9, .1, 7]); p('#ff5fa2', 1.4, [9.5, 0, 3], [.1, 8, 6]); p('#5a78ff', 1.2, [-9.5, 0, 3], [.1, 8, 5]);
  const pm = new THREE.PMREMGenerator(renderer); scene.environment = pm.fromScene(room, 0.03).texture; scene.environmentIntensity = 0.55;
}
scene.add(new THREE.HemisphereLight('#ffffff', '#e8b49a', 0.7));
const sun = new THREE.DirectionalLight('#fff0d2', 5.2); sun.position.set(-3.6, 7.6, -7); sun.target.position.set(0.5, 0, 0.8);
sun.castShadow = true; sun.shadow.mapSize.set(2048, 2048); sun.shadow.radius = 4; sun.shadow.bias = -0.0006; sun.shadow.normalBias = 0.02;
Object.assign(sun.shadow.camera, { left: -8, right: 8, top: 8, bottom: -8, near: 0.5, far: 30 }); scene.add(sun, sun.target);
const fill = new THREE.DirectionalLight('#fff3f0', 1.75); fill.position.set(3, 4, 9); scene.add(fill);
}

function addRoom(kit) {
  const { scene, add, rnd } = kit;
const tartan = canvasTex(512, 512, (g, w) => {
  g.fillStyle = '#f48db4'; g.fillRect(0, 0, w, w);
  const bands = [[0, 90, 'rgba(214,40,110,.42)'], [150, 26, 'rgba(255,255,255,.55)'], [256, 90, 'rgba(120,24,74,.30)'], [404, 14, 'rgba(255,255,255,.75)'], [440, 14, 'rgba(255,255,255,.75)']];
  for (const [p, s, c] of bands) { g.fillStyle = c; g.fillRect(p, 0, s, w); g.fillRect(0, p, w, s); }
  g.strokeStyle = 'rgba(255,255,255,.07)'; g.lineWidth = 2; for (let i = -w; i < w; i += 8) { g.beginPath(); g.moveTo(i, 0); g.lineTo(i + w, w); g.stroke(); }
});
tartan.wrapS = tartan.wrapT = THREE.RepeatWrapping;
const wall = std('#ee8fb2', 0.95), white = std('#fff6f0', 0.45);
// wall pieces around a window opening x -1.9..1.9, y 0.75..4.3
add(new THREE.BoxGeometry(7, 9, .25), wall, -5.4, 2.5, -2.5); add(new THREE.BoxGeometry(7, 9, .25), wall, 5.4, 2.5, -2.5);
add(new THREE.BoxGeometry(3.8, 3, .25), wall, 0, 5.8, -2.5); add(new THREE.BoxGeometry(3.8, 2.75, .25), wall, 0, -.62, -2.5);
for (const [w, h, x, y] of [[.14, 3.7, -1.9, 2.52], [.14, 3.7, 1.9, 2.52], [3.94, .14, 0, 4.3], [.09, 3.6, 0, 2.52], [3.8, .09, 0, 2.75]]) add(rbox(w, h, .3, .03), white, x, y, -2.44);
add(rbox(4.3, .12, .6, .04), white, 0, .72, -2.25);
// sky and hills
const sky = canvasTex(1024, 768, (g, w, h) => {
  const s = g.createLinearGradient(0, 0, 0, h); s.addColorStop(0, '#4fa8f5'); s.addColorStop(.6, '#bfe6ff'); s.addColorStop(1, '#fff3e0'); g.fillStyle = s; g.fillRect(0, 0, w, h);
  g.filter = 'blur(7px)';
  for (const [cx, cy, k] of [[270, 270, 1], [760, 190, .8], [610, 420, .7]]) for (let i = 0; i < 16; i++) { g.fillStyle = `rgba(255,255,255,${.5 + rnd() * .4})`; g.beginPath(); g.arc(cx + (rnd() - .5) * 260 * k, cy - rnd() * 70 * k, (26 + rnd() * 48) * k, 0, 7); g.fill(); }
  g.filter = 'blur(4px)'; g.fillStyle = '#8fd07a'; g.beginPath(); g.ellipse(300, 830, 620, 260, 0, 0, 7); g.fill(); g.fillStyle = '#6dbb68'; g.beginPath(); g.ellipse(880, 850, 520, 240, 0, 0, 7); g.fill();
  g.filter = 'none'; for (let i = 0; i < 380; i++) { g.fillStyle = ['#ff8fc0', '#fff', '#ffd1e3'][i % 3]; g.beginPath(); g.arc(rnd() * w, 640 + rnd() * 128, 2 + rnd() * 4, 0, 7); g.fill(); }
});
const skyMesh = new THREE.Mesh(new THREE.PlaneGeometry(11, 8.2), new THREE.MeshBasicMaterial({ map: sky, toneMapped: false })); skyMesh.position.set(0, 2.9, -6); scene.add(skyMesh);
// curtains
for (const s of [-1, 1]) {
  const g = new THREE.PlaneGeometry(1.5, 4.7, 90, 20), p = g.attributes.position;
  for (let i = 0; i < p.count; i++) { const u = p.getX(i) + .75, v = (2.35 - p.getY(i)) / 4.7; p.setZ(i, Math.sin(u * 21) * (.07 + .06 * v)); p.setX(i, p.getX(i) * (.82 + .22 * v)); }
  g.computeVertexNormals(); const uv = g.attributes.uv; for (let i = 0; i < uv.count; i++) uv.setXY(i, uv.getX(i) * 1.5, uv.getY(i) * 3);
  add(g, std('#ffffff', .9, { map: tartan, side: THREE.DoubleSide }), s * 2.35, 2.45, -2.08);
}
const rod = add(new THREE.CylinderGeometry(.045, .045, 6.6, 20), std('#e9edf5', .18, { metalness: 1 }), 0, 4.78, -2.08); rod.rotation.z = Math.PI / 2;
// desk
const wood = canvasTex(1024, 512, (g, w, h) => { g.fillStyle = '#f6dcc4'; g.fillRect(0, 0, w, h); for (let i = 0; i < 150; i++) { g.strokeStyle = `rgba(190,130,95,${.04 + rnd() * .1})`; g.lineWidth = 1 + rnd() * 3; const y = rnd() * h; g.beginPath(); g.moveTo(0, y); g.bezierCurveTo(w * .3, y + rnd() * 16 - 8, w * .6, y + rnd() * 16 - 8, w, y); g.stroke(); } });
add(rbox(13, .3, 6.2, .08), std('#ffffff', .42, { map: wood }), 0, -.15, .8);
// cutting mat
const mat = canvasTex(1024, 640, (g, w, h) => { g.fillStyle = '#e93d86'; g.fillRect(0, 0, w, h); g.strokeStyle = 'rgba(255,255,255,.4)'; for (let i = 0; i <= 32; i++) { g.lineWidth = i % 4 ? 1 : 3; g.beginPath(); g.moveTo(i * 32, 0); g.lineTo(i * 32, h); g.moveTo(0, i * 32); g.lineTo(w, i * 32); g.stroke(); } });
const matMesh = add(rbox(4.6, .03, 2.7, .014), [0, 1, 2, 3, 4, 5].map((i) => std(i === 2 ? '#ffffff' : '#c92b6d', .7, i === 2 ? { map: mat } : {})), .35, .017, .85); matMesh.rotation.y = -.06;

// posters and notes
const poster = (x, y, rz, w, h, draw) => { const m = add(new THREE.PlaneGeometry(w, h), std('#fff', .8, { map: canvasTex(360, Math.round(360 * h / w), draw) }), x, y, -2.355); m.rotation.z = rz; };
poster(-3.75, 3.25, .05, 1.15, 1.5, (g, w, h) => { g.fillStyle = '#2f49ff'; g.fillRect(0, 0, w, h); halftone(g, w, h, '#ff9ac6'); star(g, [w / 2, h * .45], 130, 52, 4, '#fff6ee'); });
poster(3.75, 3.45, -.04, 1.2, 1.2, (g, w, h) => { g.fillStyle = '#fff3e6'; g.fillRect(0, 0, w, h); for (let i = 6; i > 0; i--) { g.fillStyle = i % 2 ? '#ff3f8e' : '#fff3e6'; g.beginPath(); g.arc(w / 2, h / 2, i * 25, 0, 7); g.fill(); } });
poster(3.35, 2.25, .08, .5, .5, (g, w, h) => { g.fillStyle = '#ffe36b'; g.fillRect(0, 0, w, h); star(g, [w / 2, h / 2], 110, 48, 5, '#ff5fa2'); });
poster(4.15, 2.3, -.07, .5, .5, (g, w, h) => { g.fillStyle = '#b9f09a'; g.fillRect(0, 0, w, h); g.fillStyle = '#2f49ff'; g.beginPath(); g.arc(w / 2, h / 2, 92, 0, 7); g.fill(); });
}

function addComputer(kit) {
  const { add, group } = kit;
const pc = group(-2.55, 0, -.55, .5), shell = std('#f7eee6', .38), shade = std('#e3cfc9', .5);
add(rbox(1.9, .34, 1.5, .08), shell, 0, .2, 0, pc); add(rbox(.62, .045, .03, .012), std('#5b4a55', .5), .45, .22, .755, pc);
add(rbox(1.8, 1.5, .62, .13), shell, 0, 1.18, .38, pc); const hump = add(rbox(1.42, 1.18, .9, .2), shade, 0, 1.18, -.2, pc); hump.castShadow = true;
add(rbox(1.46, 1.12, .06, .025), std('#3b2f3c', .5), 0, 1.24, .682, pc);
const screenTex = canvasTex(512, 384, drawScreen);
add(new THREE.PlaneGeometry(1.32, .98), new THREE.MeshStandardMaterial({ color: '#000', emissive: '#fff', emissiveMap: screenTex, emissiveIntensity: .95, roughness: .22 }), 0, 1.24, .716, pc).castShadow = false;
add(new THREE.SphereGeometry(.022, 12, 12), new THREE.MeshBasicMaterial({ color: '#7dff8a' }), .72, .57, .695, pc).castShadow = false;
const kb = add(rbox(1.7, .09, .58, .03), shell, .1, .06, 1.32, pc); kb.rotation.x = .05;
{ const n = 52, im = new THREE.InstancedMesh(rbox(.1, .05, .1, .015), std('#fff', .5), n), M = new THREE.Matrix4(); im.castShadow = true;
  for (let i = 0; i < n; i++) { M.makeTranslation(-.64 + (i % 13) * .123, .125 - Math.floor(i / 13) * .006, 1.13 + Math.floor(i / 13) * .123); im.setMatrixAt(i, M); im.setColorAt(i, new THREE.Color(i % 11 === 3 ? '#ff5fa2' : i % 17 === 5 ? '#6d83ff' : '#fffaf5')); } pc.add(im); }
return screenTex;
}

function addPhone(kit) {
  const { add, group } = kit;
const phone = group(1.72, .035, 1.3, -.34), pink = new THREE.MeshPhysicalMaterial({ color: '#ff6fae', metalness: .45, roughness: .24, clearcoat: 1, clearcoatRoughness: .08 }), silver = std('#e7ebf4', .2, { metalness: .95 });
phone.scale.setScalar(1.12);
add(rbox(.72, .12, 1.2, .055), pink, 0, .06, 0, phone); add(rbox(.62, .012, 1.05, .005), silver, 0, .122, .02, phone);
for (let r = 0; r < 4; r++) for (let c = 0; c < 3; c++) add(rbox(.155, .022, .1, .01), std('#fff4f8', .35), -.185 + c * .185, .134, .1 + r * .125, phone);
add(new THREE.CylinderGeometry(.13, .13, .024, 32), pink, 0, .135, -.16, phone); add(new THREE.CylinderGeometry(.06, .06, .034, 24), silver, 0, .138, -.16, phone);
const lid = new THREE.Group(); lid.position.set(0, .15, -.58); phone.add(lid);
add(rbox(.72, .1, 1.16, .048), pink, 0, .05, .6, lid);
const phoneTex = canvasTex(300, 420, (g, w, h) => { const l = g.createLinearGradient(0, 0, w, h); l.addColorStop(0, '#ff9ccb'); l.addColorStop(1, '#5a6dff'); g.fillStyle = l; g.fillRect(0, 0, w, h); halftone(g, w, h, 'rgba(255,255,255,.35)'); g.fillStyle = '#fff'; g.textAlign = 'center'; g.font = 'bold 82px monospace'; g.fillText('12:00', w / 2, 170); star(g, [w / 2, 280], 62, 20, 4, '#fff'); });
const ps = add(new THREE.PlaneGeometry(.56, .8), new THREE.MeshStandardMaterial({ color: '#000', emissive: '#fff', emissiveMap: phoneTex, emissiveIntensity: .95, roughness: .2 }), 0, -.004, .66, lid); ps.castShadow = false; ps.rotation.x = Math.PI / 2; ps.scale.y = 1;
const hinge = add(new THREE.CylinderGeometry(.065, .065, .7, 24), silver, 0, .13, -.58, phone); hinge.rotation.z = Math.PI / 2;
{ const chain = new THREE.CatmullRomCurve3([[.36, .08, -.45], [.55, .05, -.4], [.68, .03, -.2], [.62, .03, .05], [.76, .03, .2]].map((p) => new THREE.Vector3(...p)));
  for (let i = 0; i < 15; i++) { const p = chain.getPoint(i / 14); add(new THREE.SphereGeometry(.028, 12, 12), i % 3 ? std('#fff', .25) : std('#ff3f8e', .25), p.x, p.y, p.z, phone); } }
lid.name = 'lid'; ps.name = 'screen';
return { phone, lid };
}

function addDiscsAndPens(kit) {
  const { add, group, rnd } = kit;
const cdTex = canvasTex(512, 512, (g, w) => { const c = g.createConicGradient(.4, w / 2, w / 2); ['#f4f6ff', '#ffb3d6', '#fff2a8', '#a8f5d0', '#9cc4ff', '#f4f6ff', '#d9defa', '#ffb3d6', '#fff2a8', '#a8f5d0', '#9cc4ff', '#d9defa', '#f4f6ff'].forEach((k, i) => c.addColorStop(i / 12, k)); g.fillStyle = c; g.fillRect(0, 0, w, w); g.strokeStyle = 'rgba(255,255,255,.35)'; for (let q = 60; q < 256; q += 14) { g.beginPath(); g.arc(w / 2, w / 2, q, 0, 7); g.stroke(); } g.fillStyle = 'rgba(255,255,255,.75)'; g.beginPath(); g.arc(w / 2, w / 2, 86, 0, 7); g.fill(); });
const cdMat = new THREE.MeshPhysicalMaterial({ map: cdTex, metalness: .15, roughness: .2, clearcoat: 1, side: THREE.DoubleSide, emissive: '#ffffff', emissiveMap: cdTex, emissiveIntensity: .12 });
const cdGeo = new THREE.RingGeometry(.1, .56, 96, 1);
const cd = (x, y, z, rx, ry, rz) => { const m = add(cdGeo, cdMat, x, y, z); m.rotation.set(rx, ry, rz); return m; };
for (let i = 0; i < 9; i++) add(new THREE.CylinderGeometry(.56, .56, .028, 64), i % 2 ? std('#ffd9e8', .25) : std('#dfe4ff', .25, { metalness: .5 }), 3.05 + (rnd() - .5) * .07, .02 + i * .034, .1 + (rnd() - .5) * .07);
const topCd = cd(3.05, .325, .1, -Math.PI / 2, 0, 0); cd(2.72, .56, -.62, -.24, -.28, 0); cd(-.95, .045, 2.0, -Math.PI / 2, 0, 0).scale.setScalar(.95);
const cup = group(3.55, 0, -.95); add(new THREE.CylinderGeometry(.3, .26, .72, 40, 1, true), std('#4a60ff', .3, { side: THREE.DoubleSide }), 0, .36, 0, cup); add(new THREE.CylinderGeometry(.26, .26, .03, 40), std('#3347d0', .4), 0, .02, 0, cup);
['#ff5fa2', '#ffd84d', '#fff4ea', '#9be070', '#ff8a4d'].forEach((c, i) => { const p = new THREE.Group(), a = i * 1.26; p.position.set(Math.cos(a) * .11, .1, Math.sin(a) * .11); p.rotation.set(Math.sin(a) * .2, 0, -Math.cos(a) * .2); cup.add(p); add(new THREE.CylinderGeometry(.036, .036, 1.1, 6), std(c, .45), 0, .55, 0, p); add(new THREE.ConeGeometry(.036, .12, 6), std('#f0cfa4', .7), 0, 1.16, 0, p); add(new THREE.ConeGeometry(.013, .045, 6), std(c, .5), 0, 1.2, 0, p); });
{ const pts = [[-1.55, .04, 2.55], [-.6, .04, 2.75], [.1, .04, 2.2], [.75, .04, 2.5], [.35, .04, 1.75], [1.0, .05, 1.95], [1.4, .04, 2.45], [2.4, .04, 2.2], [2.7, .04, 1.5]].map((p) => new THREE.Vector3(...p)); add(new THREE.TubeGeometry(new THREE.CatmullRomCurve3(pts), 200, .019, 8), std('#ffffff', .35)); }
return topCd;
}

function flowerMaker(kit) {
  const { add, rnd } = kit;
const petalTex = canvasTex(256, 512, (g, w, h) => {
  g.fillStyle = '#fffafa'; g.fillRect(0, 0, w, h); const l = g.createLinearGradient(0, 0, w, 0); l.addColorStop(0, 'rgba(255,255,255,0)'); l.addColorStop(.5, 'rgba(255,72,146,.95)'); l.addColorStop(1, 'rgba(255,255,255,0)'); g.fillStyle = l; g.fillRect(w * .1, 0, w * .8, h);
  const f = g.createLinearGradient(0, 0, 0, h); f.addColorStop(0, 'rgba(255,250,250,1)'); f.addColorStop(.4, 'rgba(255,250,250,.15)'); f.addColorStop(1, 'rgba(215,240,170,.55)'); g.fillStyle = f; g.fillRect(0, 0, w, h);
  g.fillStyle = 'rgba(205,20,95,.8)'; for (let i = 0; i < 60; i++) { g.beginPath(); g.ellipse(w / 2 + (rnd() - .5) * 120, h * (.5 + rnd() * .38), 2.5, 4.5, 0, 0, 7); g.fill(); }
});
const petalMat = new THREE.MeshPhysicalMaterial({ map: petalTex, roughness: .5, side: THREE.DoubleSide, sheen: .4, sheenColor: new THREE.Color('#ffd0e4'), emissive: '#ff9cc4', emissiveIntensity: .1 });
const NS = 30, NU = 12;
function makeFlower(parent, size) {
  const g = new THREE.Group(); parent.add(g); const petals = [];
  for (let i = 0; i < 6; i++) {
    const geo = new THREE.BufferGeometry(), n = (NS + 1) * (NU + 1), uv = [], ix = []; geo.setAttribute('position', new THREE.BufferAttribute(new Float32Array(n * 3), 3));
    for (let a = 0; a <= NS; a++) for (let b = 0; b <= NU; b++) uv.push(b / NU, a / NS); for (let a = 0; a < NS; a++) for (let b = 0; b < NU; b++) { const p = a * (NU + 1) + b; ix.push(p, p + 1, p + NU + 1, p + 1, p + NU + 2, p + NU + 1); }
    geo.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2)); geo.setIndex(ix); const m = add(geo, petalMat, 0, 0, 0, g); m.rotation.y = i * Math.PI / 3; m.frustumCulled = false; petals.push(m);
  }
  const st = [];
  for (let i = 0; i < 7; i++) { const s = new THREE.Group(); s.rotation.y = i * Math.PI / 3 + .3; g.add(s); const lean = i === 6 ? .03 : .3; const L = i === 6 ? .8 : .66;
    const c = new THREE.QuadraticBezierCurve3(new THREE.Vector3(0, .05, 0), new THREE.Vector3(lean * .25, L * .6, 0), new THREE.Vector3(lean, L, 0)); add(new THREE.TubeGeometry(c, 14, .012, 6), std('#d8f0a8', .5), 0, 0, 0, s);
    const an = add(new THREE.CapsuleGeometry(i === 6 ? .035 : .028, i === 6 ? .02 : .12, 6, 12), std(i === 6 ? '#ff5fa2' : '#c4501e', .8), lean, L, 0, s); an.rotation.z = i === 6 ? 0 : 1.2; st.push(s); }
  g.scale.setScalar(size);
  return (k) => {
    petals.forEach((m, i) => {
      const inner = i % 2, o = inOut(clamp(k * 1.35 - (inner ? .22 : 0) - (i % 3) * .05)), p = m.geometry.attributes.position; let r = .035, y = 0; const wMax = inner ? .3 : .23, len = 1.15, ds = len / NS;
      for (let a = 0; a <= NS; a++) {
        const s = a / NS, prof = Math.pow(Math.sin(Math.PI * Math.min(1, .1 + s * .9)), .8), w = wMax * prof;
        const closedR = (inner ? .9 : 1) * (.03 + .135 * Math.pow(Math.sin(Math.PI * Math.min(1, .06 + s * .94)), .85)), closedY = s * len * .98;
        for (let b = 0; b <= NU; b++) {
          const u = b / NU * 2 - 1, phi = u * 1.16, ruffle = Math.sin(s * 17 + i * 2 + u) * .022 * Math.abs(u) ** 2 * o;
          const cx = Math.cos(phi) * closedR, cz = Math.sin(phi) * closedR, tx = r - w * .22 * (1 - u * u) * .0 + 0, lift = u * u * w * .42 - (1 - Math.abs(u)) * .012;
          const q = a * (NU + 1) + b; p.setXYZ(q, mix(cx, tx - lift * .25, o), mix(closedY, y + lift + ruffle, o), mix(cz, u * w, o));
        }
        const ang = .22 + 1.5 * Math.pow(s, 1.05) + (inner ? .0 : .18) * s; r += Math.sin(ang) * ds; y += Math.cos(ang) * ds;
      }
      p.needsUpdate = true; m.geometry.computeVertexNormals();
    });
    const so = out(clamp(k * 1.6 - .6)); st.forEach((s) => { s.scale.set(Math.max(.001, so), Math.max(.001, mix(.7, 1, so)), Math.max(.001, so)); });
  };
}
return makeFlower;
}

function addLily(kit) {
  const { add, group } = kit;
const potTex = canvasTex(1024, 256, (g, w, h) => { g.fillStyle = '#fffaf6'; g.fillRect(0, 0, w, h); const s = 32; for (let y = 0; y < 8; y++) for (let x = 0; x < 32; x++) { const on = y < 1 || y === 7 ? (x + y) % 2 : Math.abs((x % 8) - 3.5) + Math.abs(y - 3.5) < 3.2; if (on) { g.fillStyle = (x >> 3) % 2 ? '#2f49ff' : '#ff3f8e'; g.fillRect(x * s, y * s, s, s); } } });
const plant = group(0, .03, .35);
const potPts = [[0, 0], [.36, 0], [.4, .04], [.52, .72], [.56, .74], [.57, .84], [.5, .85], [.47, .74]].map(([x, y]) => new THREE.Vector2(x, y));
add(new THREE.LatheGeometry(potPts, 72), new THREE.MeshPhysicalMaterial({ color: '#fffaf6', roughness: .22, clearcoat: .8, side: THREE.DoubleSide }), 0, 0, 0, plant);
const band = add(new THREE.CylinderGeometry(.508, .425, .5, 72, 1, true), new THREE.MeshPhysicalMaterial({ map: potTex, roughness: .22, clearcoat: .8 }), 0, .36, 0, plant); band.scale.set(1.012, 1, 1.012);
add(new THREE.CylinderGeometry(.48, .46, .04, 40), std('#5a3a30', 1), 0, .74, 0, plant);
const green = std('#5fae4e', .5, { side: THREE.DoubleSide }), stemMat = std('#6fb85a', .55);
const leaf = (len, ang, lean, wid) => {
  const n = 22, m = 6, v = [], ix = []; let r = .08, y = .74, a = .1;
  for (let i = 0; i <= n; i++) { const s = i / n, w = wid * Math.pow(Math.sin(Math.PI * Math.min(1, s * .94 + .05)), .75) ; for (let j = 0; j <= m; j++) { const u = j / m * 2 - 1; const rr = r - Math.abs(u) * w * .35 * -1; v.push(Math.cos(ang) * rr - Math.sin(ang) * u * w, y + Math.abs(u) * w * .3, Math.sin(ang) * rr + Math.cos(ang) * u * w); } a = .1 + lean * s * s; r += Math.sin(a) * len / n; y += Math.cos(a) * len / n; }
  for (let i = 0; i < n; i++) for (let j = 0; j < m; j++) { const p = i * (m + 1) + j; ix.push(p, p + 1, p + m + 1, p + 1, p + m + 2, p + m + 1); }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(v, 3)); g.setIndex(ix); g.computeVertexNormals(); return add(g, green, 0, 0, 0, plant);
};
[[1.35, .2, 2.0, .1], [1.2, 2.7, 2.2, .1], [1.0, 1.3, 2.3, .09], [1.15, 4.0, 1.7, .09], [1.25, 5.3, 1.8, .1], [.85, 3.3, 2.5, .08], [.9, .9, 2.4, .08]].forEach((a) => leaf(...a));

const makeFlower = flowerMaker(kit);
const stemOf = (pts, r) => { const c = new THREE.CatmullRomCurve3(pts.map((p) => new THREE.Vector3(...p))); add(new THREE.TubeGeometry(c, 40, r, 10), stemMat, 0, 0, 0, plant); return c.getPoint(1); };
const headAt = (p, rx, rz) => { const h = new THREE.Group(); h.position.copy(p); h.rotation.set(rx, 0, rz); plant.add(h); return h; };
const h1 = headAt(stemOf([[0, .7, 0], [.03, 1.2, .02], [-.03, 1.62, .05]], .034), .62, .12), h2 = headAt(stemOf([[.04, .72, 0], [.2, 1.05, .02], [.5, 1.36, .06]], .026), .45, -.6), h3 = headAt(stemOf([[-.05, .72, 0], [-.2, 1.0, 0], [-.48, 1.2, .05]], .022), .2, .5);
const f1 = makeFlower(h1, .98), f2 = makeFlower(h2, .62), f3 = makeFlower(h3, .42);
return { plant, h1, h2, f1, f2, f3 };
}

function addCubes(kit) {
  const { scene, rnd } = kit;
const N = 110, cubes = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), std('#fff', .5), N), cd0 = []; cubes.castShadow = true; cubes.frustumCulled = false; scene.add(cubes);
for (let i = 0; i < N; i++) { const a = rnd() * 6.283, y = rnd(), g = .11; cd0.push({ x: Math.round(Math.cos(a) * (.1 + rnd() * .3) / g) * g, y: Math.round((1.62 + y * 1.0) / g) * g, z: .8 + Math.round(Math.sin(a) * .34 / g) * g, a, d: rnd() * .7 + (1 - y) * .5, s: g * (rnd() > .7 ? 1.6 : 1) }); cubes.setColorAt(i, new THREE.Color(['#2f49ff', '#ffffff', '#ff5fa2', '#dfe4ff'][i % 4])); }
return { cubes, cd0 };
}

function addRibbons(kit) {
  const { add } = kit;
const ribbon = (col, { turns, R, y0, y1, width, ph }) => {
  const n = 260, v = [], ix = [], uv = []; for (let i = 0; i <= n; i++) { const s = i / n, a = ph + s * turns * 6.283, q = R * (1 + .3 * Math.sin(s * 5 + ph)), y = mix(y0, y1, s) + Math.sin(a * 1.5) * .1, w = width * Math.sin(Math.PI * clamp(s * .98 + .01)) ** .4, tw = Math.sin(a + ph) * .5; for (const k of [-1, 1]) { v.push(Math.cos(a) * (q + k * w * Math.sin(tw)), y + k * w * Math.cos(tw), .35 + Math.sin(a) * (q + k * w * Math.sin(tw)) * .8); uv.push(s * 40, k > 0 ? 1 : 0); } if (i < n) { const p = i * 2; ix.push(p, p + 1, p + 2, p + 1, p + 3, p + 2); } }
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.Float32BufferAttribute(v, 3)); g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2)); g.setIndex(ix); g.computeVertexNormals(); const m = add(g, new THREE.MeshPhysicalMaterial({ color: col, roughness: .3, clearcoat: .6, side: THREE.DoubleSide, emissive: col, emissiveIntensity: .18 })); m.frustumCulled = false;
  return (a, b) => { const s = Math.floor(clamp(a) * n) * 6, e = Math.floor(clamp(b) * n) * 6; g.setDrawRange(s, Math.max(0, e - s)); m.visible = e > s; };
};
const r1 = ribbon('#ff2f86', { turns: 2.2, R: 1.12, y0: .25, y1: 2.75, width: .085, ph: .6 }), r2 = ribbon('#ff8a3d', { turns: 1.8, R: 1.38, y0: .5, y1: 2.4, width: .045, ph: 2.6 });
return { r1, r2 };
}

function addShaftsAndDust(kit) {
  const { scene, rnd } = kit;
const shaftTex = canvasTex(64, 256, (g, w, h) => { const l = g.createLinearGradient(0, 0, 0, h); l.addColorStop(0, 'rgba(255,244,215,.85)'); l.addColorStop(1, 'rgba(255,244,215,0)'); g.fillStyle = l; g.filter = 'blur(6px)'; g.fillRect(12, 0, w - 24, h); });
const shafts = [-1.35, -.45, .5, 1.35].map((x, i) => { const m = new THREE.Mesh(new THREE.PlaneGeometry(.8, 5.2), new THREE.MeshBasicMaterial({ map: shaftTex, transparent: true, opacity: .16, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide })); m.position.set(x + .75, 2.3, -.9); m.rotation.set(-.62, 0, .3); scene.add(m); return m; });
const DN = 90, dust = new THREE.InstancedMesh(new THREE.SphereGeometry(.009, 6, 6), new THREE.MeshBasicMaterial({ color: '#fff6e0', transparent: true, opacity: .75 }), DN), dd = Array.from({ length: DN }, () => [rnd() * 5 - 2.5, rnd() * 3.4 + .4, rnd() * 3 - 1.4, rnd() * 6]); dust.frustumCulled = false; scene.add(dust);
return { shafts, dust, dd };
}

export function buildDesk(renderer) {
  const kit = makeKit(), { scene } = kit;
  const camera = new THREE.PerspectiveCamera(30, 16 / 9, 0.1, 100);
  addLight(kit, renderer);
  addRoom(kit);
  const screenTex = addComputer(kit), { phone, lid } = addPhone(kit), topCd = addDiscsAndPens(kit);
  const { plant, h1, h2, f1, f2, f3 } = addLily(kit);
  const { cubes, cd0 } = addCubes(kit), { r1, r2 } = addRibbons(kit), { shafts, dust, dd } = addShaftsAndDust(kit);

// every frame is a pure function of t
const M = new THREE.Matrix4(), Q = new THREE.Quaternion(), P = new THREE.Vector3(), S = new THREE.Vector3(), E = new THREE.Euler(), look = new THREE.Vector3();
const update = (t) => {
  const c = inOut(prog(t, 0, 4.6)), d = t / 6;
  camera.position.set(mix(2.1, -.55, c) + d * .15, mix(2.75, 2.35, c), mix(10.2, 7.7, c) - d * .25); look.set(mix(.1, .02, c), mix(1.45, 1.5, c), 0); camera.lookAt(look);
  const b = prog(t, 1.0, 3.5); f1(b); f2(prog(t, 1.7, 4.3)); f3(prog(t, 2.6, 5.6) * .55);
  const sway = Math.sin(t * 1.7) * .025; plant.rotation.z = sway * .35; h1.rotation.z = .12 + sway; h2.rotation.z = -.6 - sway * 1.3; h1.scale.setScalar(1 + .06 * Math.sin(Math.PI * prog(t, 2.6, 3.5)));
  screenTex.userData.g.textAlign = 'left'; drawScreen(screenTex.userData.g, 512, 384, prog(t, .6, 3.4)); screenTex.needsUpdate = true;
  lid.rotation.x = -mix(0, 1.98, prog(t, 1.9, 2.55) ? back(prog(t, 1.9, 2.55)) : 0);
  cd0.forEach((q, i) => { const k = prog(t, .5 + q.d, 1.5 + q.d), o = k * k; P.set(q.x + Math.cos(q.a) * o * .9, q.y + o * .7, q.z + Math.sin(q.a) * o * .6); S.setScalar(Math.max(.0001, q.s * (1 - k) * out(prog(t, -.3 + q.d * .2, .3 + q.d * .2)))); Q.setFromEuler(E.set(o * 1.5, o * 2, 0)); cubes.setMatrixAt(i, M.compose(P, Q, S)); }); cubes.instanceMatrix.needsUpdate = true;
  r1(inOut(prog(t, 3.9, 6.6)) * 1.0, out(prog(t, 2.5, 4.4))); r2(inOut(prog(t, 4.1, 6.8)), out(prog(t, 2.8, 4.8)));
  topCd.rotation.z = t * .8; shafts.forEach((m, i) => { m.material.opacity = .13 + .05 * Math.sin(t * .9 + i * 1.7); });
  dd.forEach((q, i) => { P.set(q[0] + Math.sin(t * .5 + q[3]) * .15, q[1] + Math.sin(t * .35 + q[3] * 2) * .2, q[2]); Q.identity(); S.setScalar(.6 + .6 * Math.abs(Math.sin(t + q[3]))); dust.setMatrixAt(i, M.compose(P, Q, S)); }); dust.instanceMatrix.needsUpdate = true;
};
return { scene, camera, update, phone, env: scene.environment };
}
